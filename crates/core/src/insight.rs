//! What the vault knows about itself: details, relationships, duplicates, gaps, history.
use crate::{
    db::rows,
    graph::{self, EDGES},
    util::*,
    vault, App,
};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The hover card and inspector for one node.
pub fn card(app: &App, id: i64) -> Res<Value> {
    let g = app.graph.read();
    let n = g.node(id).ok_or("This node is no longer in the graph")?;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for e in g.edges.iter().filter(|e| e.a == id || e.b == id) {
        *counts.entry(EDGES[e.kind as usize]).or_default() += 1;
    }
    let cluster = g.clusters.get(&n.cluster).cloned();
    let folder = g.node(n.folder).map(|f| f.path.clone());
    if id < 0 {
        let kids: Vec<&graph::Node> = g.nodes.iter().filter(|x| x.folder == id).collect();
        return Ok(
            json!({ "id": id, "name": n.name, "path": n.path, "kind": graph::KINDS[n.kind as usize], "created": n.created, "modified": n.modified, "degree": n.degree, "counts": counts, "cluster": cluster, "folder": folder, "tags": [],
            "items": kids.len(), "size": kids.iter().map(|k| k.size).sum::<i64>(), "preview": kids.iter().take(12).map(|k| k.name.clone()).collect::<Vec<_>>().join(", ") }),
        );
    }
    let deg = n.degree;
    drop(g);
    let mut f = rows(&app.db.r(), "SELECT id,name,title,path,rel,ext,kind,mime,size,created,modified,added,indexed,status,error,words,preview,summary,summary_by,favorite,color,meta AS meta_json,(SELECT json_group_array(tag) FROM tags t WHERE t.file=f.id) AS tags_json,(SELECT json_group_array(tag) FROM tags t WHERE t.file=f.id AND manual=1) AS manual_json FROM files f WHERE id=?1", [id])?.pop().ok_or("This document is no longer in the vault")?;
    f["degree"] = json!(deg);
    f["counts"] = json!(counts);
    f["cluster"] = json!(cluster);
    f["folder"] = json!(folder);
    Ok(f)
}

