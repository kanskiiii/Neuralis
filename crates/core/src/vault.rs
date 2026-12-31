//! Everything that touches the user's files. Rules: never overwrite silently, keep the previous version, delete to the recycle bin.
use crate::{db::rows, extract, index, util::*, App, Quiet, Task};
use parking_lot::Mutex;
use regex::Regex;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

pub fn path_of(app: &App, id: i64) -> Res<PathBuf> {
    let q = if id < 0 {
        ("SELECT path FROM folders WHERE id=?1", -id)
    } else {
        ("SELECT path FROM files WHERE id=?1", id)
    };
    app.db
        .r()
        .query_row(q.0, [q.1], |r| r.get::<_, String>(0))
        .optional()
        .ctx("db")?
        .map(PathBuf::from)
        .ok_or_else(|| "This document is no longer in the vault".into())
}
/// Accepts an id, a full path, or a path or name relative to an indexed folder. Only indexed files are ever returned.
pub fn find(app: &App, key: &Value) -> Res<i64> {
    if let Some(i) = key.as_i64() {
        return path_of(app, i).map(|_| i);
    }
    let s = key
        .as_str()
        .ok_or("Say which document: a path, name or id")?
        .trim();
    if let Ok(i) = s.parse::<i64>() {
        if path_of(app, i).is_ok() {
            return Ok(i);
        }
    }
    let g = app.graph.read();
    let n = s.replace('\\', "/").to_lowercase();
    let n = n
        .trim_start_matches("./")
        .trim_start_matches("[[")
        .trim_end_matches("]]");
    let m = |p: &str| p.replace('\\', "/").to_lowercase();
    let hit = g
        .nodes
        .iter()
        .find(|x| m(&x.path) == n)
        .or_else(|| {
            g.nodes.iter().filter(|x| x.id > 0).find(|x| {
                m(&x.path).ends_with(&format!("/{n}")) || m(&x.path).ends_with(&format!("/{n}.md"))
            })
        })
        .or_else(|| g.nodes.iter().find(|x| x.name.to_lowercase() == n));
    hit.map(|x| x.id)
        .ok_or_else(|| format!("There is no document called “{s}” in the vault"))
}
/// Turns a user or AI supplied folder into a real one inside an indexed folder.
pub fn folder(app: &App, dir: Option<&str>) -> Res<PathBuf> {
    let c = app.cfg.read().paths.clone();
    let d = match dir.map(str::trim).filter(|d| !d.is_empty() && *d != ".") {
        None => c.notes.clone(),
        Some(d) => {
            let p = Path::new(d);
            normalize(&if p.is_absolute() {
                p.to_path_buf()
            } else {
                c.vault.join(d)
            })
        }
    };
    let ok = index::roots(app)?.iter().any(|r| inside(&d, &r.1));
    ok.then_some(d.clone()).ok_or_else(|| {
        format!(
            "{} is outside your vault and connected folders",
            d.display()
        )
    })
}

pub fn read(app: &App, id: i64) -> Res<Value> {
    let p = path_of(app, id)?;
    let f = rows(&app.db.r(), "SELECT id,name,title,path,rel,ext,kind,mime,size,hash,created,modified,status,error,words,meta AS meta_json,favorite,color,summary FROM files WHERE id=?1", [id])?.pop().ok_or("This document is no longer in the vault")?;
    app.db.w().execute("INSERT INTO opened(file,ts) VALUES(?1,?2) ON CONFLICT(file) DO UPDATE SET ts=excluded.ts", params![id, now()]).ctx("db")?;
    let size = std::fs::metadata(&p)
        .map_err(|_| format!("{} is not on the disk any more", p.display()))?
        .len();
    let mut out = f;
    let ext = out["ext"].as_str().unwrap_or("").to_string();
    match ext.as_str() {
        "docx" => out["html"] = json!(extract::docx_html(&p)?),
        "xlsx" | "xls" | "xlsm" | "xlsb" | "ods" => {
            out["sheets"] = json!(extract::sheets(&p, 5000)?)
        }
        "pptx" | "odt" | "odp" | "epub" => {
            out["text"] = json!(app
                .db
                .r()
                .query_row("SELECT body FROM idx.fts WHERE rowid=?1", [id], |r| r
                    .get::<_, String>(0))
                .unwrap_or_default())
        }
        "pdf" => {}
        _ if extract::kind_of(&ext) == "image" && ext != "svg" => {}
        _ if size > 12 << 20 => out["tooBig"] = json!(true),
        _ => {
            let b = std::fs::read(&p).ctx("Could not read the file")?;
            if let Some((t, enc)) = extract::decode(&b) {
                out["hash"] = json!(hash_bytes(&b));
                out["editable"] = json!(
                    enc.starts_with("utf-8")
                        && !std::fs::metadata(&p)
                            .map(|m| m.permissions().readonly())
                            .unwrap_or(true)
                );
                out["encoding"] = json!(enc);
                out["crlf"] = json!(t.contains("\r\n"));
                out["text"] = json!(t.replace("\r\n", "\n"));
            }
        }
    }
    Ok(out)
}

