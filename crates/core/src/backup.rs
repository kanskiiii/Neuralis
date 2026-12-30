//! Backups are ordinary zip files with a manifest of hashes. Each one is read back and verified before it counts.
use crate::{db::rows, index, util::*, App};
use rusqlite::params;
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use zip::write::SimpleFileOptions;

struct Hashing<W>(W, blake3::Hasher);
impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let n = self.0.write(b)?;
        self.1.update(&b[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}
fn put(
    z: &mut zip::ZipWriter<std::fs::File>,
    name: &str,
    from: &Path,
    m: &mut Map<String, Value>,
) -> Res<()> {
    let mut f =
        std::fs::File::open(from).map_err(|e| format!("Could not read {}: {e}", from.display()))?;
    let big = f.metadata().map(|m| m.len() > 3 << 30).unwrap_or(false);
    z.start_file(name, SimpleFileOptions::default().large_file(big))
        .ctx("backup")?;
    let mut h = Hashing(&mut *z, blake3::Hasher::new());
    let n = std::io::copy(&mut f, &mut h).ctx("Could not write the backup")?;
    m.insert(
        name.into(),
        json!([h.1.finalize().to_hex()[..32].to_string(), n]),
    );
    Ok(())
}

pub fn create(app: &Arc<App>, auto: bool) -> Res<Value> {
    let (dir, include, keep) = {
        let c = app.cfg.read();
        (
            c.paths.backup.clone(),
            c.s("/backup/includeFiles").as_bool().unwrap_or(true),
            c.s("/backup/keep").as_u64().unwrap_or(10).max(1) as usize,
        )
    };
    std::fs::create_dir_all(&dir).ctx("Could not create the backup folder")?;
    let name = format!(
        "neuralis-{}-{}.zip",
        if auto { "auto" } else { "manual" },
        stamp()
    );
    let (part, out) = (
        dir.join(format!("{name}.partial")),
        unique_path(&dir.join(&name)),
    );
    let tmp = dir.join(format!("neuralis-{}.db.tmp", rand_id(4)));
    let task = app.task("Backing up", 1);
    let r = (|| -> Res<(usize, usize)> {
        app.db
            .w()
            .execute("VACUUM main INTO ?1", [path_str(&tmp)])
            .ctx("Could not copy the database")?;
        crate::store::check_db(&tmp, "backup")?;
        let mut z =
            zip::ZipWriter::new(std::fs::File::create(&part).ctx("Could not create the backup")?);
        let mut m = Map::new();
        put(&mut z, "neuralis.db", &tmp, &mut m)?;
        let conf = app.cfg.read().home.join("config.json");
        if conf.exists() {
            put(&mut z, "config.json", &conf, &mut m)?;
        }
        let (mut n, mut missed) = (0, 0);
        if include {
            let files = rows(
                &app.db.r(),
                "SELECT f.path,f.rel,r.id AS root,r.name FROM files f JOIN roots r ON r.id=f.root",
                [],
            )?;
            for f in &files {
                let to = format!(
                    "files/{}-{}/{}",
                    f["root"],
                    safe_name(f["name"].as_str().unwrap_or("")),
                    f["rel"].as_str().unwrap_or("").replace('\\', "/")
                );
                match put(
                    &mut z,
                    &to,
                    Path::new(f["path"].as_str().unwrap_or("")),
                    &mut m,
                ) {
                    Ok(()) => n += 1,
                    Err(_) if !Path::new(f["path"].as_str().unwrap_or("")).exists() => missed += 1,
                    Err(e) => return Err(e),
                }
            }
        }
        z.start_file("manifest.json", SimpleFileOptions::default())
            .ctx("backup")?;
        z.write_all(json!({ "app": "Neuralis", "version": env!("CARGO_PKG_VERSION"), "created": now(), "files": m }).to_string().as_bytes()).ctx("backup")?;
        z.finish().ctx("backup")?.sync_all().ctx("backup")?;
        verify(&part)?;
        std::fs::rename(&part, &out).ctx("Could not finish the backup")?;
        Ok((n, missed))
    })();
    let _ = std::fs::remove_file(&tmp);
    let (n, missed) = r.inspect_err(|e| {
        let _ = std::fs::remove_file(&part);
        task.done("error", e);
        app.event(
            "backup_failed",
            "errors",
            None,
            "",
            json!([]),
            "backup",
            &format!("Backup failed: {e}"),
            "error",
            1,
        );
    })?;
    if auto {
        let mut old: Vec<PathBuf> = std::fs::read_dir(&dir)
            .ctx("backup")?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().is_some_and(|n| {
                    n.to_string_lossy().starts_with("neuralis-auto-")
                        && n.to_string_lossy().ends_with(".zip")
                })
            })
            .collect();
        old.sort();
        let cut = old.len().saturating_sub(keep);
        old.drain(..cut).for_each(|p| drop(std::fs::remove_file(p)));
    }
    let size = out.metadata().map(|m| m.len()).unwrap_or(0);
    task.done("ok", &format!("{n} documents, verified"));
    app.event(
        "backup",
        "files",
        None,
        "",
        json!([]),
        "backup",
        &format!(
            "Backed up {n} documents and verified the copy{}",
            if missed > 0 {
                format!(" ({missed} were not on disk)")
            } else {
                String::new()
            }
        ),
        "ok",
        1,
    );
    Ok(json!({ "path": out, "size": size, "files": n }))
}

