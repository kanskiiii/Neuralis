//! Keeps the database in step with the disk: scanning, incremental re-indexing and live watching.
use crate::{extract, graph, util::*, App, Task};
use notify::Watcher;
use rayon::prelude::*;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

struct Found {
    root: i64,
    base: PathBuf,
    path: PathBuf,
    size: i64,
    modified: i64,
    created: i64,
}
#[derive(Default, Debug)]
pub struct Report {
    pub added: Vec<i64>,
    pub changed: Vec<i64>,
    pub moved: Vec<i64>,
    pub removed: usize,
    pub failed: usize,
    pub unchanged: usize,
    pub ignored: Vec<String>,
}
impl Report {
    pub fn json(&self) -> Value {
        json!({ "added": self.added.len(), "changed": self.changed.len(), "moved": self.moved.len(), "removed": self.removed, "failed": self.failed, "unchanged": self.unchanged, "ignored": self.ignored.iter().take(200).collect::<Vec<_>>(), "first": self.added.first().or(self.changed.first()).or(self.moved.first()) })
    }
}

pub fn ms(t: std::io::Result<std::time::SystemTime>) -> Option<i64> {
    t.ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as i64)
}
fn look(root: i64, base: &Path, path: &Path, m: &std::fs::Metadata) -> Found {
    let modified = ms(m.modified()).unwrap_or(0);
    Found {
        root,
        base: base.into(),
        path: path.into(),
        size: m.len() as i64,
        modified,
        created: ms(m.created()).unwrap_or(modified).min(modified),
    }
}
pub fn ignore_list(app: &App) -> HashSet<String> {
    app.cfg
        .read()
        .s("/indexing/ignore")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(|s| s.to_lowercase()))
        .collect()
}
fn skipped(name: &str, ignore: &HashSet<String>) -> bool {
    ignore.contains(&name.to_lowercase())
        || name.starts_with(".neuralis-") && name.ends_with(".tmp")
}
pub fn roots(app: &App) -> Res<Vec<(i64, PathBuf, bool)>> {
    let db = app.db.r();
    let mut st = db
        .prepare_cached("SELECT id,path,watch FROM roots")
        .ctx("db")?;
    let v = st
        .query_map([], |r| {
            Ok((r.get(0)?, PathBuf::from(r.get::<_, String>(1)?), r.get(2)?))
        })
        .ctx("db")?
        .flatten()
        .collect();
    Ok(v)
}
/// The innermost indexed folder that contains `p`.
pub fn root_of(app: &App, p: &Path) -> Option<(i64, PathBuf)> {
    roots(app)
        .ok()?
        .into_iter()
        .filter(|r| p.starts_with(&r.1))
        .max_by_key(|r| r.1.as_os_str().len())
        .map(|r| (r.0, r.1))
}

/// Walks a folder. Returns the files, the folders skipped by the ignore list, and what could not be read.
fn walk(app: &App, root: i64, base: &Path, from: &Path) -> (Vec<Found>, Vec<String>, Vec<String>) {
    let ignore = ignore_list(app);
    let nested: Vec<PathBuf> = roots(app)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.0 != root && r.1.starts_with(base) && r.1 != base)
        .map(|r| r.1)
        .collect();
    let (mut skipped_dirs, mut errors) = (vec![], vec![]);
    let mut out = vec![];
    let it = walkdir::WalkDir::new(from).into_iter().filter_entry(|e| {
        let n = e.file_name().to_string_lossy();
        let skip = e.depth() > 0 && skipped(&n, &ignore);
        if skip && e.file_type().is_dir() {
            skipped_dirs.push(path_str(e.path()));
        }
        !skip && !nested.iter().any(|x| x == e.path())
    });
    for e in it {
        match e {
            // The folder already told the size and dates, so the file is not opened for them.
            Ok(e) if e.file_type().is_file() => {
                out.extend(e.metadata().ok().map(|m| look(root, base, e.path(), &m)))
            }
            Err(e) => errors.push(e.to_string()),
            _ => {}
        }
    }
    (out, skipped_dirs, errors)
}

