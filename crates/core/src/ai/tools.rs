//! The operations AI may perform on the vault, and the one place that decides whether it may.
use crate::{
    backup,
    db::rows,
    graph::{self, EDGES, KINDS},
    groups, insight, search,
    util::*,
    vault, App,
};
use rusqlite::params;
use serde_json::{json, Value};
use std::sync::Arc;

pub const LEVELS: [&str; 6] = [
    "Off",
    "Read only",
    "Read and suggest changes",
    "Read and create",
    "Read, create and edit",
    "Full vault management",
];

#[derive(Clone, Debug)]
pub struct Actor {
    pub id: String,
    pub name: String,
    pub level: u8,
    pub delete: bool,
}
impl Actor {
    pub fn assistant(app: &App) -> Actor {
        let c = app.cfg.read();
        let a = c.s("/ai/assistant");
        let on = a["enabled"].as_bool().unwrap_or(true);
        Actor {
            id: "assistant".into(),
            name: "Neuralis assistant".into(),
            level: if on {
                a["level"].as_u64().unwrap_or(1) as u8
            } else {
                0
            },
            delete: a["delete"].as_bool().unwrap_or(false),
        }
    }
    /// Looked up on every call, so revoking a client takes effect at once.
    pub fn client(app: &App, id: &str) -> Option<Actor> {
        let c = app.cfg.read();
        let x = c
            .s("/ai/clients")
            .as_array()?
            .iter()
            .find(|x| x["id"] == id)?
            .clone();
        Some(Actor {
            id: id.into(),
            name: x["name"].as_str().unwrap_or(id).into(),
            level: if x["enabled"].as_bool().unwrap_or(false) {
                x["level"].as_u64().unwrap_or(1) as u8
            } else {
                0
            },
            delete: x["delete"].as_bool().unwrap_or(false),
        })
    }
    pub fn source(&self) -> String {
        format!("ai:{}", self.name)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Need {
    Read = 1,
    Create = 3,
    Edit = 4,
    Manage = 5,
    Delete = 6,
}
pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    pub need: Need,
    pub schema: Value,
}

fn t(name: &'static str, need: Need, about: &'static str, props: Value, req: &[&str]) -> Tool {
    Tool {
        name,
        about,
        need,
        schema: json!({ "type": "object", "properties": props, "required": req }),
    }
}
pub fn all() -> Vec<Tool> {
    use Need::*;
    let s = |d: &str| json!({ "type": "string", "description": d });
    let n = |d: &str| json!({ "type": "integer", "description": d });
    let doc = "Path, file name or id of the document";
    vec![
        t("list_vault_files", Read, "List documents, newest first. Filter by folder, type (note, image, document, data, code, research, web, other) or tag.", json!({ "folder": s("Folder path or part of it"), "type": s("Kind of document"), "tag": s("Tag"), "limit": n("At most this many, default 100"), "offset": n("Skip this many") }), &[]),
        t("read_note", Read, "Read the text of any document in the vault, including PDF, DOCX and XLSX files.", json!({ "note": s(doc), "offset": n("Start at this character"), "limit": n("At most this many characters, default 40000") }), &["note"]),
        t("search_notes", Read, "Search names and full text. Supports operators such as tag:, type:, path:, before:, after: and \"exact phrases\".", json!({ "query": s("What to look for"), "limit": n("At most this many, default 20"), "mode": { "type": "string", "enum": ["smart", "exact", "regex"] } }), &["query"]),
        t("get_file_metadata", Read, "Details of one document: type, size, dates, tags, summary, connection counts.", json!({ "note": s(doc) }), &["note"]),
        t("get_vault_structure", Read, "The folder tree with the number of documents in each folder, plus the clusters found in the vault.", json!({}), &[]),
        t("list_tags", Read, "Every tag with how many documents use it.", json!({}), &[]),
        t("list_connections", Read, "Every relationship of a document with its type and the reason it exists.", json!({ "note": s(doc) }), &["note"]),
        t("get_related_notes", Read, "Documents about the same subject, by text similarity and connections.", json!({ "note": s(doc), "limit": n("Default 15") }), &["note"]),
        t("get_group_contents", Read, "The documents in a group. Without a name, lists the groups.", json!({ "group": s("Group name") }), &[]),
        t("get_recently_modified", Read, "Documents changed most recently.", json!({ "limit": n("Default 30") }), &[]),
        t("get_knowledge_graph", Read, "Nodes and relationships, around one document or for the most connected documents.", json!({ "note": s("Centre on this document"), "limit": n("At most this many documents, default 80") }), &[]),
        t("get_knowledge_gaps", Read, "Isolated documents, broken links, and similar documents that are not connected.", json!({}), &[]),
        t("find_duplicates", Read, "Identical files and near-identical documents.", json!({}), &[]),
        t("get_current_view", Read, "What the user has open or selected in Neuralis right now.", json!({}), &[]),
        t("create_note", Create, "Create a Markdown note. It appears in the brain at once. Link to others with [[Note name]].", json!({ "title": s("Title, used as the file name"), "content": s("Markdown"), "folder": s("Folder inside the vault, default the notes folder"), "tags": { "type": "array", "items": { "type": "string" } } }), &["title", "content"]),
        t("suggest_connection", Create, "Suggest a relationship between two documents. The user reviews it before it counts as confirmed.", json!({ "source": s(doc), "target": s(doc), "relationship": s("Short phrase such as: explains, contradicts, extends, is an example of"), "explanation": s("Why, in one or two sentences, based on what the documents say"), "confidence": { "type": "number", "minimum": 0, "maximum": 1 } }), &["source", "target", "relationship", "explanation", "confidence"]),
        t("create_connection", Create, "Create a relationship between two documents. Without full management permission it waits for the user's approval.", json!({ "source": s(doc), "target": s(doc), "relationship": s("Short phrase"), "explanation": s("Why") }), &["source", "target"]),
        t("create_collection", Create, "Create a group from tags, folders or documents. No file is moved.", json!({ "name": s("Group name"), "color": s("Hex colour"), "description": s("What it holds"), "notes": { "type": "array", "items": { "type": "string" } }, "tags": { "type": "array", "items": { "type": "string" } }, "folders": { "type": "array", "items": { "type": "string" } } }), &["name"]),
        t("set_summary", Edit, "Store a short summary of a document. It is shown as AI-written and does not change the file.", json!({ "note": s(doc), "summary": s("Two or three sentences") }), &["note", "summary"]),
        t("add_tags", Edit, "Add tags to a document without changing the file.", json!({ "note": s(doc), "tags": { "type": "array", "items": { "type": "string" } } }), &["note", "tags"]),
        t("update_note", Edit, "Change a text document: replace all of it with `content`, or one exact passage with `find` and `replace`, or add to the end with `append`. The previous version is kept.", json!({ "note": s(doc), "content": s("New full text"), "find": s("Exact passage that occurs once"), "replace": s("Its replacement"), "append": s("Text to add at the end") }), &["note"]),
        t("rename_note", Edit, "Rename a document. Links that point to it are updated.", json!({ "note": s(doc), "name": s("New name") }), &["note", "name"]),
        t("move_note", Manage, "Move a document to another folder in the vault.", json!({ "note": s(doc), "folder": s("Destination folder") }), &["note", "folder"]),
        t("remove_connection", Manage, "Remove a relationship that a person or an AI added.", json!({ "source": s(doc), "target": s(doc) }), &["source", "target"]),
        t("organize_notes", Manage, "Move many documents into better folders. Each move is one entry.", json!({ "moves": { "type": "array", "items": { "type": "object", "properties": { "note": s(doc), "folder": s("Destination folder") }, "required": ["note", "folder"] } }, "reason": s("Why this structure is better") }), &["moves"]),
        t("delete_note", Delete, "Move a document to the recycle bin.", json!({ "note": s(doc) }), &["note"]),
    ]
}

#[allow(clippy::too_many_arguments)] // one column of the log each
pub fn log(
    app: &App,
    client: &str,
    tool: &str,
    target: &str,
    kind: &str,
    ok: bool,
    detail: &str,
    ms: i64,
) {
    let r = app.db.w().execute("INSERT INTO ai_log(ts,client,tool,target,kind,ok,detail,ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)", params![now(), client, tool, clip(target, 300), kind, ok, clip(detail, 500), ms]);
    if let Err(e) = r {
        eprintln!("could not write the AI log: {e}");
    }
    app.emit("ai_log", json!({ "ts": now(), "client": client, "tool": tool, "target": clip(target, 300), "kind": kind, "ok": ok, "detail": clip(detail, 500), "ms": ms }));
}

/// Runs a tool for `who`. Changes beyond the granted level become proposals the user can apply or reject.
pub fn run(app: &Arc<App>, who: &Actor, name: &str, a: &Value) -> Res<Value> {
    let tools = all();
    let tool = tools
        .iter()
        .find(|x| x.name == name)
        .ok_or_else(|| format!("There is no tool called {name}"))?;
    let target = [
        "note", "query", "title", "group", "name", "source", "folder",
    ]
    .iter()
    .find_map(|k| a[*k].as_str())
    .unwrap_or("")
    .to_string();
    let kind = match tool.need {
        Need::Read => "read",
        Need::Delete => "delete",
        _ => "write",
    };
    let t0 = std::time::Instant::now();
    let may = match tool.need {
        Need::Delete => who.delete && who.level >= 4,
        n => who.level >= n as u8,
    };
    let r = if who.level == 0 {
        Err(format!("{} has no access to this vault. The user can grant it in Neuralis under Settings, Permissions.", who.name))
    } else if let Some(k) = tool.schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|k| k.as_str())
        .find(|k| a[*k].is_null())
    {
        Err(format!("The argument “{k}” is missing"))
    } else if may {
        exec(app, who, name, a)
    } else if who.level >= 2 {
        propose(app, who, name, a)
    } else {
        Err(format!("{} may only read this vault", who.name))
    };
    let d = match &r {
        Ok(v) if v["proposed"].is_i64() => "waiting for approval".to_string(),
        Ok(_) => String::new(),
        Err(e) => e.clone(),
    };
    log(
        app,
        &who.name,
        name,
        &target,
        kind,
        r.is_ok(),
        &d,
        t0.elapsed().as_millis() as i64,
    );
    r
}