/// Every relationship of a node, with the reason it exists.
pub fn relations(app: &App, id: i64) -> Res<Value> {
    let g = app.graph.read();
    g.node(id).ok_or("This node is no longer in the graph")?;
    let near = g.neighbors(id);
    let mut out = vec![];
    let db = app.db.r();
    let outgoing: HashSet<i64> = near
        .iter()
        .filter(|e| e.kind == 1)
        .map(|e| if e.a == id { e.b } else { e.a })
        .filter(|o| {
            let name = g
                .node(*o)
                .map(|n| n.name.to_lowercase())
                .unwrap_or_default();
            let alias: Vec<String> = g
                .node(*o)
                .map(|n| n.alias.iter().map(|a| a.to_lowercase()).collect())
                .unwrap_or_default();
            let stem = name
                .rsplit_once('.')
                .map(|x| x.0.to_string())
                .unwrap_or(name.clone());
            db.prepare_cached("SELECT target FROM links WHERE file=?1 AND kind='link'")
                .ok()
                .and_then(|mut s| {
                    s.query_map([id], |r| r.get::<_, String>(0)).ok().map(|q| {
                        q.flatten().any(|t| {
                            let t = t.to_lowercase();
                            let l = t.rsplit(['/', '\\']).next().unwrap_or(&t);
                            l == name || l == stem || alias.iter().any(|a| a == l)
                        })
                    })
                })
                .unwrap_or(false)
        })
        .collect();
    let tags = |i: i64| -> HashSet<String> {
        db.prepare_cached("SELECT tag FROM tags WHERE file=?1")
            .ok()
            .and_then(|mut s| {
                s.query_map([i], |r| r.get(0))
                    .ok()
                    .map(|q| q.flatten().collect())
            })
            .unwrap_or_default()
    };
    let mine = tags(id);
    for e in near {
        let o = if e.a == id { e.b } else { e.a };
        let Some(n) = g.node(o) else { continue };
        let kind = EDGES[e.kind as usize];
        let why = match kind {
            "link" if outgoing.contains(&o) => "This document links to it".to_string(),
            "link" => "Links to this document".into(),
            "reference" => "One mentions the other by file name".into(),
            "tag" => format!(
                "Both tagged {}",
                mine.intersection(&tags(o))
                    .map(|t| format!("#{t}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            "folder" if o < 0 => "Folder".into(),
            "folder" => "Inside this folder".into(),
            "name" => "Nearly the same file name".into(),
            "similar" => format!(
                "Similar text: {}",
                app.terms.read().common(id, o, 5).join(", ")
            ),
            "meta" => "Same author, source or category".into(),
            "project" => "Same project".into(),
            _ => String::new(),
        };
        let mut r = json!({ "id": o, "name": n.name, "kind": kind, "type": graph::KINDS[n.kind as usize], "weight": e.w, "why": why, "out": outgoing.contains(&o) });
        if e.kind >= 8 {
            let (p, q) = (&g.node(e.a).unwrap().path, &g.node(e.b).unwrap().path);
            if let Some(x) = rows(&db, "SELECT id,rel,note,confidence,provider,status,created FROM edges WHERE (a=?1 AND b=?2 OR a=?2 AND b=?1) AND status!='rejected' ORDER BY id DESC LIMIT 1", params![p, q])?.pop() {
                r["edge"] = x["id"].clone();
                r["rel"] = x["rel"].clone();
                r["why"] = x["note"].clone();
                r["provider"] = x["provider"].clone();
                r["confidence"] = x["confidence"].clone();
                r["status"] = x["status"].clone();
            }
        }
        out.push(r);
    }
    let rank = |k: &str| {
        [
            "user",
            "ai",
            "link",
            "suggested",
            "reference",
            "similar",
            "project",
            "tag",
            "name",
            "meta",
            "folder",
        ]
        .iter()
        .position(|x| *x == k)
        .unwrap_or(99)
    };
    out.sort_by(|a, b| {
        rank(a["kind"].as_str().unwrap())
            .cmp(&rank(b["kind"].as_str().unwrap()))
            .then(
                b["weight"]
                    .as_f64()
                    .unwrap_or(0.0)
                    .total_cmp(&a["weight"].as_f64().unwrap_or(0.0)),
            )
    });
    let broken: Vec<&String> = g
        .broken
        .iter()
        .filter(|b| b.0 == id)
        .map(|b| &b.1)
        .collect();
    Ok(json!({ "items": out, "broken": broken }))
}

/// Adds a relationship. AI ones carry their explanation and wait for approval unless the client may manage the vault.
#[allow(clippy::too_many_arguments)]
pub fn connect(
    app: &App,
    a: i64,
    b: i64,
    kind: &str,
    rel: &str,
    note: &str,
    confidence: Option<f64>,
    provider: Option<&str>,
    status: &str,
    source: &str,
) -> Res<Value> {
    if a == b {
        return Err("A document cannot be connected to itself".into());
    }
    let (pa, pb) = (
        path_str(&vault::path_of(app, a)?),
        path_str(&vault::path_of(app, b)?),
    );
    let (pa, pb) = if pa < pb { (pa, pb) } else { (pb, pa) };
    let conf = confidence.map(|c| c.clamp(0.0, 1.0));
    app.db.w().execute("INSERT INTO edges(a,b,kind,rel,note,confidence,provider,status,created) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(a,b,kind) DO UPDATE SET rel=excluded.rel,note=excluded.note,confidence=excluded.confidence,provider=excluded.provider,status=excluded.status",
        params![pa, pb, kind, if rel.is_empty() { "related" } else { rel }, note, conf, provider, status, now()]).ctx("Could not save the connection")?;
    let id: i64 = app
        .db
        .r()
        .query_row(
            "SELECT id FROM edges WHERE a=?1 AND b=?2 AND kind=?3",
            [&pa, &pb, &kind.to_string()],
            |r| r.get(0),
        )
        .ctx("db")?;
    graph::refresh(app, None, source)?;
    let nm = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string();
    let text = if status == "pending" {
        format!(
            "Suggested: {} {} {}",
            nm(&pa),
            if rel.is_empty() { "relates to" } else { rel },
            nm(&pb)
        )
    } else {
        format!("Connected {} and {}", nm(&pa), nm(&pb))
    };
    app.event(
        if kind == "ai" {
            "ai_connected"
        } else {
            "connected"
        },
        if kind == "ai" { "ai" } else { "connections" },
        (a > 0).then_some(a),
        &nm(&pa),
        json!([[a, b]]),
        source,
        &text,
        status,
        1,
    );
    Ok(json!({ "id": id }))
}
/// status: approved, rejected or (to edit) the same with new `rel` and `note`.
pub fn review_edge(
    app: &App,
    id: i64,
    status: &str,
    rel: Option<&str>,
    note: Option<&str>,
) -> Res<Value> {
    if !matches!(status, "approved" | "rejected" | "pending") {
        return Err("Unknown decision".into());
    }
    let n = app
        .db
        .w()
        .execute(
            "UPDATE edges SET status=?2,rel=COALESCE(?3,rel),note=COALESCE(?4,note) WHERE id=?1",
            params![id, status, rel, note],
        )
        .ctx("db")?;
    if n == 0 {
        return Err("This connection no longer exists".into());
    }
    graph::refresh(app, None, "user")?;
    Ok(json!({}))
}
pub fn disconnect(app: &App, id: i64) -> Res<Value> {
    app.db
        .w()
        .execute("DELETE FROM edges WHERE id=?1", [id])
        .ctx("db")?;
    graph::refresh(app, None, "user")?;
    Ok(json!({}))
}
pub fn suggestions(app: &App, status: &str) -> Res<Vec<Value>> {
    let v = rows(&app.db.r(), "SELECT id,a,b,kind,rel,note,confidence,provider,status,created FROM edges WHERE kind='ai' AND (?1='all' OR status=?1) ORDER BY confidence DESC,id DESC LIMIT 500", [status])?;
    let g = app.graph.read();
    let by: HashMap<&str, i64> = g.nodes.iter().map(|n| (n.path.as_str(), n.id)).collect();
    Ok(v.into_iter()
        .map(|mut e| {
            for k in ["a", "b"] {
                let p = e[k].as_str().unwrap_or("").to_string();
                e[format!("{k}Id")] = json!(by.get(p.as_str()));
                e[format!("{k}Name")] = json!(p.rsplit(['/', '\\']).next());
            }
            e
        })
        .collect())
}

pub fn duplicates(app: &App) -> Res<Value> {
    let same = rows(&app.db.r(), "SELECT hash,size,json_group_array(json_object('id',id,'name',name,'path',path,'modified',modified)) AS files_json FROM files WHERE size>0 GROUP BY hash HAVING count(*)>1 ORDER BY size*(count(*)-1) DESC LIMIT 300", [])?;
    let near = rows(&app.db.r(), "SELECT s.a,s.b,s.w,x.name AS aName,y.name AS bName,x.path AS aPath,y.path AS bPath FROM idx.sim s JOIN files x ON x.id=s.a JOIN files y ON y.id=s.b WHERE s.w>0.86 AND x.hash!=y.hash AND (s.a<s.b OR NOT EXISTS(SELECT 1 FROM idx.sim r WHERE r.a=s.b AND r.b=s.a)) ORDER BY s.w DESC LIMIT 200", [])?;
    Ok(
        json!({ "same": same, "near": near, "wasted": same.iter().map(|g| g["size"].as_i64().unwrap_or(0) * (g["files"].as_array().map(|a| a.len()).unwrap_or(1) as i64 - 1)).sum::<i64>() }),
    )
}

pub fn gaps(app: &App) -> Res<Value> {
    let g = app.graph.read();
    let mut linked: HashSet<i64> = HashSet::new();
    for e in g.edges.iter().filter(|e| e.kind != 0) {
        linked.insert(e.a);
        linked.insert(e.b);
    }
    let isolated: Vec<Value> = g.nodes.iter().filter(|n| n.id > 0 && !linked.contains(&n.id)).map(|n| json!({ "id": n.id, "name": n.name, "path": n.path, "kind": graph::KINDS[n.kind as usize], "modified": n.modified })).collect();
    // Strong text similarity without any written link is the best local hint of a missing connection.
    let written: HashSet<(i64, i64)> = g
        .edges
        .iter()
        .filter(|e| matches!(e.kind, 1 | 8 | 9 | 10))
        .map(|e| (e.a, e.b))
        .collect();
    let mut miss: Vec<&graph::Edge> = g
        .edges
        .iter()
        .filter(|e| {
            e.kind == 5
                && e.w > 0.32
                && e.w < 0.86
                && !written.contains(&(e.a, e.b))
                && [e.a, e.b].iter().all(|i| {
                    g.node(*i).is_some_and(|n| {
                        matches!(
                            graph::KINDS[n.kind as usize],
                            "note" | "document" | "research"
                        ) && !["license", "licence", "copying", "changelog"]
                            .iter()
                            .any(|x| n.name.to_lowercase().starts_with(x))
                    })
                })
        })
        .collect();
    miss.sort_by(|a, b| b.w.total_cmp(&a.w));
    let t = app.terms.read();
    let missing: Vec<Value> = miss.iter().take(120).map(|e| json!({ "a": e.a, "b": e.b, "aName": g.node(e.a).map(|n| &n.name), "bName": g.node(e.b).map(|n| &n.name), "w": e.w, "shared": t.common(e.a, e.b, 6) })).collect();
    let broken: Vec<Value> = g
        .broken
        .iter()
        .take(500)
        .map(|(f, t)| json!({ "file": f, "name": g.node(*f).map(|n| &n.name), "target": t }))
        .collect();
    let n = g.nodes.iter().filter(|n| n.id > 0).count();
    Ok(
        json!({ "isolated": isolated.iter().take(400).collect::<Vec<_>>(), "isolatedCount": isolated.len(), "missing": missing, "broken": broken, "brokenCount": g.broken.len(), "files": n }),
    )
}

pub fn activity(app: &App, a: &Value) -> Res<Vec<Value>> {
    let cats: Vec<&str> = a["cats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .collect();
    let c = if cats.is_empty() {
        "1".to_string()
    } else {
        format!(
            "cat IN ({})",
            cats.iter()
                .filter(|c| c.chars().all(|x| x.is_ascii_alphanumeric()))
                .map(|c| format!("'{c}'"))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    rows(&app.db.r(), &format!("SELECT id,ts,type,cat,file,name,related AS related_json,source,text,status,n FROM events WHERE (hidden=0 OR ?1) AND {c} AND ts>=?2 AND ts<=?3 AND id<?4 ORDER BY id DESC LIMIT ?5"),
        params![a["all"].as_bool().unwrap_or(false), a["from"].as_i64().unwrap_or(0), a["to"].as_i64().unwrap_or(i64::MAX), a["before"].as_i64().unwrap_or(i64::MAX), a["limit"].as_i64().unwrap_or(200).min(2000)])
}

/// Counts per day: when documents were written, added and changed, and every recorded kind of event.
pub fn timeline(app: &App, a: &Value) -> Res<Value> {
    let (from, to) = (
        a["from"].as_i64().unwrap_or(0),
        a["to"].as_i64().unwrap_or(i64::MAX),
    );
    let db = app.db.r();
    let days = |sql: &str| -> Res<Vec<Value>> { rows(&db, sql, params![from, to]) };
    let docs = days("SELECT min(created,modified)/86400000 AS day,kind,count(*) AS n FROM files WHERE min(created,modified) BETWEEN ?1 AND ?2 GROUP BY 1,2 ORDER BY 1")?;
    let edits = days("SELECT modified/86400000 AS day,count(*) AS n FROM files WHERE modified BETWEEN ?1 AND ?2 GROUP BY 1 ORDER BY 1")?;
    let events = days("SELECT ts/86400000 AS day,cat,sum(n) AS n FROM events WHERE ts BETWEEN ?1 AND ?2 GROUP BY 1,2 ORDER BY 1")?;
    let added = days("SELECT added/86400000 AS day,count(*) AS n FROM files WHERE added BETWEEN ?1 AND ?2 GROUP BY 1 ORDER BY 1")?;
    let first: Option<i64> = db
        .query_row(
            "SELECT min(min(created,modified)) FROM files WHERE min(created,modified)>0",
            [],
            |r| r.get(0),
        )
        .optional()
        .ctx("db")?
        .flatten();
    Ok(json!({ "docs": docs, "edits": edits, "events": events, "added": added, "first": first }))
}

pub fn overview(app: &App) -> Res<Value> {
    let db = app.db.r();
    let f = |q: &str| rows(&db, q, []);
    Ok(json!({
        "recent": f("SELECT f.id,f.name,f.kind,f.rel,o.ts FROM opened o JOIN files f ON f.id=o.file ORDER BY o.ts DESC LIMIT 30")?,
        "modified": f("SELECT id,name,kind,rel,modified AS ts FROM files ORDER BY modified DESC LIMIT 30")?,
        "favorites": f("SELECT id,name,kind,rel,modified AS ts FROM files WHERE favorite=1 ORDER BY name LIMIT 200")?,
        "searches": f("SELECT q,ts FROM searches ORDER BY ts DESC LIMIT 20")?,
        "tags": f("SELECT tag,count(*) AS n FROM tags GROUP BY tag ORDER BY n DESC,tag LIMIT 500")?,
        "roots": f("SELECT r.id,r.path,r.name,r.kind,r.watch,r.last_scan,(SELECT count(*) FROM files f WHERE f.root=r.id) AS files FROM roots r ORDER BY r.id")?,
        "sources": f("SELECT path,dest,last_scan FROM sources ORDER BY path")?,
    }))
}
