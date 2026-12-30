//! The one list of everything the interface can ask for.
use crate::{
    ai::{agents, chat, mcp_client, providers, skills, tools},
    backup, config,
    db::rows,
    dev, graph, groups, index, insight, layout, search, secrets, store,
    util::*,
    vault, App,
};
use base64::Engine;
use rusqlite::params;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn call(app: &Arc<App>, cmd: &str, a: &Value) -> Res<Value> {
    let id = || a["id"].as_i64().ok_or_else(|| "Which item?".to_string());
    let s = |k: &str| a[k].as_str().ok_or_else(|| format!("“{k}” is missing"));
    let q = |sql: &str, p: &[&dyn rusqlite::ToSql]| rows(&app.db.r(), sql, p).map(|v| json!(v));
    let exec =
        |sql: &str, p: &[&dyn rusqlite::ToSql]| app.db.w().execute(sql, p).ctx("Could not save");
    let dir = || s("dir").map(PathBuf::from);
    Ok(match cmd {
        // ---- app
        "app.state" => {
            let c = app.cfg.read();
            json!({ "ready": c.ready, "version": env!("CARGO_PKG_VERSION"), "home": c.home, "paths": c.paths, "settings": c.settings, "platform": std::env::consts::OS, "sep": std::path::MAIN_SEPARATOR_STR, "secretStore": secrets::STORE, "tasks": app.tasks(), "kinds": graph::KINDS, "edges": graph::EDGES, "styles": layout::STYLES.as_slice() })
        }
        "app.setup" => {
            let v = PathBuf::from(s("vault")?);
            if !v.is_absolute() || v.parent().is_none() {
                return Err("Choose a folder for your vault".into());
            }
            std::fs::create_dir_all(&v).ctx("Could not create the vault")?;
            // One spelling everywhere: "e:/vault\" would not match the documents stored under "E:\vault".
            let v = v.canonicalize().map(vault::strip_unc).ctx("Could not open the vault")?;
            {
                let mut c = app.cfg.write();
                let old = c.paths.clone();
                c.paths = config::Paths { database: old.database, index: old.index, cache: old.cache, ..config::Paths::defaults(&v, &c.home) };
            }
            let r = vault::add_root(app, &v, "vault", true)?;
            {
                let mut c = app.cfg.write();
                c.ready = true;
                c.save()?;
            }
            app.rewatch();
            index::scan(app, r, "import", false)?.json()
        }
        "settings.set" => {
            let mut c = app.cfg.write();
            config::merge(&mut c.settings, &a["patch"]);
            c.save()?;
            let v = c.settings.clone();
            drop(c);
            app.emit("settings", v.clone());
            v
        }
        "settings.reset" => {
            let k = s("section")?;
            let d = config::default_settings();
            let mut c = app.cfg.write();
            c.settings[k] = d[k].clone();
            c.save()?;
            let v = c.settings.clone();
            drop(c);
            app.emit("settings", v.clone());
            v
        }
        "secret.set" => {
            secrets::set(&app.cfg.read().home, s("name")?, s("value")?.trim())?;
            json!({ "set": !s("value")?.trim().is_empty() })
        }
        "secret.has" => {
            let h = app.cfg.read().home.clone();
            json!(a["names"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).map(|n| (n.to_string(), json!(secrets::get(&h, n).is_some_and(|k| !k.is_empty())))).collect::<serde_json::Map<_, _>>())
        }
        "diagnostics" => diagnostics(app)?,
        "tasks" => json!(app.tasks()),

        // ---- graph
        "graph.get" => graph::full_json(&app.graph.read()),
        "graph.layout" => {
            let g = app.graph.read();
            let (st, flat) = (a["style"].as_str().unwrap_or("brain"), a["flat"].as_bool().unwrap_or(false));
            let folds = a["folds"].as_f64().unwrap_or(1.0).clamp(0.1, 4.0) as f32;
            let ids: Vec<i64> = g.nodes.iter().map(|n| n.id).collect();
            let p = layout_cached(app, &g, st, flat, folds);
            let b: Vec<u8> = p.iter().flat_map(|x| x.to_le_bytes()).collect();
            let e = |b: Vec<u8>| base64::engine::general_purpose::STANDARD.encode(b);
            // Four numbers per speck: where it is and which document it belongs to.
            let at: Vec<[f32; 3]> = p.as_chunks::<3>().0.to_vec();
            let fine: Vec<u8> = layout::specks(&g, st, flat, folds, &at).iter().flat_map(|(q, i)| [q[0], q[1], q[2], *i as f32]).flat_map(|x| x.to_le_bytes()).collect();
            json!({ "v": g.version, "ids": ids, "pos": e(b), "specks": e(fine), "cord": layout::cord(&g, st, flat).concat() })
        }
        "graph.recluster" => {
            graph::refresh(app, Some(true), "user")?;
            json!({})
        }
        "graph.rebalance" => {
            let mut g = app.graph.write();
            layout::assign_slots(&mut g, true);
            graph::save_places(app, &g)?;
            json!({})
        }
        "cluster.rename" => {
            exec("INSERT INTO clusters(id,label,custom,created) VALUES(?1,?2,1,?3) ON CONFLICT(id) DO UPDATE SET label=excluded.label,custom=1", &[&id()?, &s("label")?.trim(), &now()])?;
            graph::refresh(app, Some(true), "user")?;
            json!({})
        }
        "node.card" => insight::card(app, id()?)?,
        "node.relations" => insight::relations(app, id()?)?,
        "node.color" => {
            exec(if id()? > 0 { "UPDATE files SET color=?2 WHERE id=?1" } else { "UPDATE folders SET color=?2 WHERE id=-?1" }, &[&id()?, &a["color"].as_str()])?;
            graph::refresh(app, None, "user")?;
            json!({})
        }
        "node.favorite" => {
            exec("UPDATE files SET favorite=?2 WHERE id=?1", &[&id()?, &a["on"].as_bool().unwrap_or(true)])?;
            graph::refresh(app, None, "user")?;
            json!({})
        }
        "node.tags" => vault::set_tags(app, id()?, &a["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect::<Vec<_>>())?,
        "edge.add" => insight::connect(app, a["a"].as_i64().ok_or("a")?, a["b"].as_i64().ok_or("b")?, "user", a["rel"].as_str().unwrap_or(""), a["note"].as_str().unwrap_or(""), None, None, "approved", "user")?,
        "edge.remove" => insight::disconnect(app, id()?)?,
        "edge.review" => insight::review_edge(app, id()?, s("status")?, a["rel"].as_str(), a["note"].as_str())?,
        "edge.suggestions" => json!(insight::suggestions(app, a["status"].as_str().unwrap_or("pending"))?),
        "snapshot.list" => q("SELECT id,name,kind,ts,data AS data_json FROM snapshots ORDER BY id DESC", &[])?,
        "snapshot.save" => {
            exec("INSERT INTO snapshots(name,kind,ts,data) VALUES(?1,?2,?3,?4)", &[&s("name")?.trim(), &a["kind"].as_str().unwrap_or("view"), &now(), &a["data"].to_string()])?;
            json!({})
        }
        "snapshot.remove" => {
            exec("DELETE FROM snapshots WHERE id=?1", &[&id()?])?;
            json!({})
        }

        // ---- documents
        "file.read" => vault::read(app, id()?)?,
        "file.write" => vault::write(app, id()?, s("text")?, a["base"].as_str(), "user")?,
        "file.create" => vault::create(app, a, "user")?,
        "file.move" => vault::relocate(app, id()?, a["dir"].as_str(), a["name"].as_str(), "user")?,
        "file.delete" => {
            for i in a["ids"].as_array().cloned().unwrap_or_else(|| vec![a["id"].clone()]) {
                vault::delete(app, i.as_i64().ok_or("Which document?")?, "user")?;
            }
            json!({})
        }
        "file.versions" => json!(vault::versions(app, id()?)?),
        "file.version" => vault::version_text(app, id()?)?,
        "file.restore" => vault::restore(app, id()?)?,
        "file.deleted" => json!(vault::deleted(app)?),
        "file.find" => json!({ "id": vault::find(app, &a["key"])? }),
        "file.attach" => vault::attach(app, s("name")?, s("data")?)?,
        "file.reveal" => {
            let p = vault::path_of(app, id()?)?;
            if cfg!(windows) { command("explorer").arg(format!("/select,{}", p.display())).spawn() } else { command("xdg-open").arg(p.parent().unwrap_or(&p)).spawn() }.ctx("Could not open the folder")?;
            json!({})
        }
        "file.open" => {
            let p = vault::path_of(app, id()?)?;
            if cfg!(windows) { command("explorer").arg(&p).spawn() } else { command("xdg-open").arg(&p).spawn() }.ctx("Could not open the file")?;
            json!({})
        }
        "path.open" => {
            let p = PathBuf::from(s("path")?);
            if !p.is_dir() {
                return Err("That folder does not exist yet".into());
            }
            if cfg!(windows) { command("explorer").arg(&p).spawn() } else { command("xdg-open").arg(&p).spawn() }.ctx("Could not open the folder")?;
            json!({})
        }
        "library" => {
            let sort = match a["sort"].as_str() { Some("name") => "name COLLATE NOCASE", Some("size") => "size DESC", Some("kind") => "kind,name COLLATE NOCASE", Some("created") => "created DESC", _ => "modified DESC" };
            q(&format!("SELECT f.id,f.name,f.rel,f.kind,f.ext,f.size,f.created,f.modified,f.favorite,f.status,f.cluster,-(SELECT id FROM folders d WHERE d.path=substr(f.path,1,length(f.path)-length(f.name)-1)) AS folder FROM files f ORDER BY {sort} LIMIT 200000"), &[])?
        }
        "overview" => insight::overview(app)?,
        "search" => search::search(app, a)?,
        "search.forget" => {
            exec("DELETE FROM searches", &[])?;
            json!({})
        }

        // ---- import and folders
        "import.preview" => vault::preview(app, &paths(a))?,
        "import.run" => vault::import(app, a)?,
        "import.web" => vault::save_web(app, s("url")?)?,
        "root.scan" => match a["id"].as_i64() {
            Some(i) => index::scan(app, i, "user", a["force"].as_bool().unwrap_or(false))?.json(),
            None => {
                let mut out = vec![];
                for (i, ..) in index::roots(app)? {
                    out.push(index::scan(app, i, "user", false).map(|r| r.json()).unwrap_or_else(|e| json!({ "error": e })));
                }
                json!(out)
            }
        },
        "root.watch" => {
            exec("UPDATE roots SET watch=?2 WHERE id=?1", &[&id()?, &a["on"].as_bool().unwrap_or(true)])?;
            app.rewatch();
            json!({})
        }
        "root.disconnect" => {
            let i = id()?;
            let k: String = app.db.r().query_row("SELECT kind FROM roots WHERE id=?1", [i], |r| r.get(0)).ctx("This folder is not connected")?;
            if k == "vault" {
                return Err("The vault itself cannot be disconnected. Move it in Settings, under Storage.".into());
            }
            let gone: Vec<i64> = rows(&app.db.r(), "SELECT id FROM files WHERE root=?1", [i])?.iter().filter_map(|r| r["id"].as_i64()).collect();
            app.db.tx(|t| {
                gone.iter().try_for_each(|g| index::forget(t, *g))?;
                t.execute("DELETE FROM roots WHERE id=?1", [i]).ctx("db").map(drop)
            })?;
            gone.iter().for_each(|g| app.terms.write().remove(*g));
            app.rewatch();
            graph::refresh(app, None, "user")?;
            json!({ "documents": gone.len() })
        }
        "index.rebuild" => index::rebuild(app)?,

        // ---- groups and insight
        "groups" => json!(groups::list(app)?),
        "group.save" => groups::save(app, a, "user")?,
        "group.remove" => groups::remove(app, id()?)?,
        "group.order" => {
            app.db.tx(|t| a["ids"].as_array().into_iter().flatten().enumerate().try_for_each(|(n, i)| t.execute("UPDATE groups SET sort=?2 WHERE id=?1", params![i.as_i64(), n as i64]).ctx("db").map(drop)))?;
            app.emit("groups", json!({}));
            json!({})
        }
        "duplicates" => insight::duplicates(app)?,
        "gaps" => insight::gaps(app)?,
        "activity" => json!(insight::activity(app, a)?),
        "activity.clear" => {
            exec("UPDATE events SET hidden=1", &[])?;
            json!({})
        }
        "timeline" => insight::timeline(app, a)?,

        // ---- storage
        "storage" => store::info(app)?,
        "storage.move" => store::relocate(app, s("key")?, s("path")?, a["cleanup"].as_bool().unwrap_or(false))?,
        "cache.clear" => {
            let c = app.cfg.read().paths.cache.join("layouts");
            if c.exists() {
                std::fs::remove_dir_all(&c).ctx("Could not clear the cache")?;
            }
            json!({})
        }
        "backup.run" => backup::create(app, false)?,
        "backup.list" => json!(backup::list(app)?),
        "backup.verify" => backup::verify(Path::new(s("path")?))?,
        "backup.restore" => backup::restore(app, Path::new(s("path")?), a["dest"].as_str().map(Path::new), a["data"].as_bool().unwrap_or(false))?,
        "export" => backup::export(app, a)?,

        // ---- AI
        "ai.status" => {
            let mut v = json!({});
            let h = app.cfg.read().home.clone();
            for p in chat::PROVIDERS {
                v[p] = json!({ "shares": chat::shares_vault(app, p), "key": secrets::get(&h, &format!("ai.{p}")).is_some_and(|k| !k.is_empty()) });
            }
            v["claude-code"]["program"] = agents::status(app, "claude");
            v["codex"]["program"] = agents::status(app, "codex");
            v["running"] = json!(app.ai.running.lock().keys().collect::<Vec<_>>());
            v["approvals"] = json!(app.ai.approvals.lock().values().map(|x| x.0.clone()).collect::<Vec<_>>());
            v
        }
        "ai.models" => json!(providers::models(&providers::load(app, s("provider")?)?)?),
        "ai.test" => {
            let p = s("provider")?;
            let t0 = std::time::Instant::now();
            if p == "claude-code" || p == "codex" {
                let st = agents::status(app, if p == "codex" { "codex" } else { "claude" });
                if st["installed"] != true {
                    return Err(format!("“{}” was not found on this computer", st["command"].as_str().unwrap_or("")));
                }
                json!({ "ok": true, "text": format!("Found version {}. Signing in is checked with your first message.", st["version"].as_str().unwrap_or("")), "ms": t0.elapsed().as_millis() as u64 })
            } else {
                let m = providers::models(&providers::load(app, p)?)?;
                json!({ "ok": true, "text": format!("Connected. {} models available.", m.len()), "ms": t0.elapsed().as_millis() as u64 })
            }
        }
        "ai.view" => {
            *app.ai.view.lock() = a.clone();
            json!({})
        }
        "ai.log" => q("SELECT id,ts,client,tool,target,kind,ok,detail,ms FROM ai_log ORDER BY id DESC LIMIT ?1", &[&a["limit"].as_i64().unwrap_or(300)])?,
        "ai.log.clear" => {
            exec("DELETE FROM ai_log", &[])?;
            json!({})
        }
        "ai.answer" => app.answer(s("id")?, a.clone())?,
        "chat.list" => json!(chat::list(app, a)?),
        "chat.get" => chat::get(app, id()?)?,
        "chat.save" => chat::save(app, a)?,
        "chat.remove" => chat::remove(app, id()?)?,
        "chat.send" => chat::send(app, a)?,
        "chat.stop" => {
            chat::stop(app, id()?);
            json!({})
        }
        "project.list" => q("SELECT id,name,instructions,dir,color,context AS context_json,created,(SELECT count(*) FROM conversations c WHERE c.project=p.id) AS chats FROM projects p ORDER BY name COLLATE NOCASE", &[])?,
        "project.save" => {
            let n = s("name")?.trim().to_string();
            if n.is_empty() {
                return Err("Give the project a name".into());
            }
            let i = match a["id"].as_i64() {
                Some(i) => i,
                None => {
                    let w = app.db.w();
                    w.execute("INSERT INTO projects(name,created) VALUES(?1,?2)", params![n, now()]).ctx("db")?;
                    w.last_insert_rowid()
                }
            };
            exec("UPDATE projects SET name=?2,instructions=COALESCE(?3,instructions),dir=?4,color=COALESCE(?5,color),context=COALESCE(?6,context) WHERE id=?1", &[&i, &n, &a["instructions"].as_str(), &a["dir"].as_str(), &a["color"].as_str(), &a["context"].is_array().then(|| a["context"].to_string())])?;
            app.emit("conversations", json!({}));
            json!({ "id": i })
        }
        "project.remove" => {
            exec("DELETE FROM projects WHERE id=?1", &[&id()?])?;
            app.emit("conversations", json!({}));
            json!({})
        }
        "proposals" => q("SELECT id,ts,client,tool,args AS args_json,reason,status,result FROM proposals WHERE ?1='all' OR status=?1 ORDER BY id DESC LIMIT 300", &[&a["status"].as_str().unwrap_or("pending")])?,
        "proposal.preview" => {
            let p = rows(&app.db.r(), "SELECT tool,args AS args_json FROM proposals WHERE id=?1", [id()?])?.pop().ok_or("This proposal no longer exists")?;
            chat::preview(app, p["tool"].as_str().unwrap_or(""), &p["args"])
        }
        "proposal.decide" => tools::decide(app, id()?, a["yes"].as_bool().unwrap_or(false))?,
        "client.save" => {
            let i = a["id"].as_str().map(String::from).unwrap_or_else(|| rand_id(5));
            let mut c = app.cfg.write();
            let list = c.settings.pointer_mut("/ai/clients").and_then(|x| x.as_array_mut()).ok_or("settings")?;
            let mut x = json!({ "id": i, "name": "AI client", "enabled": true, "level": 1, "delete": false });
            if let Some(o) = list.iter().position(|x| x["id"] == i) {
                x = list.remove(o);
            }
            config::merge(&mut x, a);
            x["id"] = json!(i);
            list.push(x);
            c.save()?;
            let (home, v) = (c.home.clone(), c.settings.clone());
            drop(c);
            let mut tok = secrets::get(&home, &format!("client.{i}"));
            if tok.is_none() || a["newToken"] == true {
                tok = Some(rand_id(24));
                secrets::set(&home, &format!("client.{i}"), tok.as_ref().unwrap())?;
            }
            app.emit("settings", v);
            json!({ "id": i })
        }
        "client.remove" => {
            let i = s("id")?;
            let mut c = app.cfg.write();
            if let Some(l) = c.settings.pointer_mut("/ai/clients").and_then(|x| x.as_array_mut()) {
                l.retain(|x| x["id"] != i);
            }
            c.save()?;
            let v = c.settings.clone();
            secrets::set(&c.home, &format!("client.{i}"), "")?;
            drop(c);
            app.emit("settings", v);
            json!({})
        }
        // Ready-made configuration for external programs, with this computer's real paths.
        "client.snippets" => {
            let i = s("id")?;
            let c = app.cfg.read();
            let cli = path_str(&agents::cli_path());
            let port = app.http.lock().as_ref().map(|x| x.port).unwrap_or(0);
            let tok = if a["reveal"] == true { secrets::get(&c.home, &format!("client.{i}")).unwrap_or_default() } else { "YOUR_TOKEN".into() };
            json!({ "cli": cli, "found": Path::new(&cli).exists(), "port": port, "http": c.s("/mcp/http"),
                "claude": format!("claude mcp add neuralis --scope user -- \"{cli}\" mcp --client {i}"),
                "codex": format!("[mcp_servers.neuralis]\ncommand = {}\nargs = [\"mcp\", \"--client\", \"{i}\"]", json!(cli)),
                "json": serde_json::to_string_pretty(&json!({ "mcpServers": { "neuralis": { "command": cli, "args": ["mcp", "--client", i] } } })).unwrap_or_default(),
                "url": format!("http://127.0.0.1:{port}/mcp"), "header": format!("Authorization: Bearer {tok}") })
        }
        "mcp.status" => mcp_client::status(app),
        "mcp.connect" => mcp_client::connect(app, s("id")?)?,
        "mcp.disconnect" => {
            app.ai.mcp.lock().remove(s("id")?);
            app.emit("mcp", json!({}));
            json!({})
        }
        "mcp.call" => {
            let c = app.ai.mcp.lock().get(s("id")?).cloned().ok_or("This integration is not connected")?;
            let t0 = std::time::Instant::now();
            let r = c.tool(s("tool")?, &a["args"]);
            tools::log(app, "You", s("tool")?, s("id")?, "tool", r.as_ref().is_ok_and(|x| !x.1), "", t0.elapsed().as_millis() as i64);
            let (t, bad) = r?;
            json!({ "text": t, "error": bad })
        }
        "skill.list" => json!(skills::list(app)),
        "skill.save" => skills::save(app, s("name")?, s("description")?, s("body")?)?,
        "skill.install" => skills::install(app, s("path")?)?,
        "skill.remove" => skills::remove(app, s("name")?)?,

        // ---- developer workspace
        "term.open" => dev::term_open(app, a)?,
        "term.list" => dev::term_list(app),
        "term.write" => dev::term_write(app, a["id"].as_u64().unwrap_or(0), s("data")?)?,
        "term.resize" => dev::term_resize(app, a["id"].as_u64().unwrap_or(0), a["rows"].as_u64().unwrap_or(24) as u16, a["cols"].as_u64().unwrap_or(80) as u16)?,
        "term.close" => dev::term_close(app, a["id"].as_u64().unwrap_or(0))?,
        "dev.tree" => dev::tree(&dir()?, a["path"].as_str().unwrap_or(""))?,
        "dev.read" => dev::read(&dir()?, s("path")?)?,
        "dev.write" => dev::write(app, &dir()?, s("path")?, s("text")?, a["base"].as_str(), "user")?,
        "git.status" => dev::git_status(&dir()?)?,
        "git.diff" => dev::git_diff(&dir()?, a["file"].as_str(), a["staged"].as_bool().unwrap_or(false), a["commit"].as_str())?,
        "git.act" => dev::git_act(&dir()?, a)?,
        _ => return Err(format!("Unknown command {cmd}")),
    })
}
fn paths(a: &Value) -> Vec<PathBuf> {
    a["paths"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .map(PathBuf::from)
        .collect()
}

/// Force layouts take seconds on large vaults, so they are kept in the cache folder, keyed by the exact graph.
fn layout_cached(app: &App, g: &graph::Graph, style: &str, flat: bool, folds: f32) -> Vec<f32> {
    let flatten = |p: Vec<[f32; 3]>| p.into_iter().flatten().collect::<Vec<f32>>();
    if style != "force" {
        return flatten(layout::compute(g, style, flat, folds));
    }
    let mut h = Vec::with_capacity(g.edges.len() * 17);
    g.nodes.iter().for_each(|n| h.extend(n.id.to_le_bytes()));
    g.edges.iter().for_each(|e| {
        h.extend(e.a.to_le_bytes());
        h.extend(e.b.to_le_bytes());
        h.push(e.kind);
    });
    let dir = app.cfg.read().paths.cache.join("layouts");
    let f = dir.join(format!(
        "{}-{}.bin",
        hash_bytes(&h),
        if flat { "2d" } else { "3d" }
    ));
    if let Some(b) = std::fs::read(&f)
        .ok()
        .filter(|b| b.len() == g.nodes.len() * 12)
    {
        return b
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
    }
    let p = flatten(layout::compute(g, style, flat, folds));
    let old: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    if old.len() > 12 {
        old.iter().for_each(|p| drop(std::fs::remove_file(p)));
    }
    let _ = atomic_write(
        &f,
        &p.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(),
    ); // a missing cache only costs time
    p
}

fn diagnostics(app: &App) -> Res<Value> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let pid = Pid::from_u32(std::process::id());
    let mut s = System::new();
    let k = ProcessRefreshKind::nothing().with_cpu().with_memory();
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, k);
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    s.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, k);
    s.refresh_memory();
    let (cpu, mem) = s
        .process(pid)
        .map(|p| (p.cpu_usage(), p.memory()))
        .unwrap_or_default();
    let t = std::time::Instant::now();
    let files: i64 = app
        .db
        .r()
        .query_row("SELECT count(*) FROM files", [], |r| r.get(0))
        .ctx("db")?;
    let simple = t.elapsed().as_micros() as f64 / 1000.0;
    let t = std::time::Instant::now();
    let _ = rows(
        &app.db.r(),
        "SELECT rowid FROM idx.fts WHERE fts MATCH 'the*' ORDER BY rank LIMIT 20",
        [],
    )?;
    let full = t.elapsed().as_micros() as f64 / 1000.0;
    let g = app.graph.read();
    Ok(
        json!({ "cpu": cpu, "cores": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1), "memory": mem, "memoryTotal": s.total_memory(), "files": files, "nodes": g.nodes.len(), "edges": g.edges.len(), "clusters": g.clusters.len(), "dbMs": simple, "searchMs": full, "db": app.db.check()?, "terms": app.terms.read().words.len(), "errors": rows(&app.db.r(), "SELECT name,path,error FROM files WHERE status='error' ORDER BY indexed DESC LIMIT 100", [])?, "uptime": now() - app.started, "tasks": app.tasks().iter().filter(|t| t["status"] == "running").count() }),
    )
}