fn propose(app: &Arc<App>, who: &Actor, name: &str, a: &Value) -> Res<Value> {
    // Resolve names now, so the user approves the document the AI meant.
    if let Some(n) = a.get("note") {
        vault::find(app, n)?;
    }
    let why = a["reason"]
        .as_str()
        .or(a["explanation"].as_str())
        .unwrap_or("");
    let c = app.db.w();
    c.execute(
        "INSERT INTO proposals(ts,client,tool,args,reason) VALUES(?1,?2,?3,?4,?5)",
        params![now(), who.name, name, a.to_string(), why],
    )
    .ctx("db")?;
    let id = c.last_insert_rowid();
    drop(c);
    app.event(
        "ai_proposed",
        "ai",
        a.get("note").and_then(|n| vault::find(app, n).ok()),
        "",
        json!([]),
        &who.source(),
        &format!("{} proposed: {}", who.name, describe(name, a)),
        "pending",
        1,
    );
    app.emit("proposals", json!({}));
    Ok(
        json!({ "proposed": id, "message": "This change needs the user's approval. It was saved as a proposal in Neuralis and has not been applied." }),
    )
}
pub fn describe(name: &str, a: &Value) -> String {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    match name {
        "create_note" => format!("create “{}”", s("title")),
        "update_note" => format!("edit {}", s("note")),
        "rename_note" => format!("rename {} to {}", s("note"), s("name")),
        "move_note" => format!("move {} to {}", s("note"), s("folder")),
        "delete_note" => format!("delete {}", s("note")),
        "organize_notes" => format!(
            "move {} documents",
            a["moves"].as_array().map(|m| m.len()).unwrap_or(0)
        ),
        "create_collection" => format!("create the group “{}”", s("name")),
        "add_tags" => format!("tag {}", s("note")),
        _ => name.replace('_', " "),
    }
}

