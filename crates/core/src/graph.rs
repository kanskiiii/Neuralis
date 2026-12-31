//! The knowledge graph. Everything here is derived from the database, so it can always be rebuilt.
//! `build` recomputes the whole graph from cheap in-memory passes; the expensive part (text similarity) is stored per file.
use crate::{layout, util::*, App};
use rayon::prelude::*;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const KINDS: [&str; 10] = [
    "note", "image", "project", "research", "code", "document", "data", "web", "folder", "other",
];
pub const EDGES: [&str; 11] = [
    "folder",
    "link",
    "reference",
    "tag",
    "name",
    "similar",
    "meta",
    "project",
    "user",
    "ai",
    "suggested",
];
/// How strongly each relationship pulls documents into the same cluster.
const PULL: [f32; 11] = [0.9, 3.0, 1.2, 1.2, 0.8, 2.2, 0.5, 1.2, 4.0, 2.5, 0.0];

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub kind: u8,
    pub cluster: i64,
    pub folder: i64,
    pub size: i64,
    pub created: i64,
    pub modified: i64,
    pub added: i64,
    pub fav: bool,
    pub err: bool,
    pub broken: bool,
    pub color: Option<String>,
    pub alias: Vec<String>,
    pub degree: u32,
    pub slot: i64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub a: i64,
    pub b: i64,
    pub kind: u8,
    pub w: f32,
}
pub type Key = (i64, i64, u8);
impl Edge {
    pub fn key(&self) -> Key {
        (self.a, self.b, self.kind)
    }
}

#[derive(Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub idx: HashMap<i64, usize>,
    pub edges: Vec<Edge>,
    pub clusters: BTreeMap<i64, String>,
    pub broken: Vec<(i64, String)>,
    pub version: u64,
    pub forced: Vec<(String, u64, Vec<f32>)>,
}
impl Graph {
    pub fn node(&self, id: i64) -> Option<&Node> {
        self.idx.get(&id).map(|&i| &self.nodes[i])
    }
    pub fn neighbors(&self, id: i64) -> Vec<Edge> {
        self.edges
            .iter()
            .filter(|e| e.a == id || e.b == id)
            .copied()
            .collect()
    }
}

// ---- text similarity ---------------------------------------------------------------------------------------

/// Inverted index over each document's most telling words.
#[derive(Default)]
pub struct Terms {
    ids: HashMap<String, u32>,
    pub words: Vec<String>,
    pub docs: HashMap<i64, Vec<(u32, f32)>>,
    post: Vec<Vec<i64>>,
}
impl Terms {
    pub fn set(&mut self, file: i64, t: &[(String, f32)]) {
        self.remove(file);
        let v: Vec<(u32, f32)> = t
            .iter()
            .map(|(w, s)| {
                let i = *self.ids.entry(w.clone()).or_insert_with(|| {
                    self.words.push(w.clone());
                    self.post.push(vec![]);
                    self.words.len() as u32 - 1
                });
                self.post[i as usize].push(file);
                (i, *s)
            })
            .collect();
        self.docs.insert(file, v);
    }
    pub fn remove(&mut self, file: i64) {
        for (t, _) in self.docs.remove(&file).unwrap_or_default() {
            self.post[t as usize].retain(|&f| f != file);
        }
    }
    fn idf(&self, t: u32) -> f32 {
        (1.0 + self.docs.len() as f32 / (1.0 + self.post[t as usize].len() as f32)).ln()
    }
    fn norm(&self, v: &[(u32, f32)]) -> f32 {
        v.iter()
            .map(|&(t, w)| (w * self.idf(t)).powi(2))
            .sum::<f32>()
            .sqrt()
            .max(1e-6)
    }
    /// The documents that use the same distinctive words, best first, scored 0 to 1 (cosine of TF-IDF).
    pub fn nearest(&self, q: &[(u32, f32)], skip: i64, k: usize, min: f32) -> Vec<(i64, f32)> {
        let cap = (self.docs.len() / 8).clamp(60, 1500);
        let mut acc: HashMap<i64, (f32, u32)> = HashMap::new();
        for &(t, w) in q {
            let p = &self.post[t as usize];
            if p.len() < 2 && skip != 0 || p.len() > cap {
                continue; // a word nearly every document uses says nothing about similarity
            }
            let i = self.idf(t);
            for &f in p {
                if f != skip {
                    if let Some(x) = self.docs[&f].iter().find(|x| x.0 == t) {
                        let e = acc.entry(f).or_default();
                        e.0 += w * x.1 * i * i;
                        e.1 += 1;
                    }
                }
            }
        }
        let nq = self.norm(q);
        let mut v: Vec<(i64, f32)> = acc
            .into_iter()
            .filter(|(_, (_, n))| *n >= 3 || skip == 0)
            .map(|(f, (s, _))| (f, s / (nq * self.norm(&self.docs[&f]))))
            .filter(|x| x.1 >= min)
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(k);
        v
    }
    pub fn query(&self, text: &str, k: usize) -> Vec<(i64, f32)> {
        let q: Vec<_> = crate::extract::terms("", &Default::default(), text)
            .into_iter()
            .filter_map(|(w, s)| self.ids.get(&w).map(|&i| (i, s)))
            .collect();
        self.nearest(&q, 0, k, 0.02)
    }
    /// The words that set a group of documents apart from the rest.
    pub fn label(&self, files: &[i64], n: usize) -> Vec<String> {
        let mut m: HashMap<u32, f32> = HashMap::new();
        for f in files {
            for &(t, w) in self.docs.get(f).into_iter().flatten().take(25) {
                *m.entry(t).or_default() += w * self.idf(t);
            }
        }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        v.into_iter()
            .take(n)
            .map(|(t, _)| self.words[t as usize].clone())
            .collect()
    }
    pub fn common(&self, a: i64, b: i64, n: usize) -> Vec<String> {
        let (Some(x), Some(y)) = (self.docs.get(&a), self.docs.get(&b)) else {
            return vec![];
        };
        let y: HashMap<u32, f32> = y.iter().copied().collect();
        let mut v: Vec<_> = x
            .iter()
            .filter_map(|(t, w)| y.get(t).map(|z| (*t, w * z * self.idf(*t).powi(2))))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.into_iter()
            .take(n)
            .map(|x| self.words[x.0 as usize].clone())
            .collect()
    }
}

