//! Where data lives, and moving it safely: copy, verify every file, switch, and only then deal with the old location.
use crate::{
    config::{Config, PATH_KEYS},
    index,
    util::*,
    vault, App,
};
use rusqlite::{params, Connection, OpenFlags};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn dir_size(p: &Path) -> (u64, u64) {
    walkdir::WalkDir::new(p)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .fold((0, 0), |a, m| (a.0 + 1, a.1 + m.len()))
}
fn free_space(p: &Path) -> Option<(u64, u64, String)> {
    let mut q = p;
    while !q.exists() {
        q = q.parent()?;
    }
    let q = vault::strip_unc(q.canonicalize().ok()?);
    let d = sysinfo::Disks::new_with_refreshed_list();
    d.iter()
        .filter(|d| q.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| {
            (
                d.available_space(),
                d.total_space(),
                path_str(d.mount_point()),
            )
        })
}

pub fn info(app: &App) -> Res<Value> {
    let c = app.cfg.read();
    let mut out = vec![];
    for k in PATH_KEYS {
        let p = c.paths.get(k).unwrap();
        let (files, size) = if p.exists() { dir_size(p) } else { (0, 0) };
        let f = free_space(p);
        out.push(json!({ "key": k, "path": p, "exists": p.exists(), "files": files, "size": size, "free": f.as_ref().map(|x| x.0), "total": f.as_ref().map(|x| x.1), "drive": f.map(|x| x.2), "pending": c.s("/pendingMoves").get(k) }));
    }
    let sz = |p: PathBuf| {
        ["", "-wal"]
            .iter()
            .filter_map(|s| std::fs::metadata(format!("{}{s}", p.display())).ok())
            .map(|m| m.len())
            .sum::<u64>()
    };
    let (dbs, idx) = (sz(c.db_file()), sz(c.index_file()));
    drop(c);
    let (n, bytes, last): (i64, i64, Option<i64>) = app
        .db
        .r()
        .query_row(
            "SELECT count(*),COALESCE(sum(size),0),(SELECT max(last_scan) FROM roots) FROM files",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ctx("db")?;
    Ok(
        json!({ "locations": out, "files": n, "bytes": bytes, "database": dbs, "index": idx, "lastIndexed": last }),
    )
}

/// Changes a location. Documents move now; the databases move on the next start, before anything opens them.
pub fn relocate(app: &Arc<App>, key: &str, dest: &str, cleanup: bool) -> Res<Value> {
    let dest = normalize(Path::new(dest));
    if !dest.is_absolute() || dest.parent().is_none() {
        return Err("Choose a folder, not a whole drive".into());
    }
    let old = app
        .cfg
        .read()
        .paths
        .get(key)
        .cloned()
        .ok_or("Unknown location")?;
    let old = old.canonicalize().map(vault::strip_unc).unwrap_or(old);
    if dest == old {
        return Ok(json!({ "same": true }));
    }
    std::fs::create_dir_all(&dest).ctx("Could not create that folder")?;
    let dest = dest.canonicalize().map(vault::strip_unc).unwrap_or(dest);
    let probe = dest.join(format!(".neuralis-{}.tmp", rand_id(4)));
    std::fs::write(&probe, b"ok")
        .and_then(|_| std::fs::remove_file(&probe))
        .ctx("Neuralis cannot write to that folder")?;
    match key {
        "database" | "index" => {
            let mut c = app.cfg.write();
            crate::config::merge(&mut c.settings, &json!({ "pendingMoves": { key: dest } }));
            c.save()?;
            Ok(json!({ "restart": true }))
        }
        "cache" | "backup" | "export" => {
            let mut c = app.cfg.write();
            c.paths.set(key, dest);
            c.save()?;
            Ok(json!({ "kept": old }))
        }
        _ => move_documents(app, key, &old, &dest, cleanup),
    }
}

fn move_documents(app: &Arc<App>, key: &str, old: &Path, dest: &Path, cleanup: bool) -> Res<Value> {
    if dest.starts_with(old) || old.starts_with(dest) {
        return Err("The new folder and the old one cannot be inside each other".into());
    }
    let files: Vec<PathBuf> = if old.is_dir() {
        walkdir::WalkDir::new(old)
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .ctx("Could not read the current folder")?
            .into_iter()
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .collect()
    } else {
        vec![]
    };
    let need: u64 = files
        .iter()
        .filter_map(|f| f.metadata().ok())
        .map(|m| m.len())
        .sum();
    if free_space(dest).is_some_and(|f| f.0 < need + (64 << 20)) {
        return Err("There is not enough free space at the new location".into());
    }
    if let Some(f) = files
        .iter()
        .find(|f| dest.join(f.strip_prefix(old).unwrap()).exists())
    {
        return Err(format!(
            "{} already exists at the new location. Choose an empty folder.",
            f.strip_prefix(old).unwrap().display()
        ));
    }
    let _busy = app.index_lock.lock();
    let task = app.task("Copying and verifying documents", files.len());
    let mut made = vec![];
    for (i, f) in files.iter().enumerate() {
        let to = dest.join(f.strip_prefix(old).unwrap());
        if let Err(e) = vault::copy_verified(f, &to) {
            made.iter()
                .for_each(|p: &PathBuf| drop(std::fs::remove_file(p)));
            task.done("error", &e);
            return Err(format!("{e}. Nothing was changed."));
        }
        made.push(to);
        if i % 20 == 0 {
            task.progress(i);
        }
    }
    // Everything is verified: point the vault at the new place.
    let sep = std::path::MAIN_SEPARATOR;
    let (o, d) = (path_str(old), path_str(dest));
    let pre = format!("{o}{sep}");
    app.db.tx(|t| {
        t.execute("UPDATE roots SET path=?2 WHERE path=?1", [&o, &d]).ctx("db")?;
        let list: Vec<String> = {
            let mut st = t.prepare("SELECT path FROM files WHERE substr(path,1,?2)=?1").ctx("db")?;
            let v = st.query_map(params![pre, pre.chars().count() as i64], |r| r.get(0)).ctx("db")?.flatten().collect();
            v
        };
        for p in &list {
            index::repath(t, p, &format!("{d}{sep}{}", &p[pre.len()..]))?;
        }
        for q in ["UPDATE OR IGNORE folders SET path=?2||substr(path,?3) WHERE path=?1 OR substr(path,1,?3)=?4", "UPDATE OR IGNORE group_rules SET value=?2||substr(value,?3) WHERE type='folder' AND (value=?1 OR substr(value,1,?3)=?4)"] {
            t.execute(q, params![o, d, pre.chars().count() as i64, pre]).ctx("db")?;
        }
        Ok(())
    })?;
    {
        let mut c = app.cfg.write();
        for k in ["notes", "imports", "attachments"] {
            let p = c.paths.get(k).unwrap().clone();
            if let Ok(r) = p.strip_prefix(old) {
                c.paths.set(
                    k,
                    if r.as_os_str().is_empty() {
                        dest.into()
                    } else {
                        dest.join(r)
                    },
                );
            }
        }
        c.paths.set(key, dest.into());
        c.save()?;
    }
    if index::root_of(app, dest).is_none() {
        let id = vault::add_root(app, dest, "vault", true)?;
        app.db
            .w()
            .execute(
                "UPDATE files SET root=?1 WHERE substr(path,1,?3)=?2",
                params![id, format!("{d}{sep}"), (d.chars().count() + 1) as i64],
            )
            .ctx("db")?;
    }
    drop(_busy);
    let mut kept = Some(old.to_path_buf());
    if cleanup && old.is_dir() {
        let r = if std::env::var_os("NEURALIS_NO_TRASH").is_some() {
            Err("off".to_string())
        } else {
            trash::delete(old).map_err(|e| e.to_string())
        };
        if r.is_ok() {
            kept = None;
        }
    }
    task.done("ok", &format!("{} files copied and verified", files.len()));
    app.rewatch();
    for (r, p, _) in index::roots(app)? {
        if p.starts_with(dest) || dest.starts_with(&p) || old.starts_with(&p) {
            index::scan(app, r, "user", false)?;
        }
    }
    crate::graph::refresh(app, None, "user")?;
    Ok(json!({ "files": files.len(), "kept": kept }))
}

/// Runs before the databases open. A failed move leaves everything where it was.
pub fn finish_pending_moves(c: &mut Config) -> Res<()> {
    if let Some(z) = c.s("/pendingRestore").as_str().map(PathBuf::from) {
        let r = (|| -> Res<()> {
            check_db(&z, "neuralis")?;
            let cur = c.db_file();
            if cur.exists() {
                fold_wal(&cur)?;
                std::fs::rename(&cur, cur.with_file_name(format!("replaced-{}.db", stamp())))
                    .ctx("Could not set the current database aside")?;
            }
            std::fs::create_dir_all(cur.parent().unwrap()).ctx("db")?;
            std::fs::copy(&z, &cur).ctx("Could not restore the database")?;
            let _ = std::fs::remove_file(c.index_file());
            for s in ["-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{}{s}", c.index_file().display()));
            }
            Ok(())
        })();
        let msg = r.err();
        crate::config::merge(
            &mut c.settings,
            &json!({ "pendingRestore": null, "lastNotice": msg.unwrap_or_else(|| "Your Neuralis data was restored from the backup. The previous database was kept next to it.".into()) }),
        );
        c.save()?;
    }
    let Some(m) = c.s("/pendingMoves").as_object().cloned() else {
        return Ok(());
    };
    for (k, d) in m {
        let Some(d) = d.as_str().map(PathBuf::from) else {
            continue;
        };
        let (from, name) = if k == "database" {
            (c.db_file(), "neuralis.db")
        } else {
            (c.index_file(), "index.db")
        };
        let to = d.join(name);
        let r = (|| -> Res<()> {
            if to.exists() {
                return Err(format!("{} already exists", to.display()));
            }
            if from.exists() {
                fold_wal(&from)?;
                std::fs::create_dir_all(&d).ctx("Could not create the folder")?;
                let part = d.join(format!("{name}.partial"));
                std::fs::copy(&from, &part).ctx("Could not copy the database")?;
                if hash_file(&from)? != hash_file(&part)? {
                    let _ = std::fs::remove_file(&part);
                    return Err("the copy did not match the original".into());
                }
                check_db(&part, &k)?;
                std::fs::rename(&part, &to).ctx("Could not finish the move")?;
            }
            Ok(())
        })();
        let note = match r {
            Ok(()) => {
                c.paths.set(&k, d.clone());
                format!(
                    "The {k} now lives in {}. The old copy was kept.",
                    d.display()
                )
            }
            Err(e) => format!("The {k} was not moved: {e}. It stays where it was."),
        };
        crate::config::merge(&mut c.settings, &json!({ "lastNotice": note }));
    }
    crate::config::merge(&mut c.settings, &json!({ "pendingMoves": null }));
    c.save()
}
fn fold_wal(p: &Path) -> Res<()> {
    Connection::open(p)
        .ctx("db")?
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .ctx("Could not settle the database")
}
pub fn check_db(p: &Path, what: &str) -> Res<()> {
    let c = Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .ctx("Could not open the copy")?;
    let r: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .ctx("Could not check the copy")?;
    if r == "ok" {
        Ok(())
    } else {
        Err(format!(
            "the {what} database failed its integrity check: {r}"
        ))
    }
}