/// Reads every entry back and compares it with the manifest.
pub fn verify(p: &Path) -> Res<Value> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(p).ctx("Could not open the backup")?)
        .ctx("This is not a valid backup")?;
    let m: Value = serde_json::from_reader(
        z.by_name("manifest.json")
            .map_err(|_| "This zip is not a Neuralis backup")?,
    )
    .ctx("The backup's manifest is damaged")?;
    let files = m["files"]
        .as_object()
        .ok_or("The backup's manifest is damaged")?;
    for (n, h) in files {
        let mut f = z
            .by_name(n)
            .map_err(|_| format!("{n} is missing from the backup"))?;
        let mut x = blake3::Hasher::new();
        std::io::copy(&mut f, &mut x).map_err(|e| format!("{n} is damaged in the backup: {e}"))?;
        if x.finalize().to_hex()[..32] != *h[0].as_str().unwrap_or("") {
            return Err(format!("{n} does not match its recorded hash"));
        }
    }
    Ok(json!({ "files": files.len(), "created": m["created"], "version": m["version"] }))
}

pub fn list(app: &App) -> Res<Vec<Value>> {
    let dir = app.cfg.read().paths.backup.clone();
    let mut v: Vec<Value> = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("neuralis-") && e.file_name().to_string_lossy().ends_with(".zip")).filter_map(|e| {
        let m = e.metadata().ok()?;
        Some(json!({ "path": e.path(), "name": e.file_name().to_string_lossy(), "size": m.len(), "ts": m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64 }))
    }).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x["ts"].as_i64()));
    Ok(v)
}

/// Puts the documents of a backup into an empty folder, and/or schedules the database for the next start.
pub fn restore(app: &Arc<App>, file: &Path, dest: Option<&Path>, data: bool) -> Res<Value> {
    verify(file)?;
    let mut z = zip::ZipArchive::new(std::fs::File::open(file).ctx("backup")?).ctx("backup")?;
    let mut n = 0;
    if let Some(d) = dest {
        if d.exists()
            && std::fs::read_dir(d)
                .ctx("Could not open that folder")?
                .next()
                .is_some()
        {
            return Err("Choose an empty folder, so nothing gets overwritten".into());
        }
        for i in 0..z.len() {
            let mut f = z.by_index(i).ctx("backup")?;
            let Some(rel) = f.enclosed_name() else {
                return Err("The backup holds an unsafe path, so it was not restored".into());
            };
            let Ok(rel) = rel.strip_prefix("files") else {
                continue;
            };
            let to = d.join(rel);
            std::fs::create_dir_all(to.parent().unwrap()).ctx("restore")?;
            std::io::copy(&mut f, &mut std::fs::File::create(&to).ctx("restore")?)
                .ctx("Could not write a restored file")?;
            n += 1;
        }
    }
    if data {
        let home = app.cfg.read().home.clone();
        let to = home.join("restore.db");
        let mut b = vec![];
        z.by_name("neuralis.db")
            .ctx("backup")?
            .read_to_end(&mut b)
            .ctx("backup")?;
        atomic_write(&to, &b)?;
        crate::store::check_db(&to, "backup")?;
        let mut c = app.cfg.write();
        crate::config::merge(&mut c.settings, &json!({ "pendingRestore": to }));
        c.save()?;
    }
    Ok(json!({ "files": n, "restart": data }))
}

pub fn schedule(app: &Arc<App>) {
    let w = Arc::downgrade(app);
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(90));
        let Some(app) = w.upgrade() else { return };
        let (on, every, days) = {
            let c = app.cfg.read();
            (
                c.ready && c.s("/backup/auto").as_bool().unwrap_or(true),
                c.s("/backup/everyHours").as_i64().unwrap_or(24).max(1),
                c.s("/activity/retentionDays")
                    .as_i64()
                    .unwrap_or(365)
                    .max(1),
            )
        };
        let last = list(&app)
            .ok()
            .and_then(|v| v.first().and_then(|x| x["ts"].as_i64()))
            .unwrap_or(0);
        if on && now() - last > every * 3_600_000 && !app.graph.read().nodes.is_empty() {
            let _ = create(&app, true); // a failure is already in the activity feed
        }
        let _ = app.db.w().execute(
            "DELETE FROM events WHERE ts<?1",
            [now() - days * 86_400_000],
        );
        std::thread::sleep(Duration::from_secs(1800));
    });
}