/// Recomputes the similar documents of `files` and stores them.
pub fn update_similar(app: &App, files: &[i64]) -> Res<()> {
    let (min, k) = {
        let c = app.cfg.read();
        (
            c.s("/indexing/similarity").as_f64().unwrap_or(0.2) as f32,
            c.s("/indexing/neighbors").as_u64().unwrap_or(4) as usize,
        )
    };
    let found: Vec<(i64, Vec<(i64, f32)>)> = {
        let t = app.terms.read();
        files
            .par_iter()
            .filter_map(|f| {
                t.docs
                    .get(f)
                    .filter(|d| d.len() >= 5)
                    .map(|d| (*f, t.nearest(d, *f, k, min)))
            })
            .collect()
    };
    app.db.tx(|t| {
        let mut del = t
            .prepare_cached("DELETE FROM idx.sim WHERE a=?1")
            .ctx("db")?;
        for f in files {
            del.execute([f]).ctx("db")?;
        }
        let mut ins = t
            .prepare_cached("INSERT OR REPLACE INTO idx.sim(a,b,w) VALUES(?1,?2,?3)")
            .ctx("db")?;
        for (a, v) in &found {
            for (b, w) in v {
                ins.execute(params![a, b, w]).ctx("db")?;
            }
        }
        Ok(())
    })
}

// ---- building ----------------------------------------------------------------------------------------------

const PROJECT_FILES: &[&str] = &[
    "cargo.toml",
    "package.json",
    "pyproject.toml",
    "go.mod",
    "pom.xml",
    "project.godot",
    "cmakelists.txt",
    "composer.json",
    "gemfile",
    "build.gradle",
    "default.project.json",
];

/// `report v2 (final)` and `report_v3` share the stem `report`.
fn stem_key(name: &str) -> String {
    let s = name
        .rsplit_once('.')
        .map(|x| x.0)
        .unwrap_or(name)
        .to_lowercase();
    let t: Vec<&str> = s
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| {
            w.len() > 1
                && !matches!(
                    *w,
                    "final" | "copy" | "draft" | "new" | "old" | "ver" | "version" | "kopia"
                )
        })
        .collect();
    let k = t.join(" ");
    if k.chars().count() < 5
        || matches!(
            k.as_str(),
            "readme"
                | "index"
                | "main"
                | "untitled"
                | "license"
                | "changelog"
                | "image"
                | "screenshot"
        )
    {
        String::new()
    } else {
        k
    }
}