/// Applies or rejects a proposal. Approval is the user's, so it runs with the permission it needs.
pub fn decide(app: &Arc<App>, id: i64, yes: bool) -> Res<Value> {
    let p = rows(
        &app.db.r(),
        "SELECT client,tool,args AS args_json,status FROM proposals WHERE id=?1",
        [id],
    )?
    .pop()
    .ok_or("This proposal no longer exists")?;
    if p["status"] != "pending" {
        return Err("This proposal was already decided".into());
    }
    let client = p["client"].as_str().unwrap_or("").to_string();
    let r = if yes {
        exec(
            app,
            &Actor {
                id: "approved".into(),
                name: client,
                level: 5,
                delete: true,
            },
            p["tool"].as_str().unwrap_or(""),
            &p["args"],
        )
    } else {
        Ok(json!({}))
    };
    let (st, res) = match (&r, yes) {
        (Ok(_), true) => ("applied", String::new()),
        (Ok(_), false) => ("rejected", String::new()),
        (Err(e), _) => ("pending", e.clone()),
    };
    app.db
        .w()
        .execute(
            "UPDATE proposals SET status=?2,result=?3 WHERE id=?1",
            params![id, st, res],
        )
        .ctx("db")?;
    app.emit("proposals", json!({}));
    r
}