/// what: `files` (zip), `graph` (json or graphml), `metadata` (csv).
pub fn export(app: &App, a: &Value) -> Res<Value> {
    let ids: Option<std::collections::HashSet<i64>> =
        match (a["ids"].as_array(), a["group"].as_i64()) {
            (Some(v), _) => Some(v.iter().filter_map(|x| x.as_i64()).collect()),
            (_, Some(g)) => Some(crate::groups::members(app, g)?.into_iter().collect()),
            _ => None,
        };
    let dir = app.cfg.read().paths.export.clone();
    std::fs::create_dir_all(&dir).ctx("Could not create the export folder")?;
    let g = app.graph.read();
    let has = |i: i64| ids.as_ref().is_none_or(|s| s.contains(&i));
    let nodes: Vec<_> = g.nodes.iter().filter(|n| has(n.id)).collect();
    let edges: Vec<_> = g.edges.iter().filter(|e| has(e.a) && has(e.b)).collect();
    let what = a["what"].as_str().unwrap_or("files");
    let fmt = a["format"].as_str().unwrap_or("json");
    let file = unique_path(&dir.join(format!(
        "neuralis-{what}-{}.{}",
        stamp(),
        match (what, fmt) {
            ("files", _) => "zip",
            ("metadata", _) => "csv",
            (_, "graphml") => "graphml",
            _ => "json",
        }
    )));
    match what {
        "files" => {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&file).ctx("export")?);
            let mut m = Map::new();
            let roots: std::collections::HashMap<PathBuf, i64> =
                index::roots(app)?.into_iter().map(|r| (r.1, r.0)).collect();
            for n in nodes.iter().filter(|n| n.id > 0) {
                let p = Path::new(&n.path);
                let base = roots
                    .keys()
                    .filter(|r| p.starts_with(r))
                    .max_by_key(|r| r.as_os_str().len());
                let rel = base
                    .map(|b| {
                        Path::new(b.file_name().unwrap_or_default())
                            .join(p.strip_prefix(b).unwrap())
                    })
                    .unwrap_or_else(|| n.name.clone().into());
                if p.exists() {
                    put(&mut z, &path_str(&rel).replace('\\', "/"), p, &mut m)?;
                }
            }
            z.finish().ctx("export")?;
        }
        "metadata" => {
            let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            let mut o = String::from(
                "\u{feff}name,path,kind,size,created,modified,cluster,connections,tags,summary\r\n",
            );
            let extra: std::collections::HashMap<i64, (String, String)> = app.db.r().prepare("SELECT id,COALESCE((SELECT group_concat(tag,' ') FROM tags t WHERE t.file=f.id),''),COALESCE(summary,'') FROM files f").ctx("db")?.query_map(params![], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?)))).ctx("db")?.flatten().collect();
            let day = |t: i64| {
                chrono::DateTime::from_timestamp_millis(t)
                    .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_default()
            };
            for n in nodes.iter().filter(|n| n.id > 0) {
                let e = extra.get(&n.id).cloned().unwrap_or_default();
                o += &[
                    q(&n.name),
                    q(&n.path),
                    crate::graph::KINDS[n.kind as usize].into(),
                    n.size.to_string(),
                    day(n.created),
                    day(n.modified),
                    q(g.clusters.get(&n.cluster).map(|s| s.as_str()).unwrap_or("")),
                    n.degree.to_string(),
                    q(&e.0),
                    q(&e.1),
                ]
                .join(",");
                o += "\r\n";
            }
            atomic_write(&file, o.as_bytes())?;
        }
        _ if fmt == "graphml" => {
            let x = |s: &str| {
                s.replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;")
                    .replace('"', "&quot;")
            };
            let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n<key id=\"label\" for=\"node\" attr.name=\"label\" attr.type=\"string\"/><key id=\"kind\" for=\"node\" attr.name=\"kind\" attr.type=\"string\"/><key id=\"rel\" for=\"edge\" attr.name=\"relationship\" attr.type=\"string\"/><key id=\"weight\" for=\"edge\" attr.name=\"weight\" attr.type=\"double\"/>\n<graph edgedefault=\"undirected\">\n");
            for n in &nodes {
                o += &format!("<node id=\"{}\"><data key=\"label\">{}</data><data key=\"kind\">{}</data></node>\n", n.id, x(&n.name), crate::graph::KINDS[n.kind as usize]);
            }
            for e in &edges {
                o += &format!("<edge source=\"{}\" target=\"{}\"><data key=\"rel\">{}</data><data key=\"weight\">{:.3}</data></edge>\n", e.a, e.b, crate::graph::EDGES[e.kind as usize], e.w);
            }
            atomic_write(&file, (o + "</graph>\n</graphml>\n").as_bytes())?;
        }
        _ => {
            let v = json!({ "nodes": nodes.iter().map(|n| json!({ "id": n.id, "name": n.name, "path": n.path, "kind": crate::graph::KINDS[n.kind as usize], "cluster": g.clusters.get(&n.cluster), "created": n.created, "modified": n.modified, "size": n.size })).collect::<Vec<_>>(), "edges": edges.iter().map(|e| json!({ "source": e.a, "target": e.b, "kind": crate::graph::EDGES[e.kind as usize], "weight": e.w })).collect::<Vec<_>>() });
            atomic_write(&file, &serde_json::to_vec_pretty(&v).ctx("export")?)?;
        }
    }
    Ok(
        json!({ "path": file, "nodes": nodes.len(), "edges": edges.len(), "size": file.metadata().map(|m| m.len()).unwrap_or(0) }),
    )
}