struct Resolver<'a> {
    by_path: HashMap<String, i64>,
    by_name: HashMap<String, Vec<(i64, &'a str)>>,
    by_alias: HashMap<String, Vec<(i64, &'a str)>>,
}
impl<'a> Resolver<'a> {
    fn new(files: &'a [Node]) -> Self {
        let mut r = Resolver {
            by_path: HashMap::with_capacity(files.len()),
            by_name: HashMap::with_capacity(files.len() * 2),
            by_alias: HashMap::new(),
        };
        for f in files {
            r.by_path
                .insert(f.path.replace('\\', "/").to_lowercase(), f.id);
            let n = f.name.to_lowercase();
            if let Some((s, _)) = n.rsplit_once('.') {
                r.by_name
                    .entry(s.to_string())
                    .or_default()
                    .push((f.id, &f.path));
            }
            r.by_name.entry(n).or_default().push((f.id, &f.path));
            for a in &f.alias {
                let a = a.to_lowercase();
                r.by_alias.entry(a).or_default().push((f.id, &f.path));
            }
        }
        r
    }
    fn find(&self, from: &Node, target: &str) -> Option<i64> {
        let t = target.replace('\\', "/").to_lowercase();
        let t = t.trim_start_matches("./").trim_end_matches('/');
        let dir = from.path.replace('\\', "/").to_lowercase();
        let mut up = dir.rsplit_once('/').map(|x| x.0);
        // Relative to the file first, then to each parent folder up to the drive.
        while let Some(d) = up {
            let p =
                path_str(&normalize(std::path::Path::new(&format!("{d}/{t}")))).replace('\\', "/");
            if let Some(i) = self
                .by_path
                .get(&p)
                .or_else(|| self.by_path.get(&format!("{p}.md")))
            {
                return Some(*i);
            }
            up = d.rsplit_once('/').map(|x| x.0);
        }
        let last = t.rsplit('/').next().unwrap_or(t);
        let c = self.by_name.get(last).or_else(|| self.by_alias.get(last))?;
        // Several files share the name: the one closest in the folder tree wins, Markdown before others.
        let common = |p: &str| {
            p.bytes()
                .zip(from.path.bytes())
                .take_while(|(a, b)| a == b)
                .count()
        };
        c.iter()
            .filter(|(i, p)| {
                *i != from.id
                    && (!t.contains('/') || p.replace('\\', "/").to_lowercase().contains(t))
            })
            .max_by_key(|(i, p)| (common(p), p.ends_with(".md"), -i))
            .map(|x| x.0)
    }
}

/// Links a set of files without drawing every pair: all pairs when small, a ring when large.
fn weave(ids: &[i64], out: &mut Vec<Edge>, kind: u8, w: f32) {
    let mut add = |a: i64, b: i64| {
        out.push(Edge {
            a: a.min(b),
            b: a.max(b),
            kind,
            w,
        })
    };
    if ids.len() <= 4 {
        for i in 0..ids.len() {
            for j in i + 1..ids.len() {
                add(ids[i], ids[j]);
            }
        }
    } else {
        for i in 0..ids.len() {
            add(ids[i], ids[(i + 1) % ids.len()]);
        }
    }
}

pub fn build(app: &App) -> Res<Graph> {
    let db = app.db.r();
    let mut g = Graph::default();
    let mut metas: Vec<(i64, String)> = vec![];
    {
        let mut st = db.prepare_cached("SELECT id,name,path,kind,size,created,modified,added,favorite,status,color,cluster,slot,meta FROM files").ctx("graph")?;
        let mut q = st.query([]).ctx("graph")?;
        while let Some(r) = q.next().ctx("graph")? {
            let get = || -> rusqlite::Result<Node> {
                let k: String = r.get(3)?;
                Ok(Node {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    path: r.get(2)?,
                    kind: KINDS.iter().position(|x| *x == k).unwrap_or(9) as u8,
                    size: r.get(4)?,
                    created: r.get(5)?,
                    modified: r.get(6)?,
                    added: r.get(7)?,
                    fav: r.get(8)?,
                    err: r.get::<_, String>(9)? == "error",
                    broken: false,
                    color: r.get(10)?,
                    cluster: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
                    slot: r.get::<_, Option<i64>>(12)?.unwrap_or(-1),
                    folder: 0,
                    alias: vec![],
                    degree: 0,
                })
            };
            let mut n = get().ctx("graph")?;
            let m: String = r.get(13).ctx("graph")?;
            if m.contains("\"alias") {
                n.alias = serde_json::from_str(&m)
                    .map(|m| crate::extract::aliases(&m))
                    .unwrap_or_default();
            }
            if m.len() > 2 {
                metas.push((n.id, m));
            }
            g.nodes.push(n);
        }
    }
    let mut edges: Vec<Edge> = vec![];
    let push = |edges: &mut Vec<Edge>, a: i64, b: i64, kind: u8, w: f32| {
        if a != b {
            edges.push(Edge {
                a: a.min(b),
                b: a.max(b),
                kind,
                w,
            });
        }
    };

    // Folders: one node per folder that holds something, up to the imported root.
    let roots: Vec<(i64, String, String)> = db
        .prepare_cached("SELECT id,path,name FROM roots")
        .ctx("graph")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .ctx("graph")?
        .flatten()
        .collect();
    let mut known: HashMap<String, (i64, i64, Option<String>)> = db
        .prepare_cached("SELECT path,id,slot,color FROM folders")
        .ctx("graph")?
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                (
                    r.get(1)?,
                    r.get::<_, Option<i64>>(2)?.unwrap_or(-1),
                    r.get(3)?,
                ),
            ))
        })
        .ctx("graph")?
        .flatten()
        .collect();
    drop(db);
    let root_of: HashSet<&str> = roots.iter().map(|r| r.1.as_str()).collect();
    let parent = |p: &str| p.rfind(['/', '\\']).map(|i| p[..i].to_string());
    let mut dirs: HashMap<String, (i64, i64, bool)> = HashMap::new(); // path -> earliest, latest, is project
    for n in &g.nodes {
        let marker = PROJECT_FILES.contains(&n.name.to_lowercase().as_str())
            || matches!(
                n.name.rsplit('.').next(),
                Some("sln" | "csproj" | "uproject")
            );
        let mut p = parent(&n.path);
        let mut first = true;
        while let Some(d) = p {
            let e = dirs.entry(d.clone()).or_insert((i64::MAX, 0, false));
            e.0 = e.0.min(n.created.min(n.modified));
            e.1 = e.1.max(n.modified);
            e.2 |= first && marker;
            first = false;
            p = if root_of.contains(d.as_str()) {
                None
            } else {
                parent(&d)
            };
        }
    }
    let fresh: Vec<String> = dirs
        .keys()
        .filter(|d| !known.contains_key(*d))
        .cloned()
        .collect();
    if !fresh.is_empty() {
        app.db.tx(|t| {
            for d in &fresh {
                t.execute("INSERT OR IGNORE INTO folders(path) VALUES(?1)", [d])
                    .ctx("db")?;
                let id = t
                    .query_row("SELECT id FROM folders WHERE path=?1", [d], |r| r.get(0))
                    .ctx("db")?;
                known.insert(d.clone(), (id, -1, None));
            }
            Ok(())
        })?;
    }
    for n in &mut g.nodes {
        n.folder = parent(&n.path)
            .and_then(|d| known.get(&d))
            .map(|x| -x.0)
            .unwrap_or(0);
    }
    let files = g.nodes.len();
    for (d, (t0, t1, proj)) in &dirs {
        let (id, slot, color) = known[d].clone();
        let name = roots
            .iter()
            .find(|r| r.1 == *d)
            .map(|r| r.2.clone())
            .unwrap_or_else(|| d.rsplit(['/', '\\']).next().unwrap_or(d).to_string());
        let up = if root_of.contains(d.as_str()) {
            0
        } else {
            parent(d)
                .and_then(|p| known.get(&p))
                .map(|x| -x.0)
                .unwrap_or(0)
        };
        g.nodes.push(Node {
            id: -id,
            name,
            path: d.clone(),
            kind: if *proj { 2 } else { 8 },
            cluster: 0,
            folder: up,
            size: 0,
            created: *t0,
            modified: *t1,
            added: *t0,
            fav: false,
            err: false,
            broken: false,
            color,
            alias: vec![],
            degree: 0,
            slot,
        });
    }
    g.nodes[files..].sort_by(|a, b| a.path.cmp(&b.path));
    for n in &g.nodes {
        if n.folder != 0 {
            push(&mut edges, n.id, n.folder, 0, 0.4);
        }
    }

    // Links written in the documents, and mentions of other files.
    let db = app.db.r();
    let by: HashMap<i64, usize> = g.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    let res = Resolver::new(&g.nodes[..files]);
    {
        let mut st = db
            .prepare_cached("SELECT file,target,kind FROM links")
            .ctx("graph")?;
        let list: Vec<(i64, String, String)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .ctx("graph")?
            .flatten()
            .collect();
        let found: Vec<Option<i64>> = list
            .par_iter()
            .map(|(f, t, _)| by.get(f).and_then(|&i| res.find(&g.nodes[i], t)))
            .collect();
        for ((f, t, k), hit) in list.into_iter().zip(found) {
            match hit {
                Some(b) => push(
                    &mut edges,
                    f,
                    b,
                    if k == "link" { 1 } else { 2 },
                    if k == "link" { 1.0 } else { 0.6 },
                ),
                None if k == "link" => g.broken.push((f, t)),
                None => {}
            }
        }
    }
    // Shared tags, close file names, shared metadata.
    let mut tags: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for (f, t) in db
        .prepare_cached("SELECT file,tag FROM tags ORDER BY file")
        .ctx("graph")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .ctx("graph")?
        .flatten()
    {
        tags.entry(t).or_default().push(f);
    }
    for v in tags.values().filter(|v| v.len() > 1) {
        weave(v, &mut edges, 3, (3.0 / v.len() as f32).clamp(0.25, 0.8));
    }
    let mut stems: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for n in &g.nodes[..files] {
        let k = stem_key(&n.name);
        if !k.is_empty() {
            stems.entry(k).or_default().push(n.id);
        }
    }
    for v in stems.values().filter(|v| (2..=24).contains(&v.len())) {
        weave(v, &mut edges, 4, 0.5);
    }
    let mut shared: BTreeMap<(bool, String), Vec<i64>> = BTreeMap::new();
    for (f, m) in &metas {
        let Ok(Value::Object(m)) = serde_json::from_str::<Value>(m) else {
            continue;
        };
        for (k, v) in &m {
            let proj = k == "project";
            if proj
                || matches!(
                    k.as_str(),
                    "author" | "source" | "course" | "category" | "client" | "series" | "type"
                )
            {
                let vals: Vec<&str> = v
                    .as_str()
                    .into_iter()
                    .chain(
                        v.as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|x| x.as_str()),
                    )
                    .collect();
                for s in vals.into_iter().filter(|s| !s.is_empty() && s.len() < 120) {
                    shared
                        .entry((proj, format!("{k}:{}", s.to_lowercase())))
                        .or_default()
                        .push(*f);
                }
            }
        }
    }
    for ((proj, _), v) in shared.iter().filter(|x| x.1.len() > 1) {
        weave(
            v,
            &mut edges,
            if *proj { 7 } else { 6 },
            if *proj { 0.7 } else { 0.35 },
        );
    }
    for (a, b, w) in db
        .prepare_cached("SELECT a,b,w FROM idx.sim")
        .ctx("graph")?
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, f64>(2)? as f32,
            ))
        })
        .ctx("graph")?
        .flatten()
    {
        if by.contains_key(&a) && by.contains_key(&b) {
            push(&mut edges, a, b, 5, w);
        }
    }
    // Relationships people or AI added. Endpoints are stored by path, so they survive a rebuild.
    let ends: HashMap<&str, i64> = g.nodes.iter().map(|n| (n.path.as_str(), n.id)).collect();
    for (a, b, k, c, s) in db
        .prepare_cached("SELECT a,b,kind,confidence,status FROM edges WHERE status!='rejected'")
        .ctx("graph")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<f64>>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .ctx("graph")?
        .flatten()
    {
        if let (Some(&a), Some(&b)) = (ends.get(a.as_str()), ends.get(b.as_str())) {
            push(
                &mut edges,
                a,
                b,
                if s == "pending" {
                    10
                } else if k == "ai" {
                    9
                } else {
                    8
                },
                c.unwrap_or(1.0) as f32,
            );
        }
    }
    drop(ends);
    drop(res);
    drop(db);
    let mut best: HashMap<Key, f32> = HashMap::with_capacity(edges.len());
    for e in edges {
        let w = best.entry(e.key()).or_insert(e.w);
        *w = w.max(e.w);
    }
    g.edges = best
        .into_iter()
        .map(|((a, b, kind), w)| Edge { a, b, kind, w })
        .collect();
    g.edges.par_sort_unstable_by_key(|e| e.key());
    for e in &g.edges {
        g.nodes[by[&e.a]].degree += 1;
        g.nodes[by[&e.b]].degree += 1;
    }
    for (f, _) in &g.broken {
        g.nodes[by[f]].broken = true;
    }
    g.idx = by;
    Ok(g)
}

