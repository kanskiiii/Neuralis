//! Groups: named, coloured, nestable sets of folders, tags and files. The spine is built from them.
use crate::{db::rows, util::*, App};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

pub fn list(app: &App) -> Res<Vec<Value>> {
    let mut v = rows(&app.db.r(), "SELECT id,parent,name,color,icon,note,sort,pinned,hidden,spine,favorite,visible,(SELECT json_group_array(json_object('type',type,'value',value)) FROM group_rules r WHERE r.grp=g.id) AS rules_json FROM groups g ORDER BY pinned DESC,sort,id", [])?;
    let own: HashMap<i64, BTreeSet<i64>> = v
        .iter()
        .map(|g| (g["id"].as_i64().unwrap(), direct(app, &g["rules"])))
        .collect();
    let kids: Vec<(i64, i64)> = v
        .iter()
        .filter_map(|g| Some((g["parent"].as_i64()?, g["id"].as_i64()?)))
        .collect();
    for g in &mut v {
        let mut s = BTreeSet::new();
        collect(g["id"].as_i64().unwrap(), &own, &kids, &mut s, 0);
        g["files"] = json!(s);
    }
    Ok(v)
}
fn collect(
    id: i64,
    own: &HashMap<i64, BTreeSet<i64>>,
    kids: &[(i64, i64)],
    out: &mut BTreeSet<i64>,
    depth: u8,
) {
    if depth < 24 {
        out.extend(own.get(&id).into_iter().flatten());
        kids.iter()
            .filter(|k| k.0 == id)
            .for_each(|k| collect(k.1, own, kids, out, depth + 1));
    }
}
fn direct(app: &App, rules: &Value) -> BTreeSet<i64> {
    let mut out = BTreeSet::new();
    for r in rules.as_array().into_iter().flatten() {
        let v = r["value"].as_str().unwrap_or("");
        match r["type"].as_str() {
            Some("folder") => {
                let pre = format!(
                    "{}{}",
                    v.trim_end_matches(['/', '\\']),
                    std::path::MAIN_SEPARATOR
                );
                out.extend(
                    app.graph
                        .read()
                        .nodes
                        .iter()
                        .filter(|n| n.path == v || n.path.starts_with(&pre))
                        .map(|n| n.id),
                );
            }
            Some("file") => out.extend(
                app.graph
                    .read()
                    .nodes
                    .iter()
                    .filter(|n| n.path == v)
                    .map(|n| n.id),
            ),
            Some("cluster") => out.extend(v.parse::<i64>().ok().into_iter().flat_map(|c| {
                app.graph
                    .read()
                    .nodes
                    .iter()
                    .filter(|n| n.cluster == c)
                    .map(|n| n.id)
                    .collect::<Vec<_>>()
            })),
            _ => {
                if let Ok(mut st) = app.db.r().prepare_cached(
                    "SELECT file FROM tags WHERE tag=?1 OR substr(tag,1,length(?1)+1)=?1||'/'",
                ) {
                    if let Ok(q) = st.query_map([v.trim_start_matches('#').to_lowercase()], |r| {
                        r.get::<_, i64>(0)
                    }) {
                        out.extend(q.flatten());
                    }
                }
            }
        }
    }
    out
}
pub fn members(app: &App, id: i64) -> Res<Vec<i64>> {
    Ok(list(app)?
        .into_iter()
        .find(|g| g["id"] == id)
        .and_then(|g| {
            g["files"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_i64()).collect())
        })
        .unwrap_or_default())
}