pub fn scan(app: &Arc<App>, root: i64, source: &str, force: bool) -> Res<Report> {
    scan_in(app, root, source, force, None)
}
/// Like `scan`, and reports its steps to `job`.
pub fn scan_in(
    app: &Arc<App>,
    root: i64,
    source: &str,
    force: bool,
    job: Option<&Task>,
) -> Res<Report> {
    let _busy = app.index_lock.lock();
    let base = app
        .db
        .r()
        .query_row("SELECT path FROM roots WHERE id=?1", [root], |r| {
            r.get::<_, String>(0)
        })
        .optional()
        .ctx("db")?
        .map(PathBuf::from)
        .ok_or("This folder is no longer in the vault")?;
    if !base.is_dir() {
        let t = format!(
            "{} is not reachable, so its documents were kept as they were",
            base.display()
        );
        app.event(
            "missing_root",
            "errors",
            None,
            &path_str(&base),
            json!([]),
            source,
            &t,
            "error",
            1,
        );
        return Err(t);
    }
    let mut round = walk(app, root, &base, &base);
    let known: Vec<(i64, String)> = {
        let db = app.db.r();
        let mut st = db
            .prepare_cached("SELECT id,path FROM files WHERE root=?1")
            .ctx("db")?;
        let v = st
            .query_map([root], |r| Ok((r.get(0)?, r.get(1)?)))
            .ctx("db")?
            .flatten()
            .collect();
        v
    };
    let missing = |found: &[Found]| -> Vec<i64> {
        let here: HashSet<String> = found.iter().map(|f| path_str(&f.path)).collect();
        known
            .iter()
            .filter(|k| !here.contains(&k.1))
            .map(|k| k.0)
            .collect()
    };
    if !missing(&round.0).is_empty() {
        // Perhaps moved during the walk to a place already passed: a second look finds it there.
        round = walk(app, root, &base, &base);
    }
    let (found, ignored, errors) = round;
    for e in errors.iter().take(5) {
        app.event(
            "unreadable",
            "errors",
            None,
            "",
            json!([]),
            source,
            &format!("Could not read: {e}"),
            "error",
            1,
        );
    }
    // A folder that could not be read is not the same as deleted files.
    let gone = if errors.is_empty() {
        missing(&found)
    } else {
        vec![]
    };
    let mut r = apply(
        app,
        found,
        gone,
        source,
        force,
        &format!(
            "Indexing {}",
            base.file_name().unwrap_or_default().to_string_lossy()
        ),
        job,
    )?;
    r.ignored = ignored;
    app.db
        .w()
        .execute(
            "UPDATE roots SET last_scan=?2 WHERE id=?1",
            params![root, now()],
        )
        .ctx("db")?;
    Ok(r)
}

/// Re-indexes specific paths: files, folders, or paths that no longer exist.
pub fn paths(app: &Arc<App>, list: &[PathBuf], source: &str) -> Res<Report> {
    paths_in(app, list, source, None)
}
pub fn paths_in(
    app: &Arc<App>,
    list: &[PathBuf],
    source: &str,
    job: Option<&Task>,
) -> Res<Report> {
    let _busy = app.index_lock.lock();
    let ignore = ignore_list(app);
    let (mut found, mut gone) = (vec![], vec![]);
    let mut seen = HashSet::new();
    let bases: Vec<(i64, PathBuf, bool)> = roots(app)?
        .into_iter()
        .map(|(id, p, _)| {
            let here = p.is_dir();
            (id, p, here)
        })
        .collect();
    // An import can bring a hundred thousand files at once.
    let metas: Vec<_> = list.par_iter().map(|p| std::fs::metadata(p).ok()).collect();
    for (p, m) in list.iter().zip(metas) {
        let Some((root, base, here)) = bases
            .iter()
            .filter(|r| p.starts_with(&r.1))
            .max_by_key(|r| r.1.as_os_str().len())
        else {
            continue;
        };
        let root = *root;
        let inner = p.strip_prefix(base).unwrap_or(p);
        // Documents of a folder that cannot be reached now are not deleted ones.
        if !here
            || inner
                .components()
                .any(|c| skipped(&c.as_os_str().to_string_lossy(), &ignore))
        {
            continue;
        }
        if m.as_ref().is_some_and(|m| m.is_dir()) {
            found.extend(
                walk(app, root, base, p)
                    .0
                    .into_iter()
                    .filter(|f| seen.insert(f.path.clone())),
            );
        } else if let Some(m) = m.filter(|m| m.is_file()) {
            if seen.insert(p.clone()) {
                found.push(look(root, base, p, &m));
            }
        } else if !p.exists() {
            let s = path_str(p);
            let db = app.db.r();
            let mut st = db
                .prepare_cached("SELECT id FROM files WHERE path=?1 OR substr(path,1,?3)=?2")
                .ctx("db")?;
            let pre = format!("{s}{}", std::path::MAIN_SEPARATOR);
            gone.extend(
                st.query_map(params![s, pre, pre.chars().count() as i64], |r| {
                    r.get::<_, i64>(0)
                })
                .ctx("db")?
                .flatten(),
            );
        }
    }
    if found.is_empty() && gone.is_empty() {
        return Ok(Report::default());
    }
    apply(app, found, gone, source, false, "Indexing", job)
}