fn exec(app: &Arc<App>, who: &Actor, name: &str, a: &Value) -> Res<Value> {
    let src = who.source();
    let s = |k: &str| a[k].as_str();
    let lim = |d: i64, m: i64| a["limit"].as_i64().unwrap_or(d).clamp(1, m);
    let strs = |k: &str| {
        a[k].as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect::<Vec<_>>()
    };
    let note = || vault::find(app, &a["note"]);
    let rel = |id: i64| -> String {
        app.db
            .r()
            .query_row("SELECT rel FROM files WHERE id=?1", [id], |r| r.get(0))
            .unwrap_or_default()
    };
    match name {
        "list_vault_files" => {
            let f = s("folder")
                .map(|x| format!("%{}%", x.replace('\\', "/")))
                .unwrap_or("%".into());
            let v = rows(&app.db.r(), "SELECT id,rel AS path,title,kind,size,modified FROM files f WHERE replace(path,'\\','/') LIKE ?1 AND (?2 IS NULL OR kind=?2) AND (?3 IS NULL OR EXISTS(SELECT 1 FROM tags t WHERE t.file=f.id AND t.tag=?3)) ORDER BY modified DESC LIMIT ?4 OFFSET ?5",
                params![f, s("type"), s("tag").map(|t| t.trim_start_matches('#').to_lowercase()), lim(100, 1000), a["offset"].as_i64().unwrap_or(0)])?;
            Ok(json!({ "files": v }))
        }
        "read_note" => {
            let id = note()?;
            if id < 0 {
                return insight::card(app, id);
            }
            let (body, n): (String, String) = app
                .db
                .r()
                .query_row(
                    "SELECT x.body,f.rel FROM files f JOIN idx.fts x ON x.rowid=f.id WHERE f.id=?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ctx("This document has no indexed text")?;
            // Text files are read from disk, so an edit made a moment ago is seen.
            let live = vault::path_of(app, id)
                .ok()
                .filter(|_| {
                    matches!(
                        crate::extract::kind_of(&crate::extract::ext_of(&n)),
                        "note" | "code" | "data" | "web" | "other"
                    ) && !n.ends_with(".xlsx")
                })
                .and_then(|p| std::fs::read(p).ok())
                .filter(|b| b.len() < 8 << 20)
                .and_then(|b| crate::extract::decode(&b))
                .map(|x| x.0);
            let text = live.unwrap_or(body);
            let (o, l) = (
                a["offset"].as_u64().unwrap_or(0) as usize,
                lim(40_000, 200_000) as usize,
            );
            let total = text.chars().count();
            let part: String = text.chars().skip(o).take(l).collect();
            Ok(
                json!({ "id": id, "path": n, "text": part, "characters": total, "more": o + l < total }),
            )
        }
        "search_notes" => {
            let r = search::search(
                app,
                &json!({ "q": s("query"), "limit": lim(20, 100), "mode": s("mode").unwrap_or("smart") }),
            )?;
            Ok(
                json!({ "results": r["results"].as_array().into_iter().flatten().map(|x| json!({ "id": x["id"], "path": x["rel"], "title": x["title"], "kind": x["kind"], "snippet": x["snippet"].as_str().unwrap_or("").replace(['\u{1}', '\u{2}'], "") })).collect::<Vec<_>>() }),
            )
        }
        "get_file_metadata" => insight::card(app, note()?),
        "get_vault_structure" => {
            let g = app.graph.read();
            let mut n: std::collections::HashMap<i64, usize> = Default::default();
            g.nodes
                .iter()
                .filter(|x| x.id > 0)
                .for_each(|x| *n.entry(x.folder).or_default() += 1);
            Ok(
                json!({ "folders": g.nodes.iter().filter(|x| x.id < 0).take(1500).map(|x| json!({ "path": x.path, "documents": n.get(&x.id).unwrap_or(&0) })).collect::<Vec<_>>(), "clusters": g.clusters.values().collect::<Vec<_>>(), "documents": n.values().sum::<usize>(), "vault": app.cfg.read().paths.vault }),
            )
        }
        "list_tags" => Ok(
            json!({ "tags": rows(&app.db.r(), "SELECT tag,count(*) AS documents FROM tags GROUP BY tag ORDER BY 2 DESC LIMIT 1000", [])? }),
        ),
        "list_connections" => insight::relations(app, note()?),
        "get_related_notes" => {
            let id = note()?;
            let mut v = insight::relations(app, id)?["items"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            v.retain(|x| x["kind"] != "folder");
            v.truncate(lim(15, 100) as usize);
            Ok(json!({ "related": v }))
        }
        "get_group_contents" => {
            let l = groups::list(app)?;
            match s("group") {
                None => Ok(
                    json!({ "groups": l.iter().map(|g| json!({ "name": g["name"], "description": g["note"], "documents": g["files"].as_array().map(|f| f.len()) })).collect::<Vec<_>>() }),
                ),
                Some(n) => {
                    let g = l
                        .iter()
                        .find(|g| {
                            g["name"]
                                .as_str()
                                .is_some_and(|x| x.eq_ignore_ascii_case(n))
                        })
                        .ok_or_else(|| format!("There is no group called “{n}”"))?;
                    let gr = app.graph.read();
                    Ok(
                        json!({ "name": g["name"], "documents": g["files"].as_array().into_iter().flatten().filter_map(|i| gr.node(i.as_i64()?)).filter(|n| n.id > 0).take(1000).map(|n| json!({ "id": n.id, "path": n.path })).collect::<Vec<_>>() }),
                    )
                }
            }
        }
        "get_recently_modified" => Ok(
            json!({ "files": rows(&app.db.r(), "SELECT id,rel AS path,title,kind,modified FROM files ORDER BY modified DESC LIMIT ?1", [lim(30, 500)])? }),
        ),
        "get_knowledge_graph" => {
            let g = app.graph.read();
            let max = lim(80, 600) as usize;
            let ids: Vec<i64> = match a.get("note").filter(|n| !n.is_null()) {
                Some(n) => {
                    let id = vault::find(app, n)?;
                    let mut v = vec![id];
                    v.extend(
                        g.neighbors(id)
                            .iter()
                            .map(|e| if e.a == id { e.b } else { e.a }),
                    );
                    v.dedup();
                    v
                }
                None => {
                    let mut v: Vec<&graph::Node> = g.nodes.iter().filter(|n| n.id > 0).collect();
                    v.sort_by_key(|n| std::cmp::Reverse(n.degree));
                    v.iter().map(|n| n.id).collect()
                }
            };
            let set: std::collections::HashSet<i64> = ids.into_iter().take(max).collect();
            Ok(
                json!({ "nodes": g.nodes.iter().filter(|n| set.contains(&n.id)).map(|n| json!({ "id": n.id, "name": n.name, "kind": KINDS[n.kind as usize], "cluster": g.clusters.get(&n.cluster), "connections": n.degree })).collect::<Vec<_>>(),
                "relationships": g.edges.iter().filter(|e| set.contains(&e.a) && set.contains(&e.b)).take(3000).map(|e| json!([e.a, e.b, EDGES[e.kind as usize]])).collect::<Vec<_>>() }),
            )
        }
        "get_knowledge_gaps" => insight::gaps(app),
        "find_duplicates" => insight::duplicates(app),
        "get_current_view" => Ok(app.ai.view.lock().clone()),
        "create_note" => vault::create(
            app,
            &json!({ "title": s("title"), "content": s("content"), "dir": s("folder"), "tags": a["tags"] }),
            &src,
        ),
        "suggest_connection" | "create_connection" => {
            let (x, y) = (
                vault::find(app, &a["source"])?,
                vault::find(app, &a["target"])?,
            );
            let st = if name == "create_connection" && who.level >= 5 {
                "approved"
            } else {
                "pending"
            };
            let r = insight::connect(
                app,
                x,
                y,
                "ai",
                s("relationship").unwrap_or("related"),
                s("explanation").unwrap_or(""),
                a["confidence"].as_f64(),
                Some(&who.name),
                st,
                &src,
            )?;
            app.emit("proposals", json!({}));
            Ok(
                json!({ "id": r["id"], "status": st, "message": if st == "pending" { "Saved as a suggestion for the user to review" } else { "Connected" } }),
            )
        }
        "create_collection" => {
            let mut rules: Vec<Value> = strs("tags")
                .iter()
                .map(|t| json!({ "type": "tag", "value": t }))
                .collect();
            for n in strs("notes") {
                rules.push(json!({ "type": "file", "value": path_str(&vault::path_of(app, vault::find(app, &json!(n))?)?) }));
            }
            for f in strs("folders") {
                rules.push(
                    json!({ "type": "folder", "value": path_str(&vault::folder(app, Some(&f))?) }),
                );
            }
            groups::save(
                app,
                &json!({ "name": s("name"), "color": s("color"), "note": s("description"), "rules": rules }),
                &src,
            )
        }
        "set_summary" => {
            let id = note()?;
            app.db
                .w()
                .execute(
                    "UPDATE files SET summary=?2,summary_by=?3 WHERE id=?1",
                    params![id, s("summary"), who.name],
                )
                .ctx("db")?;
            app.event(
                "ai_summary",
                "ai",
                Some(id),
                &rel(id),
                json!([]),
                &src,
                &format!("{} summarized {}", who.name, rel(id)),
                "ok",
                1,
            );
            Ok(json!({ "id": id }))
        }
        "add_tags" => {
            let id = note()?;
            let mut have: Vec<String> = rows(
                &app.db.r(),
                "SELECT tag FROM tags WHERE file=?1 AND manual=1",
                [id],
            )?
            .iter()
            .filter_map(|x| x["tag"].as_str().map(String::from))
            .collect();
            have.extend(strs("tags"));
            vault::set_tags(app, id, &have)?;
            app.event(
                "ai_tagged",
                "ai",
                Some(id),
                &rel(id),
                json!([]),
                &src,
                &format!("{} tagged {}", who.name, rel(id)),
                "ok",
                1,
            );
            Ok(json!({ "id": id, "tags": have }))
        }
        "update_note" => {
            let id = note()?;
            let new = edited(app, id, a)?;
            vault::write(app, id, &new.1, Some(&new.0), &src)?;
            Ok(json!({ "id": id, "path": rel(id) }))
        }
        "rename_note" => vault::relocate(app, note()?, None, s("name"), &src),
        "move_note" => vault::relocate(app, note()?, s("folder"), None, &src),
        "remove_connection" => {
            let (x, y) = (
                path_str(&vault::path_of(app, vault::find(app, &a["source"])?)?),
                path_str(&vault::path_of(app, vault::find(app, &a["target"])?)?),
            );
            let n = app
                .db
                .w()
                .execute(
                    "DELETE FROM edges WHERE a=?1 AND b=?2 OR a=?2 AND b=?1",
                    [&x, &y],
                )
                .ctx("db")?;
            graph::refresh(app, None, &src)?;
            if n == 0 {
                Err("There is no added relationship between these documents. Links written in a document are removed by editing it.".into())
            } else {
                Ok(json!({ "removed": n }))
            }
        }
        "organize_notes" => {
            backup::create(app, false).ctx("Reorganizing starts with a backup, and that failed")?;
            let (mut ok, mut bad) = (0, vec![]);
            for m in a["moves"].as_array().into_iter().flatten() {
                match vault::find(app, &m["note"])
                    .and_then(|i| vault::relocate(app, i, m["folder"].as_str(), None, &src))
                {
                    Ok(_) => ok += 1,
                    Err(e) => bad.push(format!("{}: {e}", m["note"].as_str().unwrap_or(""))),
                }
            }
            Ok(json!({ "moved": ok, "problems": bad }))
        }
        "delete_note" => match note()? {
            id if id > 0 => vault::delete(app, id, &src),
            _ => Err("Only single documents can be deleted, not folders".into()),
        },
        _ => Err(format!("There is no tool called {name}")),
    }
}

/// The current hash and the new text an `update_note` call would produce.
pub fn edited(app: &App, id: i64, a: &Value) -> Res<(String, String)> {
    let f = vault::read(app, id)?;
    let cur = f["text"]
        .as_str()
        .ok_or("Only text documents can be edited")?;
    let new = match (
        a["content"].as_str(),
        a["find"].as_str(),
        a["append"].as_str(),
    ) {
        (Some(c), ..) => c.to_string(),
        (_, Some(f), _) => match cur.matches(f).count() {
            1 => cur.replacen(f, a["replace"].as_str().unwrap_or(""), 1),
            0 => return Err("The passage in `find` does not occur in this document".into()),
            n => {
                return Err(format!(
                    "The passage in `find` occurs {n} times. Include more of the text around it."
                ))
            }
        },
        (.., Some(x)) => format!("{}\n{x}\n", cur.trim_end_matches('\n')),
        _ => return Err("Give `content`, `find` and `replace`, or `append`".into()),
    };
    Ok((f["hash"].as_str().unwrap_or("").into(), new))
}