/// Creates (`id` absent) or changes a group. Only the fields that are present change.
pub fn save(app: &App, a: &Value, source: &str) -> Res<Value> {
    let name = a["name"].as_str().map(str::trim);
    if name == Some("") {
        return Err("Give the group a name".into());
    }
    let fresh = a["id"].as_i64().is_none();
    let id = app.db.tx(|t| {
        let id = match a["id"].as_i64() {
            Some(i) => i,
            None => {
                let n: i64 = t
                    .query_row("SELECT COALESCE(MAX(sort),0)+1 FROM groups", [], |r| {
                        r.get(0)
                    })
                    .ctx("db")?;
                t.execute(
                    "INSERT INTO groups(name,color,sort) VALUES(?1,?2,?3)",
                    params![
                        name.ok_or("Give the group a name")?,
                        a["color"].as_str().unwrap_or("#7cc4ff"),
                        n
                    ],
                )
                .ctx("db")?;
                t.last_insert_rowid()
            }
        };
        for f in ["name", "color", "icon", "note"] {
            if let Some(v) = a[f].as_str() {
                t.execute(
                    &format!("UPDATE groups SET {f}=?2 WHERE id=?1"),
                    params![id, v.trim()],
                )
                .ctx("db")?;
            }
        }
        for f in ["sort", "pinned", "hidden", "spine", "favorite", "visible"] {
            if let Some(v) = a[f].as_i64().or(a[f].as_bool().map(|b| b as i64)) {
                t.execute(
                    &format!("UPDATE groups SET {f}=?2 WHERE id=?1"),
                    params![id, v],
                )
                .ctx("db")?;
            }
        }
        if let Some(p) = a.get("parent") {
            // A group cannot end up inside itself.
            let mut up = p.as_i64();
            for _ in 0..64 {
                match up {
                    Some(u) if u == id => return Err("A group cannot be inside itself".into()),
                    Some(u) => {
                        up = t
                            .query_row("SELECT parent FROM groups WHERE id=?1", [u], |r| r.get(0))
                            .map_err(|_| "That parent group no longer exists")?
                    }
                    None => break,
                }
            }
            t.execute(
                "UPDATE groups SET parent=?2 WHERE id=?1",
                params![id, p.as_i64()],
            )
            .ctx("db")?;
        }
        if let Some(r) = a["rules"].as_array() {
            t.execute("DELETE FROM group_rules WHERE grp=?1", [id])
                .ctx("db")?;
            add_rules(t, id, r)?;
        }
        if let Some(r) = a["add"].as_array() {
            add_rules(t, id, r)?;
        }
        if let Some(r) = a["remove"].as_array() {
            for x in r {
                t.execute(
                    "DELETE FROM group_rules WHERE grp=?1 AND type=?2 AND value=?3",
                    params![id, x["type"].as_str(), x["value"].as_str()],
                )
                .ctx("db")?;
            }
        }
        Ok(id)
    })?;
    app.emit("groups", json!({}));
    if fresh || a["add"].is_array() || a["rules"].is_array() {
        let m = members(app, id)?;
        let n: String = app
            .db
            .r()
            .query_row("SELECT name FROM groups WHERE id=?1", [id], |r| r.get(0))
            .ctx("This group no longer exists")?;
        app.event(
            if fresh { "group_new" } else { "group_changed" },
            "groups",
            m.iter().find(|i| **i > 0).copied(),
            &n,
            json!(m.iter().take(80).collect::<Vec<_>>()),
            source,
            &if fresh {
                format!("Created the group {n}")
            } else {
                format!("Changed the group {n}")
            },
            "ok",
            1,
        );
    }
    Ok(json!({ "id": id }))
}
fn add_rules(t: &rusqlite::Transaction, id: i64, r: &[Value]) -> Res<()> {
    for x in r {
        let (k, v) = (
            x["type"].as_str().unwrap_or(""),
            x["value"].as_str().unwrap_or("").trim(),
        );
        if !matches!(k, "folder" | "tag" | "file" | "cluster") || v.is_empty() {
            return Err("A group rule needs a folder, tag, file or cluster".into());
        }
        let v = if k == "tag" {
            v.trim_start_matches('#').to_lowercase()
        } else {
            v.to_string()
        };
        t.execute(
            "INSERT OR IGNORE INTO group_rules(grp,type,value) VALUES(?1,?2,?3)",
            params![id, k, v],
        )
        .ctx("db")?;
    }
    Ok(())
}
pub fn remove(app: &App, id: i64) -> Res<Value> {
    let n: String = app
        .db
        .r()
        .query_row("SELECT name FROM groups WHERE id=?1", [id], |r| r.get(0))
        .ctx("This group no longer exists")?;
    app.db
        .w()
        .execute("DELETE FROM groups WHERE id=?1", [id])
        .ctx("db")?;
    app.emit("groups", json!({}));
    app.event(
        "group_removed",
        "groups",
        None,
        &n,
        json!([]),
        "user",
        &format!("Removed the group {n}. Its documents were not touched."),
        "ok",
        1,
    );
    Ok(json!({}))
}