// ---- clusters ----------------------------------------------------------------------------------------------

/// Louvain community detection. Deterministic: same graph, same communities.
fn louvain(n: usize, edges: &[(u32, u32, f32)]) -> Vec<u32> {
    let mut group: Vec<u32> = (0..n as u32).collect();
    let mut cur: Vec<(u32, u32, f32)> = edges.to_vec();
    let mut size = n;
    for _ in 0..6 {
        let mut adj: Vec<Vec<(u32, f32)>> = vec![vec![]; size];
        let mut own = vec![0f32; size];
        for &(a, b, w) in &cur {
            if a == b {
                own[a as usize] += 2.0 * w;
            } else {
                adj[a as usize].push((b, w));
                adj[b as usize].push((a, w));
            }
        }
        let k: Vec<f32> = (0..size)
            .map(|i| own[i] + adj[i].iter().map(|x| x.1).sum::<f32>())
            .collect();
        let m2 = k.iter().sum::<f32>().max(1e-6);
        let mut c: Vec<u32> = (0..size as u32).collect();
        let mut tot = k.clone();
        let mut seen: HashMap<u32, f32> = HashMap::new();
        let mut moved_any = false;
        for _ in 0..12 {
            let mut moved = 0;
            for i in 0..size {
                seen.clear();
                for &(j, w) in &adj[i] {
                    *seen.entry(c[j as usize]).or_default() += w;
                }
                let old = c[i];
                tot[old as usize] -= k[i];
                let gain = |g: u32, w: f32| w - k[i] * tot[g as usize] / m2;
                let mut best = (
                    old,
                    gain(old, seen.get(&old).copied().unwrap_or(0.0)) + 1e-5,
                );
                for (&g, &w) in &seen {
                    let x = gain(g, w);
                    if x > best.1 + 1e-7 || (x - best.1).abs() <= 1e-7 && g < best.0 {
                        best = (g, x);
                    }
                }
                tot[best.0 as usize] += k[i];
                if best.0 != old {
                    c[i] = best.0;
                    moved += 1;
                }
            }
            moved_any |= moved > 0;
            if moved * 200 < size {
                break;
            }
        }
        if !moved_any {
            break;
        }
        let mut ren: HashMap<u32, u32> = HashMap::new();
        for x in &mut c {
            let l = ren.len() as u32;
            *x = *ren.entry(*x).or_insert(l);
        }
        group.iter_mut().for_each(|g| *g = c[*g as usize]);
        let mut agg: BTreeMap<(u32, u32), f32> = BTreeMap::new();
        for &(a, b, w) in &cur {
            let (a, b) = (c[a as usize], c[b as usize]);
            *agg.entry((a.min(b), a.max(b))).or_default() += w;
        }
        size = ren.len();
        cur = agg.into_iter().map(|((a, b), w)| (a, b, w)).collect();
    }
    group
}