struct Ready {
    f: Found,
    hash: String,
    doc: Option<extract::Doc>,
    terms: Vec<(String, f32)>,
    old: Option<(i64, String)>,
}

type Known = HashMap<String, (i64, i64, i64, String)>;
fn read(f: Found, known: &Known, force: bool, max: u64) -> Ready {
    // A small file is opened once, for its content and its text.
    let body = (f.size <= 1 << 20)
        .then(|| std::fs::read(&f.path).ok())
        .flatten();
    let hash = match &body {
        Some(b) => hash_bytes(b),
        None => hash_file(&f.path).unwrap_or_default(),
    };
    let old = known.get(&path_str(&f.path)).map(|k| (k.0, k.3.clone()));
    let same = !force && !hash.is_empty() && old.as_ref().is_some_and(|o| o.1 == hash);
    let doc = (!same).then(|| extract::extract_read(&f.path, f.size as u64, max, body));
    let terms = doc
        .as_ref()
        .map(|d| extract::terms(&d.title, &d.tags, &d.text))
        .unwrap_or_default();
    Ready {
        f,
        hash,
        doc,
        terms,
        old,
    }
}

#[allow(clippy::too_many_arguments)]
fn apply(
    app: &Arc<App>,
    found: Vec<Found>,
    gone: Vec<i64>,
    source: &str,
    force: bool,
    label: &str,
    job: Option<&Task>,
) -> Res<Report> {
    let mut rep = Report::default();
    let known: Known = {
        let db = app.db.r();
        let mut st = db
            .prepare_cached("SELECT path,id,size,modified,hash FROM files")
            .ctx("db")?;
        let v = st
            .query_map([], |r| {
                Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            })
            .ctx("db")?
            .flatten()
            .collect();
        v
    };
    let total = found.len();
    let todo: Vec<Found> = found
        .into_iter()
        .filter(|f| {
            force
                || known
                    .get(&path_str(&f.path))
                    .is_none_or(|k| k.1 != f.size || k.2 != f.modified)
        })
        .collect();
    rep.unchanged = total - todo.len();
    let max = app
        .cfg
        .read()
        .s("/indexing/maxTextMb")
        .as_u64()
        .unwrap_or(8)
        .max(1)
        << 20;
    // A file that vanished while one with the same content appeared was moved: it keeps its identity.
    // Its disappearance may not be reported yet, so every file with that content is looked at.
    let left: HashSet<i64> = gone.iter().copied().collect();
    let bases: Vec<PathBuf> = roots(app)?
        .into_iter()
        .map(|r| r.1)
        .filter(|b| b.is_dir())
        .collect();
    let away =
        |p: &str| !Path::new(p).exists() && bases.iter().any(|b| Path::new(p).starts_with(b));
    let mut lost: HashMap<String, Vec<(i64, String)>> = HashMap::new();
    if todo.iter().any(|f| !known.contains_key(&path_str(&f.path))) {
        // Empty and unreadable files all look alike. The size does not tell: it can be from before the file was written.
        let empty = hash_bytes(b"");
        for (p, k) in known
            .iter()
            .filter(|(_, k)| !k.3.is_empty() && k.3 != empty)
        {
            lost.entry(k.3.clone()).or_default().push((k.0, p.clone()));
        }
    }
    let mut kept: HashSet<i64> = HashSet::new();
    let task = (job.is_none() && todo.len() > 40).then(|| app.task(label, todo.len()));
    if let Some(j) = job.filter(|_| !todo.is_empty()) {
        j.step("read", todo.len(), "");
    }
    let all = todo.len();
    let mut done = 0;
    let mut last = Instant::now();
    let mut pause = Duration::from_millis(900);
    // One thread reads ahead while this one writes.
    let (send, ready) = mpsc::sync_channel::<Vec<Ready>>(1);
    std::thread::scope(|scope| -> Res<()> {
    let known = &known;
    scope.spawn(move || {
        let count = AtomicUsize::new(0);
        let mut it = todo.into_iter().peekable();
        while it.peek().is_some() {
            // Enough files to keep every core busy, but not so much text that memory fills up.
            let (mut batch, mut bytes) = (vec![], 0);
            while batch.len() < 384 && bytes < 48 << 20 {
                let Some(f) = it.next() else { break };
                bytes += f.size.min(max as i64);
                batch.push(f);
            }
            let read = batch
                .into_par_iter()
                .map(|f| {
                    let r = read(f, known, force, max);
                    if let Some(j) = job {
                        let n = count.fetch_add(1, Ordering::Relaxed) + 1;
                        let name = r.f.path.file_name().unwrap_or_default();
                        j.at(n, &name.to_string_lossy(), None);
                    }
                    r
                })
                .collect();
            if send.send(read).is_err() {
                return;
            }
        }
    });
    for ready in ready {
        let mut files = vec![];
        app.db.tx(|t| {
            for r in &ready {
                let path = path_str(&r.f.path);
                let Some(d) = &r.doc else {
                    t.prepare_cached("UPDATE files SET modified=?2,size=?3 WHERE path=?1").ctx("db")?.execute(params![path, r.f.modified, r.f.size]).ctx("db")?;
                    continue;
                };
                let name = r.f.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let ext = extract::ext_of(&name);
                let rel = path_str(r.f.path.strip_prefix(&r.f.base).unwrap_or(&r.f.path));
                let mut id = r.old.as_ref().map(|o| o.0);
                let mut moved = false;
                if id.is_none() {
                    if let Some((oid, op)) = lost.get_mut(&r.hash).and_then(|v| std::iter::from_fn(|| v.pop()).find(|o| left.contains(&o.0) || away(&o.1))) {
                        repath(t, &op, &path)?;
                        kept.insert(oid);
                        id = Some(oid);
                        moved = true;
                    }
                }
                let mut kind = extract::kind_of(&ext);
                if kind == "note" || kind == "document" {
                    let low = format!("/{}", rel.replace('\\', "/").to_lowercase());
                    let research = low.contains("/research") || low.contains("/papers") || d.tags.iter().any(|t| t == "research" || t == "paper");
                    if research || d.meta.get("type").and_then(|v| v.as_str()) == Some("research") {
                        kind = "research";
                    }
                }
                let created = ["created", "date"].iter().find_map(|k| d.meta.get(*k)?.as_str().and_then(|s| chrono::NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok())).map(|d| d.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp_millis()).filter(|c| *c < now()).unwrap_or(r.f.created);
                let status = if d.error.is_some() { "error" } else { "ok" };
                let meta = Value::Object(d.meta.clone()).to_string();
                let id: i64 = t
                    .prepare_cached("INSERT INTO files(root,path,rel,name,ext,kind,mime,size,hash,created,modified,added,indexed,status,error,title,preview,words,meta) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?12,?13,?14,?15,?16,?17,?18)
                        ON CONFLICT(path) DO UPDATE SET root=excluded.root,rel=excluded.rel,name=excluded.name,ext=excluded.ext,kind=excluded.kind,mime=excluded.mime,size=excluded.size,hash=excluded.hash,created=excluded.created,modified=excluded.modified,indexed=excluded.indexed,status=excluded.status,error=excluded.error,title=excluded.title,preview=excluded.preview,words=excluded.words,meta=excluded.meta RETURNING id")
                    .ctx("db")?
                    .query_row(params![r.f.root, path, rel, name, ext, kind, extract::mime_of(&ext), r.f.size, r.hash, created, r.f.modified, now(), status, d.error, d.title, d.preview, d.words as i64, meta], |x| x.get(0))
                    .ctx("Could not save a document")?;
                let was_known = r.old.is_some();
                t.prepare_cached("DELETE FROM tags WHERE file=?1 AND manual=0").ctx("db")?.execute([id]).ctx("db")?;
                for g in &d.tags {
                    t.prepare_cached("INSERT OR IGNORE INTO tags(file,tag) VALUES(?1,?2)").ctx("db")?.execute(params![id, g]).ctx("db")?;
                }
                t.prepare_cached("DELETE FROM links WHERE file=?1").ctx("db")?.execute([id]).ctx("db")?;
                for (l, k) in &d.links {
                    t.prepare_cached("INSERT OR IGNORE INTO links(file,target,kind) VALUES(?1,?2,?3)").ctx("db")?.execute(params![id, l, k]).ctx("db")?;
                }
                t.prepare_cached("DELETE FROM idx.fts WHERE rowid=?1").ctx("db")?.execute([id]).ctx("db")?;
                let tags = d.tags.iter().cloned().collect::<Vec<_>>().join(" ");
                t.prepare_cached("INSERT INTO idx.fts(rowid,name,path,tags,body) VALUES(?1,?2,?3,?4,?5)").ctx("db")?.execute(params![id, format!("{name} {} {}", d.title, extract::aliases(&d.meta).join(" ")), rel, tags, d.text]).ctx("Could not index the text")?;
                t.prepare_cached("INSERT OR REPLACE INTO idx.terms(file,terms) VALUES(?1,?2)").ctx("db")?.execute(params![id, json!(r.terms).to_string()]).ctx("db")?;
                files.push((id, name, r.terms.clone(), was_known, moved, d.error.clone()));
            }
            Ok(())
        })?;
        {
            let mut tm = app.terms.write();
            files.iter().for_each(|(id, _, t, ..)| tm.set(*id, t));
        }
        done += ready.len();
        let ids: Vec<i64> = files.iter().map(|f| f.0).collect();
        graph::update_similar(app, &ids)?;
        for (id, name, _, known, moved, err) in &files {
            let (ty, cat, text) = match (known, moved) {
                (true, _) => ("modified", "files", format!("Updated {name}")),
                (_, true) => ("moved", "files", format!("Moved {name}")),
                _ => ("imported", "imports", format!("Added {name}")),
            };
            match (known, moved) {
                (true, _) => rep.changed.push(*id),
                (_, true) => rep.moved.push(*id),
                _ => rep.added.push(*id),
            }
            if let Some(e) = err {
                rep.failed += 1;
                if rep.failed <= 20 {
                    app.event(
                        "index_error",
                        "errors",
                        Some(*id),
                        name,
                        json!([]),
                        source,
                        &format!("{name}: {e}"),
                        "error",
                        1,
                    );
                }
            }
            if all <= 8 {
                app.event(ty, cat, Some(*id), name, json!([]), source, &text, "ok", 1);
            }
        }
        if all > 8 && !ids.is_empty() {
            app.emit("burst", json!({ "ids": ids, "type": if files.iter().any(|f| !f.3) { "imported" } else { "indexed" } }));
        }
        if let Some(t) = &task {
            t.progress(done);
        }
        // The brain grows while a large import runs, without rebuilding more than a tenth of the time.
        if done < all && last.elapsed() > pause {
            let s = Instant::now();
            graph::refresh(app, None, source)?;
            pause = (s.elapsed() * 9).max(Duration::from_millis(900));
            last = Instant::now();
        }
    }
    Ok(())
    })?;
    if all > 1000 {
        let _ = app.db.w().execute_batch("PRAGMA shrink_memory");
    }
    // Whatever is still missing was deleted.
    let gone: Vec<i64> = gone.into_iter().filter(|g| !kept.contains(g)).collect();
    if !gone.is_empty() {
        let mut names = vec![];
        app.db.tx(|t| {
            for g in &gone {
                names.extend(
                    t.query_row("SELECT name FROM files WHERE id=?1", [g], |r| {
                        r.get::<_, String>(0)
                    })
                    .optional()
                    .ctx("db")?,
                );
                forget(t, *g)?;
            }
            Ok(())
        })?;
        let mut tm = app.terms.write();
        gone.iter().for_each(|g| tm.remove(*g));
        drop(tm);
        rep.removed = gone.len();
        let text = if gone.len() == 1 {
            format!("Removed {}", names.first().cloned().unwrap_or_default())
        } else {
            format!(
                "Removed {} documents that are no longer on disk",
                gone.len()
            )
        };
        app.event(
            "deleted",
            "files",
            None,
            names.first().map(|s| s.as_str()).unwrap_or(""),
            json!(gone.iter().take(40).collect::<Vec<_>>()),
            source,
            &text,
            "ok",
            gone.len() as i64,
        );
    }
    if all > 8 {
        let (a, c) = (rep.added.len(), rep.changed.len());
        if a > 0 {
            app.event(
                "imported",
                "imports",
                rep.added.first().copied(),
                "",
                json!(rep.added.iter().take(60).collect::<Vec<_>>()),
                source,
                &format!("Added {a} documents"),
                "ok",
                a as i64,
            );
        }
        if c > 0 {
            app.event(
                "indexed",
                "indexing",
                rep.changed.first().copied(),
                "",
                json!(rep.changed.iter().take(60).collect::<Vec<_>>()),
                source,
                &format!("Indexed {c} documents"),
                "ok",
                c as i64,
            );
        }
    }
    if all > 0 || !gone.is_empty() {
        if let Some(j) = job {
            j.step("connect", 0, "");
        }
        graph::refresh(app, None, source)?;
    }
    if let Some(t) = task {
        t.done(
            "ok",
            &format!(
                "{} added, {} updated, {} could not be read fully",
                rep.added.len(),
                rep.changed.len(),
                rep.failed
            ),
        );
    }
    Ok(rep)
}

pub fn forget(t: &rusqlite::Transaction, id: i64) -> Res<()> {
    for q in [
        "DELETE FROM files WHERE id=?1",
        "DELETE FROM idx.fts WHERE rowid=?1",
        "DELETE FROM idx.terms WHERE file=?1",
        "DELETE FROM idx.sim WHERE a=?1 OR b=?1",
    ] {
        t.prepare_cached(q).ctx("db")?.execute([id]).ctx("db")?;
    }
    Ok(())
}

/// Moves everything stored about a path to its new path.
pub fn repath(t: &rusqlite::Transaction, old: &str, new: &str) -> Res<()> {
    for q in [
        "UPDATE files SET path=?2 WHERE path=?1",
        "UPDATE OR IGNORE edges SET a=?2 WHERE a=?1",
        "UPDATE OR IGNORE edges SET b=?2 WHERE b=?1",
        "UPDATE versions SET path=?2 WHERE path=?1",
        "UPDATE copies SET dest=?2 WHERE dest=?1",
        "UPDATE OR IGNORE group_rules SET value=?2 WHERE type='file' AND value=?1",
    ] {
        t.execute(q, [old, new]).ctx("db")?;
    }
    Ok(())
}

/// Forgets the search index and similarity data and reads every file again. User data is untouched.
pub fn rebuild(app: &Arc<App>) -> Res<Value> {
    {
        let _busy = app.index_lock.lock();
        app.db.tx(|t| {
            t.execute_batch("DELETE FROM idx.fts; DELETE FROM idx.terms; DELETE FROM idx.sim;")
                .ctx("db")
        })?;
        *app.terms.write() = Default::default();
    }
    let mut n = 0;
    for (r, p, _) in roots(app)? {
        if p.is_dir() {
            let x = scan(app, r, "user", true)?;
            n += x.added.len() + x.changed.len();
        }
    }
    graph::refresh(app, Some(true), "user")?;
    Ok(json!({ "indexed": n }))
}

pub fn load_terms(app: &App) -> Res<()> {
    let db = app.db.r();
    let mut st = db.prepare("SELECT file,terms FROM idx.terms").ctx("db")?;
    let list: Vec<(i64, String)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .ctx("db")?
        .flatten()
        .collect();
    let parsed: Vec<(i64, Vec<(String, f32)>)> = list
        .into_par_iter()
        .filter_map(|(f, t)| serde_json::from_str(&t).ok().map(|t| (f, t)))
        .collect();
    let mut tm = app.terms.write();
    parsed.iter().for_each(|(f, t)| tm.set(*f, t));
    Ok(())
}

// ---- live watching -----------------------------------------------------------------------------------------

pub enum Job {
    Changed(PathBuf),
    Rescan,
    Roots,
    Stop,
}

pub fn watch(app: &Arc<App>) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    let send = tx.clone();
    let weak = Arc::downgrade(app);
    std::thread::spawn(move || {
        let mk = move || {
            let send = send.clone();
            notify::recommended_watcher(move |e: notify::Result<notify::Event>| match e {
                Ok(e) if e.need_rescan() => drop(send.send(Job::Rescan)),
                Ok(e) if !matches!(e.kind, notify::EventKind::Access(_)) => e
                    .paths
                    .into_iter()
                    .for_each(|p| drop(send.send(Job::Changed(p)))),
                Err(_) => drop(send.send(Job::Rescan)),
                _ => {}
            })
        };
        let mut w = None;
        let mut pending: HashSet<PathBuf> = HashSet::new();
        let (mut first, mut rescan, mut held) = (Instant::now(), false, false);
        loop {
            let mut cut = false;
            let wait = if pending.is_empty() && !rescan {
                Duration::from_secs(3600)
            } else {
                Duration::from_millis(350)
            };
            match rx.recv_timeout(wait) {
                Ok(Job::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Ok(Job::Roots) => {
                    let Some(app) = weak.upgrade() else { return };
                    let mut fresh = match mk() {
                        Ok(x) => x,
                        Err(e) => {
                            app.event(
                                "watch_error",
                                "errors",
                                None,
                                "",
                                json!([]),
                                "disk",
                                &format!("Live watching is off: {e}"),
                                "error",
                                1,
                            );
                            continue;
                        }
                    };
                    for (_, p, on) in roots(&app).unwrap_or_default() {
                        if on && p.is_dir() {
                            if let Err(e) = fresh.watch(&p, notify::RecursiveMode::Recursive) {
                                app.event(
                                    "watch_error",
                                    "errors",
                                    None,
                                    "",
                                    json!([]),
                                    "disk",
                                    &format!("Cannot watch {}: {e}", p.display()),
                                    "error",
                                    1,
                                );
                            }
                        }
                    }
                    drop(w.replace(fresh)); // the old watcher stops here
                    rescan = true; // what changed before watching began
                }
                Ok(Job::Rescan) => rescan = true,
                Ok(Job::Changed(p)) => {
                    if pending.is_empty() {
                        first = Instant::now();
                    }
                    pending.insert(p);
                    if first.elapsed() < Duration::from_secs(4) {
                        continue;
                    }
                    cut = true;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if pending.is_empty() && !rescan {
                continue;
            }
            let Some(app) = weak.upgrade() else { return };
            if app.importing.load(Ordering::SeqCst) > 0 {
                continue;
            }
            let r = if std::mem::take(&mut rescan) {
                pending.clear();
                roots(&app)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|r| r.2)
                    .try_for_each(|(r, ..)| scan(&app, r, "disk", false).map(drop))
            } else {
                // A path that is gone waits one round: its new place may be reported a moment later.
                let hold = cut || !held;
                let (list, later): (HashSet<PathBuf>, HashSet<PathBuf>) =
                    pending.drain().partition(|p| !hold || p.exists());
                pending = later;
                held = !pending.is_empty();
                first = Instant::now();
                paths(&app, &Vec::from_iter(list), "disk").map(drop)
            };
            if let Err(e) = r {
                app.event(
                    "index_error",
                    "errors",
                    None,
                    "",
                    json!([]),
                    "disk",
                    &e,
                    "error",
                    1,
                );
            }
        }
    });
    tx
}
