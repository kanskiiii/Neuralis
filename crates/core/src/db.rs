//! SQLite storage. `neuralis.db` holds what only the user can recreate; `index.db` can be rebuilt from the files.
use crate::util::*;
use parking_lot::{Mutex, MutexGuard};
use rusqlite::Connection;
use std::path::Path;

pub struct Db {
    writer: Mutex<Connection>,
    readers: Vec<Mutex<Connection>>,
}

/// One entry per schema version. Append only: released entries never change.
const MIGRATIONS: &[&str] = &["
CREATE TABLE roots(id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, name TEXT NOT NULL, kind TEXT NOT NULL, watch INTEGER NOT NULL DEFAULT 1, last_scan INTEGER);
CREATE TABLE files(id INTEGER PRIMARY KEY AUTOINCREMENT, root INTEGER NOT NULL REFERENCES roots(id) ON DELETE CASCADE, path TEXT NOT NULL UNIQUE, rel TEXT NOT NULL, name TEXT NOT NULL, ext TEXT NOT NULL,
  kind TEXT NOT NULL, mime TEXT NOT NULL, size INTEGER NOT NULL, hash TEXT NOT NULL, created INTEGER NOT NULL, modified INTEGER NOT NULL, added INTEGER NOT NULL, indexed INTEGER NOT NULL,
  status TEXT NOT NULL DEFAULT 'ok', error TEXT, title TEXT NOT NULL DEFAULT '', preview TEXT NOT NULL DEFAULT '', words INTEGER NOT NULL DEFAULT 0, meta TEXT NOT NULL DEFAULT '{}', summary TEXT, summary_by TEXT,
  favorite INTEGER NOT NULL DEFAULT 0, color TEXT, cluster INTEGER, slot INTEGER);
CREATE INDEX files_hash ON files(hash);
CREATE INDEX files_modified ON files(modified);
CREATE INDEX files_root ON files(root);
CREATE TABLE folders(id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE, cluster INTEGER, slot INTEGER, color TEXT);
CREATE TABLE tags(file INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE, tag TEXT NOT NULL, manual INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(file, tag)) WITHOUT ROWID;
CREATE INDEX tags_tag ON tags(tag);
CREATE TABLE links(file INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE, target TEXT NOT NULL, kind TEXT NOT NULL, PRIMARY KEY(file, target, kind)) WITHOUT ROWID;
CREATE TABLE edges(id INTEGER PRIMARY KEY AUTOINCREMENT, a TEXT NOT NULL, b TEXT NOT NULL, kind TEXT NOT NULL, rel TEXT NOT NULL DEFAULT 'related', note TEXT, confidence REAL, provider TEXT, status TEXT NOT NULL, created INTEGER NOT NULL, UNIQUE(a, b, kind));
CREATE TABLE edge_seen(k TEXT PRIMARY KEY, ts INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE clusters(id INTEGER PRIMARY KEY, label TEXT NOT NULL, custom INTEGER NOT NULL DEFAULT 0, created INTEGER NOT NULL);
CREATE TABLE groups(id INTEGER PRIMARY KEY AUTOINCREMENT, parent INTEGER REFERENCES groups(id) ON DELETE SET NULL, name TEXT NOT NULL, color TEXT NOT NULL, icon TEXT NOT NULL DEFAULT 'circle', note TEXT NOT NULL DEFAULT '', sort INTEGER NOT NULL DEFAULT 0, pinned INTEGER NOT NULL DEFAULT 0, hidden INTEGER NOT NULL DEFAULT 0, spine INTEGER NOT NULL DEFAULT 1, favorite INTEGER NOT NULL DEFAULT 0, visible INTEGER NOT NULL DEFAULT 1);
CREATE TABLE group_rules(grp INTEGER NOT NULL REFERENCES groups(id) ON DELETE CASCADE, type TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY(grp, type, value)) WITHOUT ROWID;
CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, type TEXT NOT NULL, cat TEXT NOT NULL, file INTEGER, name TEXT, related TEXT NOT NULL DEFAULT '[]', source TEXT NOT NULL, text TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'ok', n INTEGER NOT NULL DEFAULT 1, hidden INTEGER NOT NULL DEFAULT 0);
CREATE INDEX events_ts ON events(ts);
CREATE TABLE versions(id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL, ts INTEGER NOT NULL, hash TEXT NOT NULL, source TEXT NOT NULL, content BLOB NOT NULL);
CREATE INDEX versions_path ON versions(path, ts);
CREATE TABLE snapshots(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, kind TEXT NOT NULL, ts INTEGER NOT NULL, data TEXT NOT NULL);
CREATE TABLE searches(q TEXT PRIMARY KEY, ts INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE opened(file INTEGER PRIMARY KEY REFERENCES files(id) ON DELETE CASCADE, ts INTEGER NOT NULL);
CREATE TABLE projects(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, instructions TEXT NOT NULL DEFAULT '', dir TEXT, color TEXT NOT NULL DEFAULT '#7cc4ff', context TEXT NOT NULL DEFAULT '[]', created INTEGER NOT NULL);
CREATE TABLE conversations(id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, kind TEXT NOT NULL, project INTEGER REFERENCES projects(id) ON DELETE SET NULL, provider TEXT NOT NULL, model TEXT NOT NULL DEFAULT '', dir TEXT, session TEXT, mode TEXT NOT NULL DEFAULT 'manual', context TEXT NOT NULL DEFAULT '[]', pinned INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0, created INTEGER NOT NULL, updated INTEGER NOT NULL, tokens_in INTEGER NOT NULL DEFAULT 0, tokens_out INTEGER NOT NULL DEFAULT 0, cost REAL, ctx INTEGER, ctx_max INTEGER);
CREATE TABLE messages(id INTEGER PRIMARY KEY AUTOINCREMENT, conv INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE, role TEXT NOT NULL, blocks TEXT NOT NULL, meta TEXT NOT NULL DEFAULT '{}', created INTEGER NOT NULL, dropped INTEGER NOT NULL DEFAULT 0);
CREATE INDEX messages_conv ON messages(conv, id);
CREATE TABLE proposals(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, client TEXT NOT NULL, tool TEXT NOT NULL, args TEXT NOT NULL, reason TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'pending', result TEXT);
CREATE TABLE ai_log(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, client TEXT NOT NULL, tool TEXT NOT NULL, target TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL, ok INTEGER NOT NULL, detail TEXT NOT NULL DEFAULT '', ms INTEGER NOT NULL DEFAULT 0);
", "
ALTER TABLE conversations ADD COLUMN effort TEXT NOT NULL DEFAULT '';
ALTER TABLE conversations ADD COLUMN fast INTEGER NOT NULL DEFAULT 0;
", "
CREATE TABLE sources(path TEXT PRIMARY KEY, dest TEXT NOT NULL, skip INTEGER NOT NULL DEFAULT 1, last_scan INTEGER) WITHOUT ROWID;
CREATE TABLE copies(src TEXT PRIMARY KEY, dest TEXT NOT NULL, size INTEGER NOT NULL, modified INTEGER NOT NULL, hash TEXT NOT NULL) WITHOUT ROWID;
CREATE INDEX copies_dest ON copies(dest);
-- Notes with other names are read again, so that search finds those names: a size that is off by one does that and nobody notices.
UPDATE files SET size=size+1, hash='' WHERE meta LIKE '%\"alias%';
"];

const INDEX_SCHEMA: &str = "
CREATE VIRTUAL TABLE IF NOT EXISTS idx.fts USING fts5(name, path, tags, body, tokenize=\"unicode61 remove_diacritics 2\", prefix='2 3');
CREATE TABLE IF NOT EXISTS idx.terms(file INTEGER PRIMARY KEY, terms TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS idx.sim(a INTEGER NOT NULL, b INTEGER NOT NULL, w REAL NOT NULL, PRIMARY KEY(a, b)) WITHOUT ROWID;
";

fn open(db: &Path, index: &Path) -> Res<Connection> {
    let c = Connection::open(db).ctx("Could not open the database")?;
    c.execute("ATTACH DATABASE ?1 AS idx", [path_str(index)])
        .ctx("Could not open the search index")?;
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA idx.journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=15000; PRAGMA cache_size=-32000; PRAGMA idx.cache_size=-16000; PRAGMA temp_store=MEMORY;")
        .ctx("Could not configure the database")?;
    c.set_prepared_statement_cache_capacity(128);
    Ok(c)
}

impl Db {
    pub fn open(db: &Path, index: &Path) -> Res<Self> {
        for p in [db, index] {
            std::fs::create_dir_all(p.parent().unwrap())
                .ctx("Could not create the database folder")?;
        }
        let mut c = open(db, index)?;
        let v: usize = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .ctx("Could not read the database version")?;
        if v > MIGRATIONS.len() {
            return Err(format!("This database was made by a newer Neuralis (schema {v}). Update the app to open it."));
        }
        if v > 0 && v < MIGRATIONS.len() {
            c.execute(
                "VACUUM main INTO ?1",
                [path_str(&db.with_file_name(format!(
                    "before-upgrade-v{v}-{}.db",
                    stamp()
                )))],
            )
            .ctx("Could not back up before upgrading")?;
        }
        for (i, m) in MIGRATIONS.iter().enumerate().skip(v) {
            let t = c.transaction().ctx("db")?;
            t.execute_batch(m).ctx("Could not upgrade the database")?;
            t.pragma_update(None, "user_version", i + 1).ctx("db")?;
            t.commit().ctx("Could not upgrade the database")?;
        }
        c.execute_batch(INDEX_SCHEMA)
            .ctx("Could not prepare the search index")?;
        // A large import writes all over both files. With too little memory for them each document takes longer than the one before.
        c.execute_batch("PRAGMA cache_size=-131072; PRAGMA idx.cache_size=-131072; PRAGMA wal_autocheckpoint=8000;")
            .ctx("Could not configure the database")?;
        let readers = (0..3)
            .map(|_| open(db, index).map(Mutex::new))
            .collect::<Res<_>>()?;
        Ok(Db {
            writer: Mutex::new(c),
            readers,
        })
    }
    pub fn w(&self) -> MutexGuard<'_, Connection> {
        self.writer.lock()
    }
    pub fn r(&self) -> MutexGuard<'_, Connection> {
        self.readers
            .iter()
            .find_map(|r| r.try_lock())
            .unwrap_or_else(|| self.readers[0].lock())
    }
    /// Runs `f` in one transaction: everything it writes is kept, or nothing is.
    pub fn tx<T>(&self, f: impl FnOnce(&rusqlite::Transaction) -> Res<T>) -> Res<T> {
        let mut c = self.w();
        let t = c.transaction().ctx("Database")?;
        let out = f(&t)?;
        t.commit().ctx("Database")?;
        Ok(out)
    }
    pub fn check(&self) -> Res<String> {
        self.r()
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .ctx("Integrity check")
    }
}

/// Rows as JSON objects keyed by column name. Columns named `*_json` are parsed and lose the suffix.
pub fn rows(c: &Connection, sql: &str, p: impl rusqlite::Params) -> Res<Vec<serde_json::Value>> {
    use rusqlite::types::ValueRef as V;
    use serde_json::{json, Map, Value};
    let mut st = c.prepare_cached(sql).ctx("Query")?;
    let names: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let mut q = st.query(p).ctx("Query")?;
    let mut out = vec![];
    while let Some(r) = q.next().ctx("Query")? {
        let mut m = Map::with_capacity(names.len());
        for (i, n) in names.iter().enumerate() {
            let v = match r.get_ref(i).ctx("Query")? {
                V::Null => Value::Null,
                V::Integer(x) => json!(x),
                V::Real(x) => json!(x),
                V::Text(t) => {
                    let s = String::from_utf8_lossy(t);
                    if let Some(k) = n.strip_suffix("_json") {
                        m.insert(k.into(), serde_json::from_str(&s).unwrap_or(Value::Null));
                        continue;
                    }
                    json!(s)
                }
                V::Blob(b) => json!(String::from_utf8_lossy(b)),
            };
            m.insert(n.clone(), v);
        }
        out.push(Value::Object(m));
    }
    Ok(out)
}