pub struct Shift {
    pub kind: &'static str,
    pub text: String,
    pub files: Vec<i64>,
}

/// Finds clusters and keeps the identity of the ones that already existed, so colours and places stay put.
/// `full` regroups everything; otherwise only new documents are placed, next to what they relate to.
pub fn cluster(app: &App, g: &mut Graph, full: bool) -> Res<Vec<Shift>> {
    let mut shifts = vec![];
    let rootish: HashSet<i64> = g
        .nodes
        .iter()
        .filter(|n| n.id < 0 && n.folder == 0)
        .map(|n| n.id)
        .collect();
    let old: HashMap<i64, i64> = g
        .nodes
        .iter()
        .filter(|n| n.cluster > 0)
        .map(|n| (n.id, n.cluster))
        .collect();
    let mut names: BTreeMap<i64, (String, bool)> = app
        .db
        .r()
        .prepare_cached("SELECT id,label,custom FROM clusters")
        .ctx("db")?
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))
        .ctx("db")?
        .flatten()
        .collect();
    let first = names.is_empty();
    if full {
        let e: Vec<(u32, u32, f32)> = g
            .edges
            .iter()
            .filter(|e| {
                PULL[e.kind as usize] > 0.0 && !rootish.contains(&e.a) && !rootish.contains(&e.b)
            })
            .map(|e| {
                (
                    g.idx[&e.a] as u32,
                    g.idx[&e.b] as u32,
                    PULL[e.kind as usize] * (0.35 + e.w),
                )
            })
            .collect();
        let mut part = louvain(g.nodes.len(), &e);
        // Fragments too small to be a subject join the one they are tied to most; three rounds let them follow their folders up.
        for _ in 0..3 {
            let mut size: HashMap<u32, usize> = HashMap::new();
            part.iter()
                .enumerate()
                .filter(|(i, _)| g.nodes[*i].id > 0)
                .for_each(|(_, c)| *size.entry(*c).or_default() += 1);
            let small = |c: u32| size.get(&c).copied().unwrap_or(0) < 6;
            let mut pull: BTreeMap<(u32, u32), f32> = BTreeMap::new();
            for &(a, b, w) in &e {
                let (a, b) = (part[a as usize], part[b as usize]);
                if a != b {
                    if small(a) {
                        *pull.entry((a, b)).or_default() += w;
                    }
                    if small(b) {
                        *pull.entry((b, a)).or_default() += w;
                    }
                }
            }
            let mut to: HashMap<u32, (u32, f32)> = HashMap::new();
            for ((a, b), w) in pull {
                let w = if small(b) { w * 0.5 } else { w };
                let x = to.entry(a).or_insert((b, w));
                if w > x.1 {
                    *x = (b, w);
                }
            }
            if to.is_empty() {
                break;
            }
            // Two fragments that point at each other must not swap places forever.
            let dest = |c: u32| match to.get(&c) {
                Some(&(d, _)) if !small(d) || to.get(&d).map(|x| x.0) != Some(c) || c > d => d,
                _ => c,
            };
            part.iter_mut().for_each(|c| *c = dest(*c));
        }
        let mut groups: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        part.iter()
            .enumerate()
            .for_each(|(i, &c)| groups.entry(c).or_default().push(i));
        let mut groups: Vec<Vec<usize>> = groups.into_values().collect();
        groups.sort_by_key(|v| std::cmp::Reverse(v.len()));
        let mut old_size: HashMap<i64, usize> = HashMap::new();
        old.values()
            .for_each(|c| *old_size.entry(*c).or_default() += 1);
        let mut taken: HashSet<i64> = HashSet::new();
        let mut next = names.keys().max().copied().unwrap_or(0) + 1;
        for v in &groups {
            let files = v.iter().filter(|&&i| g.nodes[i].id > 0).count();
            if files < 3 {
                v.iter().for_each(|&i| g.nodes[i].cluster = 0); // too small to be a subject of its own
                continue;
            }
            let mut from: BTreeMap<i64, usize> = BTreeMap::new();
            v.iter()
                .filter_map(|&i| old.get(&g.nodes[i].id))
                .for_each(|c| *from.entry(*c).or_default() += 1);
            let mut from: Vec<_> = from.into_iter().collect();
            from.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
            let ids = || {
                v.iter()
                    .map(|&i| g.nodes[i].id)
                    .filter(|i| *i > 0)
                    .take(40)
                    .collect::<Vec<_>>()
            };
            let keep = from
                .iter()
                .find(|(c, n)| {
                    !taken.contains(c)
                        && names.contains_key(c)
                        && *n * 3 >= old_size[c].min(v.len())
                })
                .map(|x| x.0);
            let id = keep.unwrap_or_else(|| {
                next += 1;
                next - 1
            });
            taken.insert(id);
            if !first {
                let merged: Vec<String> = from
                    .iter()
                    .filter(|(c, n)| *c != id && *n * 2 > old_size[c] && *n > 3)
                    .filter_map(|(c, _)| names.get(c).map(|x| x.0.clone()))
                    .collect();
                if !merged.is_empty() && keep.is_some() {
                    shifts.push(Shift {
                        kind: "cluster_merged",
                        text: format!("{} grew to include {}", names[&id].0, merged.join(", ")),
                        files: ids(),
                    });
                } else if keep.is_none() {
                    let src = from
                        .first()
                        .filter(|x| x.1 * 2 > v.len())
                        .and_then(|x| names.get(&x.0));
                    shifts.push(Shift {
                        kind: if src.is_some() {
                            "cluster_split"
                        } else {
                            "cluster_new"
                        },
                        text: src
                            .map(|s| format!("split off from {}", s.0))
                            .unwrap_or_default(),
                        files: ids(),
                    });
                }
            }
            for &i in v {
                g.nodes[i].cluster = id;
            }
            if let Some(s) = shifts.last_mut().filter(|s| {
                s.kind != "cluster_merged"
                    && s.files
                        .first()
                        .is_some_and(|f| g.nodes[g.idx[f]].cluster == id)
            }) {
                s.text = format!("#{id} {}", s.text);
            }
        }
    } else {
        // New documents join the cluster most of their relationships point to.
        let todo: Vec<i64> = g
            .nodes
            .iter()
            .filter(|n| n.cluster == 0 && n.id > 0)
            .map(|n| n.id)
            .collect();
        if !todo.is_empty() {
            let set: HashSet<i64> = todo.iter().copied().collect();
            let mut votes: HashMap<i64, BTreeMap<i64, f32>> = HashMap::new();
            for e in &g.edges {
                for (x, y) in [(e.a, e.b), (e.b, e.a)] {
                    if set.contains(&x) {
                        let c = g.nodes[g.idx[&y]].cluster;
                        if c > 0 {
                            *votes.entry(x).or_default().entry(c).or_default() +=
                                PULL[e.kind as usize] * (0.35 + e.w);
                        }
                    }
                }
            }
            for (f, v) in votes {
                if let Some((c, _)) = v.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
                    let i = g.idx[&f];
                    g.nodes[i].cluster = c;
                }
            }
        }
    }
    // Folders take the cluster most of their files are in.
    let mut votes: HashMap<i64, HashMap<i64, usize>> = HashMap::new();
    let mut members: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for n in g.nodes.iter().filter(|n| n.id > 0) {
        *votes
            .entry(n.folder)
            .or_default()
            .entry(n.cluster)
            .or_default() += 1;
        if n.cluster > 0 {
            members.entry(n.cluster).or_default().push(n.id);
        }
    }
    // Deepest first, so a folder that only holds folders takes the subject of what is inside them.
    let mut dirs: Vec<usize> = (0..g.nodes.len()).filter(|&i| g.nodes[i].id < 0).collect();
    dirs.sort_by_key(|&i| std::cmp::Reverse(g.nodes[i].path.len()));
    for i in dirs {
        let (id, up) = (g.nodes[i].id, g.nodes[i].folder);
        let v = votes.remove(&id).unwrap_or_default();
        g.nodes[i].cluster = v
            .iter()
            .filter(|x| *x.0 > 0)
            .max_by_key(|x| (x.1, -x.0))
            .map(|x| *x.0)
            .unwrap_or(0);
        let to = votes.entry(up).or_default();
        v.into_iter()
            .for_each(|(c, n)| *to.entry(c).or_default() += n);
    }
    // Names: the shared folder when most files come from one, otherwise the subject's own words.
    let t = app.terms.read();
    let mut used: HashSet<String> = names
        .iter()
        .filter(|(k, v)| v.1 && members.contains_key(k))
        .map(|(_, v)| v.0.clone())
        .collect();
    for (c, f) in &members {
        if names.get(c).is_some_and(|n| n.1 || !full) {
            continue;
        }
        let mut dirs: HashMap<i64, usize> = HashMap::new();
        f.iter()
            .for_each(|i| *dirs.entry(g.nodes[g.idx[i]].folder).or_default() += 1);
        let top = dirs.into_iter().max_by_key(|x| (x.1, -x.0));
        let by_folder = top
            .filter(|x| x.1 * 10 >= f.len() * 6 && !rootish.contains(&x.0))
            .and_then(|x| g.idx.get(&x.0))
            .map(|&i| g.nodes[i].name.clone());
        let words = || t.label(f, 3).iter().map(|w| capital(w)).collect::<Vec<_>>();
        let mut label = by_folder
            .unwrap_or_else(|| words().into_iter().take(2).collect::<Vec<_>>().join(" & "));
        if label.is_empty() {
            label = top
                .and_then(|x| g.idx.get(&x.0))
                .map(|&i| g.nodes[i].name.clone())
                .unwrap_or_else(|| format!("Cluster {c}"));
        }
        if used.contains(&label) {
            label = match words().first().filter(|w| !label.contains(w.as_str())) {
                Some(w) => format!("{label}: {w}"),
                None => format!("{label} {c}"),
            };
        }
        used.insert(label.clone());
        names.insert(*c, (label, false));
    }
    drop(t);
    for s in &mut shifts {
        if let Some((id, rest)) = s
            .text
            .strip_prefix('#')
            .and_then(|x| x.split_once(' '))
            .map(|(a, b)| (a.to_string(), b.to_string()))
        {
            let label = id
                .parse()
                .ok()
                .and_then(|i: i64| names.get(&i))
                .map(|x| x.0.clone())
                .unwrap_or_default();
            s.text = if rest.is_empty() {
                format!("New cluster: {label}")
            } else {
                format!("{label} {rest}")
            };
        }
    }
    g.clusters = names
        .into_iter()
        .filter(|(k, _)| members.contains_key(k))
        .map(|(k, v)| (k, v.0))
        .collect();
    layout::assign_slots(g, false);
    save_places(app, g)?;
    Ok(shifts)
}
fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