/// Keeps the content a file had before a change. Quick successive autosaves share one version.
fn keep_version(app: &App, p: &Path, source: &str, force: bool) -> Res<()> {
    let (on, max) = {
        let c = app.cfg.read();
        (
            c.s("/files/versions").as_bool().unwrap_or(true),
            c.s("/files/maxVersions").as_i64().unwrap_or(60),
        )
    };
    let Ok(b) = std::fs::read(p) else {
        return Ok(());
    };
    if !on && !force || b.len() > 20 << 20 {
        return Ok(());
    }
    let (path, h) = (path_str(p), hash_bytes(&b));
    let last: Option<(String, i64, String)> = app
        .db
        .r()
        .query_row(
            "SELECT hash,ts,source FROM versions WHERE path=?1 ORDER BY ts DESC,id DESC LIMIT 1",
            [&path],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .ctx("db")?;
    if last.is_some_and(|l| l.0 == h || !force && l.2 == source && now() - l.1 < 120_000) {
        return Ok(());
    }
    app.db.tx(|t| {
        t.execute("INSERT INTO versions(path,ts,hash,source,content) VALUES(?1,?2,?3,?4,?5)", params![path, now(), h, source, b]).ctx("Could not keep the previous version")?;
        t.execute("DELETE FROM versions WHERE path=?1 AND id NOT IN (SELECT id FROM versions WHERE path=?1 ORDER BY ts DESC,id DESC LIMIT ?2)", params![path, max]).ctx("db")?;
        Ok(())
    })
}

/// Saves text. `base` is the hash the editor loaded: when the file changed since, nothing is written.
pub fn write(app: &Arc<App>, id: i64, text: &str, base: Option<&str>, source: &str) -> Res<Value> {
    let p = path_of(app, id)?;
    let cur = std::fs::read(&p).ok();
    if let (Some(c), Some(b)) = (&cur, base) {
        if hash_bytes(c) != b {
            return Err(
                "CONFLICT: this file was changed by another program since you opened it".into(),
            );
        }
    }
    let old = cur.as_ref().and_then(|b| extract::decode(b));
    if old.as_ref().is_some_and(|o| !o.1.starts_with("utf-8")) {
        return Err(
            "This file uses an older text encoding. Save a copy as UTF-8 to edit it.".into(),
        );
    }
    let crlf = old.as_ref().is_some_and(|o| o.0.contains("\r\n"));
    let bom = old.as_ref().is_some_and(|o| o.1 == "utf-8-bom");
    let mut t = if crlf {
        text.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        text.to_string()
    };
    if bom {
        t.insert(0, '\u{feff}');
    }
    if cur.as_deref() == Some(t.as_bytes()) {
        return Ok(json!({ "hash": hash_bytes(t.as_bytes()), "same": true }));
    }
    keep_version(app, &p, source, source != "user")?;
    atomic_write(&p, t.as_bytes())?;
    index::paths(app, &[p], source)?;
    Ok(json!({ "hash": hash_bytes(t.as_bytes()), "modified": now() }))
}

pub fn create(app: &Arc<App>, a: &Value, source: &str) -> Res<Value> {
    let title = a["title"]
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or("Untitled");
    let dir = folder(app, a["dir"].as_str())?;
    let name = safe_name(title);
    let name = if a["ext"].is_string() || !extract::starts_as_text(&extract::ext_of(&name)) {
        format!(
            "{name}.{}",
            a["ext"].as_str().unwrap_or("md").trim_start_matches('.')
        )
    } else {
        name
    };
    let p = unique_path(&dir.join(&name));
    if !index::roots(app)?.iter().any(|r| inside(&p, &r.1)) {
        return Err("That name would put the note outside the vault".into());
    }
    let mut body = a["content"].as_str().map(String::from).unwrap_or_else(|| {
        if p.extension().is_some_and(|e| e == "md") {
            format!("# {title}\n\n")
        } else {
            String::new()
        }
    });
    let tags: Vec<String> = a["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| extract::clean_tag(t.as_str()?))
        .collect();
    if !tags.is_empty() && !body.starts_with("---\n") {
        body = format!("---\ntags: [{}]\n---\n{body}", tags.join(", "));
    }
    if let Some(l) = a["link"].as_i64() {
        let n = path_of(app, l)?;
        body += &format!(
            "\nRelated: [[{}]]\n",
            n.file_stem().unwrap_or_default().to_string_lossy()
        );
    }
    atomic_write(&p, body.as_bytes())?;
    index::paths(app, std::slice::from_ref(&p), source)?;
    let id = find(app, &json!(path_str(&p)))?;
    Ok(
        json!({ "id": id, "path": path_str(&p), "name": p.file_name().unwrap_or_default().to_string_lossy() }),
    )
}

/// Renames or moves a document or folder, and updates the `[[links]]` that point to it.
pub fn relocate(
    app: &Arc<App>,
    id: i64,
    dir: Option<&str>,
    name: Option<&str>,
    source: &str,
) -> Res<Value> {
    let old = path_of(app, id)?;
    if index::roots(app)?.iter().any(|r| r.1 == old) {
        return Err(
            "This is a connected folder itself. Change its location in Settings, under Storage."
                .into(),
        );
    }
    let to = match dir {
        Some(d) => folder(app, Some(d))?,
        None => old.parent().unwrap().to_path_buf(),
    };
    let new_name = match name {
        Some(n) => {
            let n = safe_name(n);
            match old.extension().filter(|_| id > 0) {
                Some(e)
                    if extract::ext_of(&n).is_empty()
                        || extract::kind_of(&extract::ext_of(&n)) == "other"
                            && !n
                                .to_lowercase()
                                .ends_with(&format!(".{}", e.to_string_lossy().to_lowercase())) =>
                {
                    format!("{n}.{}", e.to_string_lossy())
                }
                _ => n,
            }
        }
        None => old.file_name().unwrap().to_string_lossy().into_owned(),
    };
    let new = to.join(&new_name);
    if new == old {
        return Ok(json!({ "id": id, "path": path_str(&new), "updated": 0 }));
    }
    if id < 0 && new.starts_with(&old) {
        return Err("A folder cannot be moved into itself".into());
    }
    let case_only = path_str(&new).to_lowercase() == path_str(&old).to_lowercase();
    if new.exists() && !case_only {
        return Err(format!("{} already exists there", new_name));
    }
    let (os, ns) = (
        old.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        new.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
    );
    let backlinks: Vec<(i64, String)> = if id > 0
        && app
            .cfg
            .read()
            .s("/general/updateLinksOnRename")
            .as_bool()
            .unwrap_or(true)
    {
        let g = app.graph.read();
        g.edges
            .iter()
            .filter(|e| e.kind == 1 && (e.a == id || e.b == id))
            .map(|e| if e.a == id { e.b } else { e.a })
            .filter_map(|i| g.node(i))
            .filter(|n| n.name.to_lowercase().ends_with(".md"))
            .map(|n| (n.id, n.path.clone()))
            .collect()
    } else {
        vec![]
    };
    std::fs::create_dir_all(&to).ctx("Could not create the folder")?;
    // A rename works on one drive; across drives the file is copied, verified, then the original goes to the recycle bin.
    if std::fs::rename(&old, &new).is_err() {
        if id < 0 {
            return Err("Folders can only be moved within the same drive".into());
        }
        copy_verified(&old, &new)?;
        to_trash(app, &old)?;
    }
    let mut changed = vec![old.clone(), new.clone()];
    app.db.tx(|t| {
        if id > 0 {
            index::repath(t, &path_str(&old), &path_str(&new))?;
        } else {
            let pre = format!("{}{}", path_str(&old), std::path::MAIN_SEPARATOR);
            let mut st = t
                .prepare("SELECT path FROM files WHERE substr(path,1,?2)=?1")
                .ctx("db")?;
            let list: Vec<String> = st
                .query_map(params![pre, pre.chars().count() as i64], |r| r.get(0))
                .ctx("db")?
                .flatten()
                .collect();
            drop(st);
            for p in list {
                index::repath(t, &p, &path_str(&new.join(&p[pre.len()..])))?;
            }
            t.execute(
                "UPDATE OR IGNORE folders SET path=?2 WHERE path=?1",
                [path_str(&old), path_str(&new)],
            )
            .ctx("db")?;
            t.execute(
                "UPDATE OR IGNORE group_rules SET value=?2 WHERE type='folder' AND value=?1",
                [path_str(&old), path_str(&new)],
            )
            .ctx("db")?;
        }
        Ok(())
    })?;
    let mut updated = 0;
    if os != ns || dir.is_some() {
        let wiki = Regex::new(&format!(
            r"(?i)(\[\[)([^\]|#\n]*/)?{}(\.md)?([\]|#])",
            regex::escape(&os)
        ))
        .ctx("link")?;
        for (_, p) in backlinks.iter().filter(|b| b.1 != path_str(&old)) {
            let Some((t, "utf-8")) = std::fs::read(p).ok().and_then(|b| extract::decode(&b)) else {
                continue;
            };
            let n = wiki.replace_all(&t, |c: &regex::Captures| {
                format!(
                    "[[{ns}{}{}",
                    c.get(3).map(|x| x.as_str()).unwrap_or(""),
                    &c[4]
                )
            });
            if n != t {
                keep_version(app, Path::new(p), source, true)?;
                atomic_write(Path::new(p), n.as_bytes())?;
                changed.push(p.into());
                updated += 1;
            }
        }
    }
    // Force a fresh read: only the path changed, so size and time alone would look unchanged.
    app.db
        .w()
        .execute(
            "UPDATE files SET modified=0,hash='' WHERE path=?1",
            [path_str(&new)],
        )
        .ctx("db")?;
    if id < 0 {
        let pre = format!("{}{}", path_str(&new), std::path::MAIN_SEPARATOR);
        app.db
            .w()
            .execute(
                "UPDATE files SET modified=0,hash='' WHERE substr(path,1,?2)=?1",
                params![pre, pre.chars().count() as i64],
            )
            .ctx("db")?;
    }
    index::paths(app, &changed, source)?;
    Ok(json!({ "id": id, "path": path_str(&new), "updated": updated }))
}

fn to_trash(app: &App, p: &Path) -> Res<()> {
    if app
        .cfg
        .read()
        .s("/files/deleteToTrash")
        .as_bool()
        .unwrap_or(true)
        && std::env::var_os("NEURALIS_NO_TRASH").is_none()
        && trash::delete(p).is_ok()
    {
        return Ok(());
    }
    // No recycle bin here: keep the file in the vault's own trash instead of destroying it.
    let bin = app.cfg.read().paths.vault.join(".trash");
    std::fs::create_dir_all(&bin).ctx("Could not create the trash folder")?;
    let dest = unique_path(&bin.join(p.file_name().ok_or("bad path")?));
    if std::fs::rename(p, &dest).is_err() {
        copy_verified(p, &dest)?;
        std::fs::remove_file(p).ctx("Could not remove the original")?;
    }
    Ok(())
}

pub fn delete(app: &Arc<App>, id: i64, source: &str) -> Res<Value> {
    let p = path_of(app, id)?;
    if index::roots(app)?.iter().any(|r| r.1 == p) {
        return Err("Disconnect this folder instead of deleting it".into());
    }
    if p.is_file() {
        keep_version(app, &p, source, true)?;
    }
    if p.exists() {
        to_trash(app, &p)?;
    }
    index::paths(app, &[p], source)?;
    Ok(json!({}))
}

pub fn versions(app: &App, id: i64) -> Res<Vec<Value>> {
    rows(&app.db.r(), "SELECT id,ts,source,length(content) AS size FROM versions WHERE path=?1 ORDER BY ts DESC,id DESC", [path_str(&path_of(app, id)?)])
}
pub fn version_text(app: &App, v: i64) -> Res<Value> {
    let b: Vec<u8> = app
        .db
        .r()
        .query_row("SELECT content FROM versions WHERE id=?1", [v], |r| {
            r.get(0)
        })
        .ctx("This version is gone")?;
    Ok(json!({ "text": extract::decode(&b).map(|x| x.0) }))
}
pub fn restore(app: &Arc<App>, v: i64) -> Res<Value> {
    let (path, b): (String, Vec<u8>) = app
        .db
        .r()
        .query_row("SELECT path,content FROM versions WHERE id=?1", [v], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .ctx("This version is gone")?;
    let p = PathBuf::from(&path);
    if !index::roots(app)?.iter().any(|r| inside(&p, &r.1)) {
        return Err("The folder this version belongs to is no longer connected".into());
    }
    keep_version(app, &p, "user", true)?;
    atomic_write(&p, &b)?;
    index::paths(app, &[p], "user")?;
    Ok(json!({ "id": find(app, &json!(path))? }))
}
/// Notes that were deleted but still have a stored version.
pub fn deleted(app: &App) -> Res<Vec<Value>> {
    rows(&app.db.r(), "SELECT max(v.id) AS id,v.path,max(v.ts) AS ts,length(v.content) AS size FROM versions v WHERE NOT EXISTS(SELECT 1 FROM files f WHERE f.path=v.path) GROUP BY v.path ORDER BY ts DESC LIMIT 300", [])
}

// ---- import ------------------------------------------------------------------------------------------------

pub fn add_root(app: &App, p: &Path, kind: &str, watch: bool) -> Res<i64> {
    let p = p
        .canonicalize()
        .map(strip_unc)
        .ctx("Could not open that folder")?;
    if index::roots(app)?.iter().any(|r| r.1 == p) {
        return app
            .db
            .r()
            .query_row("SELECT id FROM roots WHERE path=?1", [path_str(&p)], |r| {
                r.get(0)
            })
            .ctx("db");
    }
    let home = app.cfg.read().home.clone();
    if inside(&home, &p) || p.parent().is_none() {
        return Err("Choose a more specific folder: this one contains the whole drive or Neuralis's own data".into());
    }
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path_str(&p));
    let c = app.db.w();
    c.execute(
        "INSERT INTO roots(path,name,kind,watch) VALUES(?1,?2,?3,?4)",
        params![path_str(&p), name, kind, watch],
    )
    .ctx("Could not connect that folder")?;
    Ok(c.last_insert_rowid())
}
/// `canonicalize` on Windows returns `\\?\C:\...`, which other programs and the user do not expect.
pub fn strip_unc(p: PathBuf) -> PathBuf {
    match p
        .to_str()
        .and_then(|s| s.strip_prefix(r"\\?\"))
        .filter(|s| !s.starts_with("UNC"))
    {
        Some(s) => s.into(),
        None => p,
    }
}

struct Item {
    path: PathBuf,
    /// Where it goes, below the folder that was chosen.
    rel: PathBuf,
    size: i64,
    time: i64,
    when: Option<std::time::SystemTime>,
}
impl Item {
    fn new(path: &Path, rel: PathBuf, m: &std::fs::Metadata) -> Item {
        Item {
            path: path.into(),
            rel,
            size: m.len() as i64,
            time: index::ms(m.modified()).unwrap_or(0),
            when: m.modified().ok(),
        }
    }
}
/// Lists files with their size and date. On Windows a folder already tells both, so no file is opened: with 200,000 files that takes seconds instead of minutes.
fn gather(paths: &[PathBuf], ignore: &HashSet<String>) -> (Vec<Item>, Vec<String>) {
    let (mut out, mut skipped) = (vec![], vec![]);
    for p in paths {
        if let Some(m) = p.metadata().ok().filter(|m| m.is_file()) {
            out.push(Item::new(p, p.file_name().unwrap().into(), &m));
            continue;
        }
        let top = PathBuf::from(p.file_name().unwrap_or_default());
        for e in walkdir::WalkDir::new(p)
            .into_iter()
            .filter_entry(|e| {
                let hit = e.depth() > 0
                    && ignore.contains(&e.file_name().to_string_lossy().to_lowercase());
                if hit {
                    skipped.push(path_str(e.path()));
                }
                !hit
            })
            .flatten()
        {
            if let Some(m) = e.metadata().ok().filter(|m| m.is_file()) {
                let rel = top.join(e.path().strip_prefix(p).unwrap_or(e.path()));
                out.push(Item::new(e.path(), rel, &m));
            }
        }
    }
    (out, skipped)
}

/// What an import would do, before anything happens. It opens no file, so it is quick in large folders as well.
pub fn preview(app: &App, paths: &[PathBuf]) -> Res<Value> {
    let (files, skipped) = gather(paths, &index::ignore_list(app));
    let mut kinds = std::collections::BTreeMap::<&str, usize>::new();
    let size: i64 = files.iter().map(|f| f.size).sum();
    for f in &files {
        *kinds
            .entry(extract::kind_of(&extract::ext_of(
                &f.path.file_name().unwrap_or_default().to_string_lossy(),
            )))
            .or_default() += 1;
    }
    let linked = paths
        .iter()
        .filter(|p| index::root_of(app, p).is_some())
        .count();
    Ok(
        json!({ "files": files.len(), "size": size, "kinds": kinds, "ignored": skipped.iter().take(100).collect::<Vec<_>>(), "ignoredCount": skipped.len(),
        "obsidian": paths.iter().any(|p| p.join(".obsidian").is_dir()), "folders": paths.iter().filter(|p| p.is_dir()).count(), "already": linked, "sample": files.iter().take(400).map(|f| path_str(&f.path)).collect::<Vec<_>>() }),
    )
}

pub fn copy_verified(from: &Path, to: &Path) -> Res<()> {
    let when = from.metadata().and_then(|m| m.modified()).ok();
    copy_checked(from, to, None, when, |_| {}).map(drop)
}
fn copy_checked(
    from: &Path,
    to: &Path,
    body: Option<&[u8]>,
    when: Option<std::time::SystemTime>,
    step: impl Fn(u64),
) -> Res<String> {
    copy_hashed(from, to, body, when, step).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!("{} already exists", to.display())
        } else {
            format!("Could not copy {}: {e}", from.display())
        }
    })
}

/// modes: `index` links folders where they are, `copy` duplicates into the vault, `move` relocates into the vault.
pub fn import(app: &Arc<App>, a: &Value) -> Res<Value> {
    let paths: Vec<PathBuf> = a["paths"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .map(PathBuf::from)
        .collect();
    if let Some(m) = paths.iter().find(|p| !p.exists()) {
        return Err(format!("{} does not exist", m.display()));
    }
    let mode = a["mode"].as_str().unwrap_or("index");
    let job = app.job(if mode == "index" { "import" } else { mode }, "Importing");
    let _quiet = Quiet::new(app);
    let mut notes: Vec<String> = vec![];
    let mut rep = json!({ "added": 0, "changed": 0, "unchanged": 0, "failed": 0 });
    let add = |rep: &mut Value, r: index::Report| {
        for (k, n) in [
            ("added", r.added.len()),
            ("changed", r.changed.len()),
            ("unchanged", r.unchanged),
            ("failed", r.failed),
        ] {
            rep[k] = json!(rep[k].as_u64().unwrap_or(0) + n as u64);
        }
        if rep["first"].is_null() {
            rep["first"] = json!(r.added.first());
        }
    };
    if mode == "index" {
        let watch = a["watch"].as_bool().unwrap_or(true);
        for p in &paths {
            // A single file is indexed in place by linking the folder it is in, which would bring in its neighbours: say so instead.
            if p.is_file() && index::root_of(app, p).is_none() {
                return Err(format!("{} is a single file outside your folders. Copy or move it into the vault, or connect its folder.", p.display()));
            }
            if let Some((_, r)) = index::root_of(app, p) {
                if !p.is_file() {
                    notes.push(format!(
                        "{} is already part of {}",
                        p.display(),
                        r.display()
                    ));
                }
                let one = std::slice::from_ref(p);
                add(&mut rep, index::paths_in(app, one, "import", Some(&job))?);
                continue;
            }
            let id = add_root(app, p, "linked", watch)?;
            app.rewatch();
            add(
                &mut rep,
                index::scan_in(app, id, "import", false, Some(&job))?,
            );
        }
    } else {
        let only: Option<HashSet<String>> = a["only"].as_array().map(|v| {
            v.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        });
        let dest = match a["dest"].as_str().filter(|d| !d.is_empty()) {
            Some(d) => folder(app, Some(d))?,
            None => app.cfg.read().paths.imports.clone(),
        };
        let skip = a["skipDuplicates"].as_bool().unwrap_or(true);
        // Whole folders are remembered, so that "Scan all" finds what is added to them later.
        if mode == "copy" && only.is_none() {
            for p in paths.iter().filter(|p| p.is_dir()) {
                let p = p.canonicalize().map(strip_unc).unwrap_or(p.clone());
                if index::root_of(app, &p).is_none_or(|r| !inside(&dest, &r.1)) {
                    app.db.w().execute("INSERT OR REPLACE INTO sources(path,dest,skip,last_scan) VALUES(?1,?2,?3,?4)", params![path_str(&p), path_str(&dest), skip, now()]).ctx("db")?;
                }
            }
        }
        let (files, _) = gather(&paths, &index::ignore_list(app));
        let files: Vec<_> = files
            .into_iter()
            .filter(|f| only.as_ref().is_none_or(|o| o.contains(&path_str(&f.path))))
            .collect();
        let how = if mode == "move" { How::Move } else { How::Copy };
        let b = bring(app, &files, &dest, skip, how, &job)?;
        add(&mut rep, index::paths_in(app, &b.made, "import", Some(&job))?);
        rep["duplicates"] = json!(b.same);
        rep["copyFailed"] = json!(b.failed.len());
        notes.extend(b.failed.into_iter().take(40));
    }
    let failed = rep["copyFailed"].as_u64().unwrap_or(0);
    job.done(
        if failed > 0 { "error" } else { "ok" },
        &if failed > 0 {
            format!("{} added, {failed} could not be copied", rep["added"])
        } else {
            format!("{} added", rep["added"])
        },
    );
    rep["notes"] = json!(notes);
    Ok(rep)
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    Copy,
    Move,
    /// Copy again what is new or changed in a folder that was copied before.
    Again,
}
#[derive(Default)]
struct Brought {
    made: Vec<PathBuf>,
    same: usize,
    failed: Vec<String>,
}

type Copy = (String, i64, i64, String);
enum Fate {
    /// Not ours to copy.
    Out,
    Same(Option<Copy>),
    Made(PathBuf, Copy),
}

/// Copies or moves files into the vault, several at a time, and remembers where each copy came from.
fn bring(
    app: &Arc<App>,
    files: &[Item],
    dest: &Path,
    skip: bool,
    how: How,
    job: &Task,
) -> Res<Brought> {
    use rayon::prelude::*;
    let known: HashMap<String, Copy> = app
        .db
        .r()
        .prepare("SELECT src,dest,size,modified,hash FROM copies")
        .ctx("db")?
        .query_map([], |r| {
            Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        })
        .ctx("db")?
        .flatten()
        .collect();
    // Only files of the same size can be the same, so only those are read before they are copied.
    let mut twins: HashMap<i64, u32> = HashMap::new();
    let mut have: HashSet<String> = HashSet::new();
    // What the vault holds at the places these files go to: size, date and content.
    let mut ours: HashMap<String, (i64, i64, String)> = HashMap::new();
    if skip {
        let db = app.db.r();
        let mut st = db
            .prepare("SELECT hash,size,modified,path FROM files")
            .ctx("db")?;
        let mut q = st.query([]).ctx("db")?;
        while let Some(r) = q.next().ctx("db")? {
            let (hash, size): (String, i64) = (r.get(0).ctx("db")?, r.get(1).ctx("db")?);
            if size > 0 {
                have.insert(hash.clone());
                twins.insert(size, 1);
            }
            if !hash.is_empty() {
                let time = r.get(2).ctx("db")?;
                ours.insert(r.get(3).ctx("db")?, (size, time, hash));
            }
        }
        files
            .iter()
            .for_each(|f| *twins.entry(f.size).or_default() += 1);
        let tops: HashSet<PathBuf> = files
            .iter()
            .filter_map(|f| Some(dest.join(f.rel.components().next()?)))
            .collect();
        let tops: Vec<PathBuf> = tops.into_iter().filter(|t| t.exists()).collect();
        let there: HashMap<String, (i64, i64)> = gather(&tops, &HashSet::new())
            .0
            .iter()
            .map(|f| (path_str(&f.path), (f.size, f.time)))
            .collect();
        ours.retain(|p, o| there.get(p) == Some(&(o.0, o.1)));
    }
    let have = Mutex::new(have);
    // Opening and checking a file takes about as long as copying one more megabyte.
    const EACH: u64 = 1 << 20;
    // The same place in the vault with the same size and date: a copy keeps the date of its original, so nothing has to be read.
    let there = |f: &Item| -> Option<Copy> {
        let at = path_str(&dest.join(&f.rel));
        let o = ours
            .get(&at)
            .filter(|o| how != How::Move && (o.0, o.1) == (f.size, f.time))?;
        Some((at, f.size, f.time, o.2.clone()))
    };
    let weight = |f: &Item| f.size as u64 + EACH;
    let total: u64 = files
        .iter()
        .filter(|f| there(f).is_none())
        .map(weight)
        .sum();
    let (count, work) = (AtomicUsize::new(0), AtomicU64::new(0));
    // Looking again usually finds little. With a lot to bring, as after an import that was stopped, it shows how far it is.
    let show = how != How::Again
        || files
            .iter()
            .filter(|f| !known.contains_key(&path_str(&f.path)) && there(f).is_none())
            .nth(40)
            .is_some();
    if show {
        job.step("copy", files.len(), "");
    }
    let tell = |name: &str| {
        let part = work.load(Ordering::Relaxed) as f64 / total.max(1) as f64;
        job.at(count.load(Ordering::Relaxed), name, Some(part.min(1.0)));
    };
    let one = |f: &Item| -> Res<Fate> {
        let (from, rel, size, time) = (&f.path, &f.rel, f.size, f.time);
        if inside(from, dest) {
            return Ok(Fate::Out);
        }
        let name = rel.file_name().unwrap_or_default().to_string_lossy();
        let src = path_str(from);
        let old = known
            .get(&src)
            .filter(|_| how != How::Move && (skip || how == How::Again));
        // A copy that was deleted from the vault comes back only when someone imports the folder again.
        if old.is_some_and(|k| {
            k.1 == size
                && k.2 == time
                && (how == How::Again || ours.contains_key(&k.0) || Path::new(&k.0).exists())
        }) {
            return Ok(Fate::Same(None));
        }
        if let Some(k) = old {
            let hash = hash_file(from)?;
            let copy = PathBuf::from(&k.0);
            let now = hash_file(&copy).unwrap_or_default();
            let note = (k.0.clone(), size, time, hash.clone());
            // The copy already says the same, or only the date of the original changed.
            if now == hash || how == How::Again && k.3 == hash {
                return Ok(Fate::Same(Some(note)));
            }
            // An untouched copy follows its original and its earlier text is kept. One that was edited here stays as it is.
            if now == k.3 && size < 20 << 20 && copy.metadata().is_ok_and(|m| m.len() < 20 << 20) {
                keep_version(app, &copy, "import", true)?;
                let b = std::fs::read(from).ctx("Could not read the file")?;
                atomic_write(&copy, &b)?;
                have.lock().insert(hash);
                return Ok(Fate::Made(copy, note));
            }
        }
        let place = dest.join(rel);
        if let Some(c) = there(f) {
            return Ok(Fate::Same(Some(c)));
        }
        let mut body = None;
        if skip && size > 0 && twins.get(&size).is_some_and(|n| *n > 1) {
            // Most files are small. Read once, they are compared and then written from memory.
            let hash = if size <= 1 << 20 {
                let b = std::fs::read(from)
                    .map_err(|e| format!("Could not copy {}: {e}", from.display()))?;
                hash_bytes(body.insert(b))
            } else {
                hash_file(from)?
            };
            if !have.lock().insert(hash.clone()) {
                let there = hash_file(&place).is_ok_and(|h| h == hash);
                let at = if there { path_str(&place) } else { String::new() };
                return Ok(Fate::Same(Some((at, size, time, hash))));
            }
        }
        let to = unique_path(&place);
        let hash = copy_checked(from, &to, body.as_deref(), f.when, |n| {
            work.fetch_add(n, Ordering::Relaxed);
            tell(&name);
        })?;
        if how == How::Move {
            std::fs::remove_file(from).ctx("Copied, but the original could not be removed")?;
        }
        let note = (path_str(&to), size, time, hash);
        Ok(Fate::Made(to, note))
    };
    let each = |f| {
        let r = one(f);
        if matches!(r, Ok(Fate::Made(..))) {
            work.fetch_add(EACH, Ordering::Relaxed);
        } else if there(f).is_none() {
            work.fetch_add(weight(f), Ordering::Relaxed);
        }
        count.fetch_add(1, Ordering::Relaxed);
        if show {
            tell(&f.rel.file_name().unwrap_or_default().to_string_lossy());
        }
        (f, r)
    };
    // Small files mostly wait for the virus scanner, so many go at once. Large ones keep the disk busy, and more would only slow each other down.
    let (large, small): (Vec<&Item>, Vec<&Item>) = files.iter().partition(|f| f.size > 8 << 20);
    let mut done: Vec<(&Item, Res<Fate>)> = vec![];
    for (group, threads) in [(small, 32), (large, 4)] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ctx("Could not start copying")?;
        done.extend(pool.install(|| {
            let all = group.into_par_iter().with_max_len(1).map(each);
            all.collect::<Vec<_>>()
        }));
    }
    let mut out = Brought::default();
    let mut notes: Vec<(String, Copy)> = vec![];
    for (f, r) in done {
        match r {
            Ok(Fate::Out) => {}
            Ok(Fate::Same(n)) => {
                out.same += 1;
                notes.extend(n.map(|n| (path_str(&f.path), n)));
            }
            Ok(Fate::Made(p, n)) => {
                out.made.push(p);
                notes.push((path_str(&f.path), n));
            }
            Err(e) => out.failed.push(e),
        }
    }
    if how != How::Move {
        app.db.tx(|t| {
            let mut st = t
                .prepare("INSERT OR REPLACE INTO copies(src,dest,size,modified,hash) VALUES(?1,?2,?3,?4,?5)")
                .ctx("db")?;
            notes.iter().try_for_each(|(s, c)| st.execute(params![s, c.0, c.1, c.2, c.3]).ctx("db").map(drop))
        })?;
    }
    Ok(out)
}

/// Looks through every connected folder, and every folder that was copied into the vault, for what is new.
pub fn scan_all(app: &Arc<App>) -> Res<Value> {
    let job = app.job("scan", "Scanning your folders");
    let _quiet = Quiet::new(app);
    let mut out = vec![];
    for (id, path, _) in index::roots(app)? {
        job.step("look", 0, &path.file_name().unwrap_or_default().to_string_lossy());
        let mut r = index::scan_in(app, id, "user", false, Some(&job))
            .map(|r| r.json())
            .unwrap_or_else(|e| json!({ "error": e }));
        r["path"] = json!(path);
        out.push(r);
    }
    let sources: Vec<(String, String, bool)> = app
        .db
        .r()
        .prepare("SELECT path,dest,skip FROM sources ORDER BY path")
        .ctx("db")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .ctx("db")?
        .flatten()
        .collect();
    for (path, dest, skip) in sources {
        let p = Path::new(&path);
        job.step("look", 0, &p.file_name().unwrap_or_default().to_string_lossy());
        let mut r = again(app, p, &dest, skip, &job)
            .unwrap_or_else(|e| json!({ "error": e }));
        r["path"] = json!(path);
        out.push(r);
    }
    let sum = |k: &str| out.iter().filter_map(|r| r[k].as_u64()).sum::<u64>();
    match out.iter().find_map(|r| r["error"].as_str()) {
        Some(e) => job.done("error", e),
        None => job.done(
            "ok",
            &format!(
                "{} added, {} updated, {} removed",
                sum("added"),
                sum("changed"),
                sum("removed")
            ),
        ),
    }
    Ok(json!(out))
}
fn again(app: &Arc<App>, src: &Path, dest: &str, skip: bool, job: &Task) -> Res<Value> {
    if !src.is_dir() {
        return Err(format!(
            "{} is not reachable, so its documents were kept as they were",
            src.display()
        ));
    }
    let (files, _) = gather(&[src.to_path_buf()], &index::ignore_list(app));
    let b = bring(app, &files, &folder(app, Some(dest))?, skip, How::Again, job)?;
    let mut r = index::paths_in(app, &b.made, "import", Some(job))?.json();
    app.db
        .w()
        .execute(
            "UPDATE sources SET last_scan=?2 WHERE path=?1",
            params![path_str(src), now()],
        )
        .ctx("db")?;
    if let Some(e) = b.failed.first() {
        r["error"] = json!(e);
    }
    Ok(r)
}

/// Stops bringing in what is new in a copied folder. The copies stay.
pub fn forget_source(app: &App, path: &str) -> Res<Value> {
    let pre = format!("{path}{}", std::path::MAIN_SEPARATOR);
    app.db.tx(|t| {
        t.execute("DELETE FROM sources WHERE path=?1", [path])
            .ctx("db")?;
        t.execute(
            "DELETE FROM copies WHERE substr(src,1,?2)=?1",
            params![pre, pre.chars().count() as i64],
        )
        .ctx("db")
        .map(drop)
    })?;
    Ok(json!({}))
}

/// Saves a web page as a Markdown note that remembers where it came from. Runs only when the user asks.
pub fn save_web(app: &Arc<App>, url: &str) -> Res<Value> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("Enter a full address that starts with https://".into());
    }
    let mut r = ureq::get(url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .header("User-Agent", "Mozilla/5.0 (Neuralis)")
        .call()
        .ctx("Could not load that page")?;
    let html = r
        .body_mut()
        .with_config()
        .limit(12 << 20)
        .read_to_string()
        .ctx("Could not read that page")?;
    let title = Regex::new(r"(?is)<title[^>]*>(.*?)</title>")
        .unwrap()
        .captures(&html)
        .map(|c| extract::html_text(&c[1]))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| url.to_string());
    let host = url.split('/').nth(2).unwrap_or("");
    let main = ["article", "main", "body"]
        .iter()
        .find_map(|t| {
            Regex::new(&format!(r"(?is)<{t}\b[^>]*>(.*)</{t}>"))
                .unwrap()
                .captures(&html)
                .map(|c| c[1].to_string())
        })
        .unwrap_or(html.clone());
    let main = Regex::new(r"(?is)<(nav|footer|aside|form)\b.*?</(nav|footer|aside|form)>")
        .unwrap()
        .replace_all(&main, "")
        .into_owned();
    let mut md = main;
    for (h, m) in [
        (r"(?is)<h1[^>]*>(.*?)</h1>", "\n\n# $1\n\n"),
        (r"(?is)<h2[^>]*>(.*?)</h2>", "\n\n## $1\n\n"),
        (r"(?is)<h[3-6][^>]*>(.*?)</h[3-6]>", "\n\n### $1\n\n"),
        (r"(?is)<li[^>]*>", "\n- "),
        (r"(?is)</p>", "\n\n"),
    ] {
        md = Regex::new(h).unwrap().replace_all(&md, m).into_owned();
    }
    let text = extract::html_text(&md)
        .lines()
        .collect::<Vec<_>>()
        .join("\n\n");
    let body = format!("---\ntitle: \"{}\"\nsource: {url}\nsite: {host}\nsaved: {}\ntags: [web]\n---\n# {title}\n\n<{url}>\n\n{text}\n", title.replace('"', "'"), chrono::Local::now().format("%Y-%m-%d"));
    let dir = path_str(&app.cfg.read().paths.vault.join("Web"));
    create(
        app,
        &json!({ "title": clip(&title, 90), "dir": dir, "content": body, "ext": "md" }),
        "import",
    )
}

/// Stores a pasted or dropped image next to the notes and returns the link to insert.
pub fn attach(app: &Arc<App>, name: &str, data: &str) -> Res<Value> {
    use base64::Engine;
    let b = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ctx("That image could not be read")?;
    let dir = app.cfg.read().paths.attachments.clone();
    let p = unique_path(&dir.join(safe_name(name)));
    atomic_write(&p, &b)?;
    index::paths(app, std::slice::from_ref(&p), "user")?;
    Ok(json!({ "name": p.file_name().unwrap().to_string_lossy(), "path": path_str(&p) }))
}

pub fn set_tags(app: &Arc<App>, id: i64, tags: &[String]) -> Res<Value> {
    app.db.tx(|t| {
        t.execute("DELETE FROM tags WHERE file=?1 AND manual=1", [id])
            .ctx("db")?;
        for g in tags.iter().filter_map(|g| extract::clean_tag(g)) {
            t.execute(
                "INSERT OR IGNORE INTO tags(file,tag,manual) VALUES(?1,?2,1)",
                params![id, g],
            )
            .ctx("db")?;
        }
        Ok(())
    })?;
    crate::graph::refresh(app, None, "user")?;
    Ok(json!({}))
}