pub fn save_places(app: &App, g: &Graph) -> Res<()> {
    app.db.tx(|t| {
        t.execute("DELETE FROM clusters WHERE custom=0", []).ctx("db")?;
        let mut st = t.prepare_cached("INSERT INTO clusters(id,label,created) VALUES(?1,?2,?3) ON CONFLICT(id) DO NOTHING").ctx("db")?;
        for (c, l) in &g.clusters {
            st.execute(params![c, l, now()]).ctx("db")?;
        }
        let mut st = t.prepare_cached("UPDATE files SET cluster=?2, slot=?3 WHERE id=?1 AND (cluster IS NOT ?2 OR slot IS NOT ?3)").ctx("db")?;
        for n in g.nodes.iter().filter(|n| n.id > 0) {
            st.execute(params![n.id, n.cluster, n.slot]).ctx("db")?;
        }
        Ok(())
    })
}

// ---- publishing --------------------------------------------------------------------------------------------

pub fn node_json(n: &Node) -> Value {
    json!([
        n.id,
        n.name,
        n.kind,
        n.cluster,
        n.folder,
        n.size,
        n.created,
        n.modified,
        n.added,
        n.degree,
        n.fav as u8 | (n.err as u8) << 1 | (n.broken as u8) << 2,
        n.color,
        n.alias
    ])
}
fn edge_json(e: &Edge) -> Value {
    json!([e.a, e.b, e.kind, (e.w * 100.0).round() / 100.0])
}
fn clusters_json(g: &Graph) -> Value {
    let mut n: BTreeMap<i64, usize> = BTreeMap::new();
    g.nodes
        .iter()
        .filter(|x| x.id > 0)
        .for_each(|x| *n.entry(x.cluster).or_default() += 1);
    json!(g
        .clusters
        .iter()
        .map(|(id, l)| json!({ "id": id, "label": l, "count": n.get(id).unwrap_or(&0) }))
        .collect::<Vec<_>>())
}
pub fn full_json(g: &Graph) -> Value {
    json!({ "v": g.version, "nodes": g.nodes.iter().map(node_json).collect::<Vec<_>>(), "edges": g.edges.iter().map(edge_json).collect::<Vec<_>>(), "clusters": clusters_json(g), "broken": g.broken.len() })
}

/// Rebuilds the graph, publishes what changed, and records newly discovered relationships as real events.
pub fn refresh(app: &App, recluster: Option<bool>, source: &str) -> Res<()> {
    let _one = app.graph_lock.lock();
    let mut g = build(app)?;
    let (old_nodes, old_edges, ver): (HashMap<i64, Node>, HashSet<Key>, u64) = {
        let o = app.graph.read();
        (
            o.nodes.iter().map(|n| (n.id, n.clone())).collect(),
            o.edges.iter().map(|e| e.key()).collect(),
            o.version,
        )
    };
    let loose = g
        .nodes
        .iter()
        .filter(|n| n.id > 0 && n.cluster == 0)
        .count();
    let files = g.nodes.iter().filter(|n| n.id > 0).count();
    let fresh = g
        .nodes
        .iter()
        .filter(|n| n.id > 0 && !old_nodes.contains_key(&n.id))
        .count();
    let full = recluster
        .unwrap_or(ver > 0 && files > 5 && (fresh * 5 > files || loose * 4 > files && fresh > 0));
    let shifts = cluster(app, &mut g, full)?;
    g.version = ver + 1;

    let changed: Vec<Value> = g
        .nodes
        .iter()
        .filter(|n| old_nodes.get(&n.id) != Some(n))
        .map(node_json)
        .collect();
    let gone: Vec<i64> = old_nodes
        .keys()
        .filter(|k| !g.idx.contains_key(k))
        .copied()
        .collect();
    let now_keys: HashSet<Key> = g.edges.iter().map(|e| e.key()).collect();
    let new_edges: Vec<Edge> = g
        .edges
        .iter()
        .filter(|e| !old_edges.contains(&e.key()))
        .copied()
        .collect();
    let lost: Vec<Key> = old_edges
        .iter()
        .filter(|k| !now_keys.contains(k))
        .copied()
        .collect();
    if changed.len() + gone.len() + new_edges.len() + lost.len() > 0 || full {
        let big = changed.len() > 20_000 || new_edges.len() > 40_000;
        app.emit("graph", if big || ver == 0 { json!({ "v": g.version, "reload": true }) } else {
            json!({ "v": g.version, "nodes": changed, "gone": gone, "edges": new_edges.iter().map(edge_json).collect::<Vec<_>>(), "lost": lost, "clusters": clusters_json(&g), "broken": g.broken.len() })
        });
    }
    // The first build after a start only restores what was known, so it is not news.
    if ver > 0 {
        let find = |kinds: &[u8]| {
            new_edges
                .iter()
                .filter(|e| kinds.contains(&e.kind) && old_nodes.len() > 1)
                .copied()
                .collect::<Vec<_>>()
        };
        let nm = |i: i64| g.node(i).map(|n| n.name.clone()).unwrap_or_default();
        for (kinds, one, many) in [
            (&[1u8][..], "linked", "new links between documents"),
            (&[5][..], "is similar to", "new similarity relationships"),
            (
                &[2, 3, 6, 7][..],
                "relates to",
                "new relationships from tags, mentions and metadata",
            ),
        ] {
            let v = find(kinds);
            let Some(e) = v.first() else { continue };
            let text = if v.len() == 1 {
                format!("{} {one} {}", nm(e.a), nm(e.b))
            } else {
                format!("Discovered {} {many}", v.len())
            };
            let pairs: Vec<[i64; 2]> = v.iter().take(60).map(|e| [e.a, e.b]).collect();
            app.event(
                "connected",
                "connections",
                (e.a > 0).then_some(e.a),
                &nm(e.a),
                json!(pairs),
                source,
                &text,
                "ok",
                v.len() as i64,
            );
        }
        for s in shifts.iter().take(6) {
            app.event(
                s.kind,
                "groups",
                s.files.first().copied(),
                "",
                json!(s.files),
                source,
                &s.text,
                "ok",
                1,
            );
        }
    }
    *app.graph.write() = g;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn communities_split_two_cliques() {
        let mut e = vec![];
        for o in [0u32, 5] {
            for i in 0..5 {
                for j in i + 1..5 {
                    e.push((o + i, o + j, 1.0));
                }
            }
        }
        e.push((0, 5, 0.2));
        let c = louvain(10, &e);
        assert!(
            c[..5].iter().all(|x| *x == c[0]) && c[5..].iter().all(|x| *x == c[5]) && c[0] != c[5]
        );
    }
    #[test]
    fn stems() {
        assert_eq!(
            stem_key("Network Report v2 (final).pdf"),
            stem_key("network_report_v3.docx")
        );
        assert_eq!(stem_key("readme.md"), "");
    }
    #[test]
    fn similarity_prefers_the_same_subject() {
        let mut t = Terms::default();
        let docs = [
            "kernel exploit buffer overflow shellcode stack",
            "buffer overflow exploit stack canary kernel",
            "tomato basil garlic pasta sauce oven",
            "pasta sauce garlic oven cheese basil",
        ];
        for (i, d) in docs.iter().enumerate() {
            t.set(
                i as i64 + 1,
                &crate::extract::terms("", &Default::default(), d),
            );
        }
        assert_eq!(t.nearest(&t.docs[&1], 1, 1, 0.05)[0].0, 2);
        assert_eq!(t.nearest(&t.docs[&3], 3, 1, 0.05)[0].0, 4);
        t.remove(2);
        assert!(t.nearest(&t.docs[&1], 1, 1, 0.05).is_empty());
    }
}
