//! Coding agents. These drive the real, installed `claude` and `codex` programs; signing in stays with those programs.
use super::chat::{self, Context};
use super::tools;
use crate::{util::*, App};
use parking_lot::Mutex;
use rusqlite::params;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub struct Agent {
    child: Mutex<Child>,
    input: Mutex<Option<ChildStdin>>,
    lines: Mutex<mpsc::Receiver<String>>,
    errors: Arc<Mutex<Vec<String>>>,
}
impl Agent {
    fn start(mut c: Command, name: &str) -> Res<Agent> {
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => format!("{name} was not found on this computer. Install it, or set its location in Settings, under AI providers."),
            _ => format!("Could not start {name}: {e}"),
        })?;
        let (tx, rx) = mpsc::channel();
        let out = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            let mut r = BufReader::new(out);
            let mut b = vec![];
            while r.read_until(b'\n', &mut b).is_ok_and(|n| n > 0) {
                if tx
                    .send(String::from_utf8_lossy(&b).trim().to_string())
                    .is_err()
                {
                    break;
                }
                b.clear();
            }
        });
        let errors: Arc<Mutex<Vec<String>>> = Default::default();
        let (e, err) = (errors.clone(), child.stderr.take().unwrap());
        std::thread::spawn(move || {
            for l in BufReader::new(err)
                .lines()
                .map_while(Result::ok)
                .filter(|l| !l.trim().is_empty())
            {
                let mut e = e.lock();
                if e.len() > 60 {
                    e.remove(0);
                }
                e.push(l);
            }
        });
        let input = child.stdin.take().unwrap();
        Ok(Agent {
            child: Mutex::new(child),
            input: Mutex::new(Some(input)),
            lines: Mutex::new(rx),
            errors,
        })
    }
    fn send(&self, v: &Value) -> Res<()> {
        let mut i = self.input.lock();
        let i = i.as_mut().ok_or("The agent no longer accepts input")?;
        i.write_all(format!("{v}\n").as_bytes())
            .and_then(|_| i.flush())
            .map_err(|_| self.why("The agent ended"))
    }
    fn alive(&self) -> bool {
        matches!(self.child.lock().try_wait(), Ok(None))
    }
    fn why(&self, what: &str) -> String {
        std::thread::sleep(Duration::from_millis(80)); // let the last error lines arrive
        let e = self.errors.lock();
        if e.is_empty() {
            what.into()
        } else {
            format!(
                "{what}: {}",
                clip(
                    &e.iter()
                        .rev()
                        .take(4)
                        .rev()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" "),
                    600
                )
            )
        }
    }
}
impl Drop for Agent {
    fn drop(&mut self) {
        let mut c = self.child.lock();
        #[cfg(windows)]
        {
            // `claude.cmd` starts a child of its own, so the whole tree is ended.
            let _ = command("taskkill")
                .args(["/T", "/F", "/PID", &c.id().to_string()])
                .output();
        }
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// The command line tool that ships next to the app; agents start it to reach the vault.
pub fn cli_path() -> PathBuf {
    let me = std::env::current_exe().unwrap_or_default();
    let n = if cfg!(windows) {
        "neuralis-cli.exe"
    } else {
        "neuralis-cli"
    };
    let beside = me.with_file_name(n);
    if beside.exists() {
        beside
    } else {
        std::env::var_os("NEURALIS_CLI")
            .map(PathBuf::from)
            .unwrap_or(beside)
    }
}

pub fn find(app: &App, which: &str) -> (Option<PathBuf>, String) {
    let cmd = app
        .cfg
        .read()
        .s(&format!(
            "/ai/providers/{}/command",
            if which == "codex" {
                "codex"
            } else {
                "claude-code"
            }
        ))
        .as_str()
        .filter(|c| !c.is_empty())
        .unwrap_or(if which == "codex" { "codex" } else { "claude" })
        .to_string();
    (find_program(&cmd), cmd)
}
pub fn status(app: &App, which: &str) -> Value {
    let (p, cmd) = find(app, which);
    let Some(p) = p else {
        return json!({ "installed": false, "command": cmd });
    };
    let v = command(&path_str(&p))
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    json!({ "installed": v.is_some(), "path": p, "version": v, "command": cmd })
}

/// Collects blocks into one saved message at a time.
struct Writer<'a> {
    app: &'a App,
    conv: i64,
    id: Option<i64>,
    blocks: Vec<Value>,
    meta: Value,
}
impl Writer<'_> {
    fn open(&mut self) -> Res<i64> {
        if self.id.is_none() {
            self.id = Some(chat::insert(
                self.app,
                self.conv,
                "assistant",
                &self.blocks,
                &self.meta,
            )?);
        }
        Ok(self.id.unwrap())
    }
    fn delta(&mut self, k: &str, t: &str) -> Res<()> {
        let id = self.open()?;
        chat::delta(self.app, self.conv, id, k, t);
        Ok(())
    }
    fn block(&mut self, b: Value) -> Res<()> {
        let id = self.open()?;
        self.blocks.push(b);
        chat::update(self.app, self.conv, id, &self.blocks, &self.meta)
    }
    fn results(&mut self, r: Vec<Value>) -> Res<()> {
        chat::insert(self.app, self.conv, "user", &r, &json!({ "auto": true }))?;
        self.next();
        Ok(())
    }
    fn next(&mut self) {
        self.id = None;
        self.blocks.clear();
        if let Some(m) = self.meta.as_object_mut() {
            m.shift_remove("sources");
        }
    }
    fn end(&mut self, extra: Value) -> Res<()> {
        crate::config::merge(&mut self.meta, &extra);
        match self.id {
            Some(id) => chat::update(self.app, self.conv, id, &self.blocks, &self.meta),
            None => {
                // The last message already closed; its numbers still belong to the turn.
                let last: Option<i64> = self.app.db.r().query_row("SELECT max(id) FROM messages WHERE conv=?1 AND role='assistant' AND dropped=0", [self.conv], |r| r.get(0)).ok();
                if let Some(id) = last {
                    self.app
                        .db
                        .w()
                        .execute(
                            "UPDATE messages SET meta=json_patch(meta,?2) WHERE id=?1",
                            params![id, extra.to_string()],
                        )
                        .ctx("db")?;
                }
                Ok(())
            }
        }
    }
}

/// The file an agent's tool call is about to touch.
fn touched(tool: &str, i: &Value) -> Option<(String, &'static str)> {
    let p = i["file_path"]
        .as_str()
        .or(i["notebook_path"].as_str())
        .or(i["path"].as_str())
        .map(String::from);
    match tool {
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => p.map(|p| (p, "write")),
        "Read" => p.map(|p| (p, "read")),
        "Bash" | "PowerShell" => i["command"].as_str().map(|c| (c.to_string(), "command")),
        _ => Some((clip(&i.to_string(), 160), "tool")),
    }
}
/// Keeps what a file held before an agent changes it, so it can be restored from version history.
fn remember(app: &App, p: &str) {
    let Ok(b) = std::fs::read(p) else { return };
    if b.len() < 4 << 20 {
        let h = hash_bytes(&b);
        let _ = app.db.w().execute("INSERT INTO versions(path,ts,hash,source,content) SELECT ?1,?2,?3,'ai:Claude Code',?4 WHERE NOT EXISTS(SELECT 1 FROM versions WHERE path=?1 AND hash=?3)", params![p, now(), h, b]);
    }
}
fn change_preview(tool: &str, i: &Value, dir: &Path) -> Value {
    let p = i["file_path"].as_str().unwrap_or("");
    let full = if Path::new(p).is_absolute() {
        PathBuf::from(p)
    } else {
        dir.join(p)
    };
    let old = std::fs::read_to_string(&full).ok();
    match tool {
        "Write" => json!({ "path": p, "old": old, "new": i["content"] }),
        "Edit" => {
            let (o, n) = (
                i["old_string"].as_str().unwrap_or(""),
                i["new_string"].as_str().unwrap_or(""),
            );
            let new = old.as_ref().map(|t| {
                if i["replace_all"] == true {
                    t.replace(o, n)
                } else {
                    t.replacen(o, n, 1)
                }
            });
            json!({ "path": p, "old": old, "new": new.unwrap_or_else(|| n.into()) })
        }
        _ => Value::Null,
    }
}

fn start_claude(app: &App, c: &Value, ctx: &Context) -> Res<Agent> {
    let conv = c["id"].as_i64().unwrap();
    let (exe, name) = find(app, "claude");
    let exe = exe.ok_or_else(|| format!("Claude Code (“{name}”) was not found. Install it from claude.com/claude-code and sign in once by running “claude” in a terminal."))?;
    let code = c["kind"] == "code";
    let cache = app.cfg.read().paths.cache.clone();
    let dir = match c["dir"].as_str().filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None if code => return Err("Choose a project folder for this session first".into()),
        None => cache.join("chat"), // an empty folder: a plain chat has no files around it
    };
    std::fs::create_dir_all(&dir).ctx("Could not open the project folder")?;
    let mut servers = json!({});
    if chat::shares_vault(app, "claude-code") {
        servers["neuralis"] = json!({ "type": "stdio", "command": cli_path(), "args": ["mcp", "--client", "assistant"], "env": { "NEURALIS_HOME": app.cfg.read().home } });
    }
    let home = app.cfg.read().home.clone();
    for s in app
        .cfg
        .read()
        .s("/ai/mcpServers")
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["enabled"] == true)
    {
        let id = s["id"].as_str().unwrap_or("");
        let secret = crate::secrets::get(&home, &format!("mcp.{id}")).filter(|k| !k.is_empty());
        servers[id] = if s["transport"] == "http" {
            let mut h = s["headers"].as_object().cloned().unwrap_or_default();
            if let Some(k) = secret {
                h.insert("Authorization".into(), json!(format!("Bearer {k}")));
            }
            json!({ "type": "http", "url": s["url"], "headers": h })
        } else {
            let mut e = s["env"].as_object().cloned().unwrap_or_default();
            if let Some(k) = secret {
                e.insert(
                    s["secretEnv"]
                        .as_str()
                        .filter(|x| !x.is_empty())
                        .unwrap_or("API_KEY")
                        .into(),
                    json!(k),
                );
            }
            json!({ "type": "stdio", "command": s["command"], "args": s["args"], "env": e })
        };
    }
    // In a file rather than an argument: arguments are visible to other programs, and this can hold a token.
    let mcp = home.join(format!("session-{conv}.json"));
    atomic_write(
        &mcp,
        json!({ "mcpServers": servers }).to_string().as_bytes(),
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&mcp, std::fs::Permissions::from_mode(0o600));
    }
    let mut cmd = command(&path_str(&exe));
    cmd.current_dir(&dir).args([
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--permission-prompt-tool",
        "stdio",
    ]);
    cmd.arg("--mcp-config")
        .arg(&mcp)
        .args(["--append-system-prompt", &ctx.system]);
    if !code {
        cmd.args(["--tools", "WebSearch,WebFetch", "--strict-mcp-config"]);
    }
    if let Some(m) = c["model"].as_str().filter(|m| !m.is_empty()) {
        cmd.args(["--model", m]);
    }
    if let Some(e) = c["effort"].as_str().filter(|e| !e.is_empty()) {
        cmd.args(["--effort", e]);
    }
    if c["fast"] == 1 {
        cmd.args(["--settings", "{\"fastMode\":true}"]);
    }
    if code {
        cmd.args([
            "--permission-mode",
            match c["mode"].as_str() {
                Some("acceptEdits") => "acceptEdits",
                Some("plan") => "plan",
                _ => "manual",
            },
        ]);
    }
    if let Some(s) = c["session"].as_str().filter(|s| !s.is_empty()) {
        cmd.args(["--resume", s]);
    }
    let a = Agent::start(cmd, "Claude Code");
    let gone = mcp.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20)); // read at start-up only
        let _ = std::fs::remove_file(gone);
    });
    a
}

/// Earlier turns as text, for a session that has no memory of them (after an edit or a provider switch).
fn recap(c: &Value) -> String {
    let m = c["messages"].as_array().unwrap();
    let n = m
        .iter()
        .rposition(|m| m["role"] == "user" && m["meta"]["auto"] != true)
        .unwrap_or(0);
    let t: Vec<String> = m[..n]
        .iter()
        .filter_map(|m| {
            let s: String = m["blocks"]
                .as_array()?
                .iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n");
            (!s.is_empty()).then(|| {
                format!(
                    "{}: {s}",
                    if m["role"] == "user" {
                        "User"
                    } else {
                        "Assistant"
                    }
                )
            })
        })
        .collect();
    if t.is_empty() {
        return String::new();
    }
    let all = t.join("\n\n");
    let keep = all.chars().count().saturating_sub(60_000);
    format!(
        "<earlier_conversation>\n{}\n</earlier_conversation>\n\n",
        all.chars().skip(keep).collect::<String>()
    )
}

pub fn claude(
    app: &Arc<App>,
    c: &Value,
    blocks: &[Value],
    ctx: &Context,
    stop: &Arc<AtomicBool>,
) -> Res<()> {
    let conv = c["id"].as_i64().unwrap();
    let live = app
        .ai
        .agents
        .lock()
        .get(&conv)
        .filter(|a| a.alive())
        .cloned();
    let fresh = live.is_none();
    let agent = match live {
        Some(a) => a,
        None => {
            let a = Arc::new(start_claude(app, c, ctx)?);
            app.ai.agents.lock().insert(conv, a.clone());
            a
        }
    };
    let dir = c["dir"].as_str().map(PathBuf::from).unwrap_or_default();
    let mut content = vec![];
    if fresh && c["session"].as_str().unwrap_or("").is_empty() {
        let r = recap(c);
        if !r.is_empty() {
            content.push(json!({ "type": "text", "text": r }));
        }
    }
    if !ctx.documents.is_empty() {
        content.push(json!({ "type": "text", "text": format!("Passages from my vault that may help:\n{}", ctx.documents) }));
    }
    content.extend(chat::expand(blocks).into_iter().filter(|b| b["text"] != "").map(|b| if b["type"] == "image" { json!({ "type": "image", "source": { "type": "base64", "media_type": b["mime"], "data": b["data"] } }) } else { b }));
    agent.send(&json!({ "type": "user", "message": { "role": "user", "content": content } }))?;

    let mut w = Writer {
        app,
        conv,
        id: None,
        blocks: vec![],
        meta: json!({ "provider": "claude-code", "model": c["model"], "effort": c["effort"], "fast": c["fast"] == 1, "sources": ctx.sources }),
    };
    let lines = agent.lines.lock();
    let mut asked_to_stop: Option<Instant> = None;
    let mut last = Instant::now();
    let timeout = Duration::from_secs(
        app.cfg
            .read()
            .s("/ai/providers/claude-code/timeout")
            .as_u64()
            .unwrap_or(600)
            .max(30),
    );
    loop {
        if stop.load(Ordering::Relaxed) && asked_to_stop.is_none() {
            asked_to_stop = Some(Instant::now());
            let _ = agent.send(&json!({ "type": "control_request", "request_id": rand_id(6), "request": { "subtype": "interrupt" } }));
        }
        if asked_to_stop.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) {
            app.ai.agents.lock().remove(&conv);
            return w.end(json!({ "stop": "stopped" }));
        }
        let l = match lines.recv_timeout(Duration::from_millis(150)) {
            Ok(l) => l,
            Err(mpsc::RecvTimeoutError::Timeout) if last.elapsed() < timeout => continue,
            Err(e) => {
                app.ai.agents.lock().remove(&conv);
                return Err(if matches!(e, mpsc::RecvTimeoutError::Timeout) {
                    format!("Claude Code was silent for {} seconds", timeout.as_secs())
                } else {
                    agent.why("Claude Code ended")
                });
            }
        };
        last = Instant::now();
        let Ok(v) = serde_json::from_str::<Value>(&l) else {
            continue;
        };
        let sub = !v["parent_tool_use_id"].is_null(); // work of a sub-agent
        match v["type"].as_str().unwrap_or("") {
            "system" if v["subtype"] == "init" => {
                app.db
                    .w()
                    .execute(
                        "UPDATE conversations SET session=?2 WHERE id=?1",
                        params![conv, v["session_id"].as_str()],
                    )
                    .ctx("db")?;
                w.meta["model"] = v["model"].clone();
                app.emit("chat", json!({ "conv": conv, "type": "session", "model": v["model"], "mcp": v["mcp_servers"], "tools": v["tools"].as_array().map(|t| t.len()), "cwd": v["cwd"] }));
            }
            "stream_event" if !sub => {
                let e = &v["event"];
                match (e["type"].as_str(), e["delta"]["type"].as_str()) {
                    (Some("content_block_delta"), Some("text_delta")) => {
                        w.delta("text", e["delta"]["text"].as_str().unwrap_or(""))?
                    }
                    (Some("content_block_delta"), Some("thinking_delta")) => {
                        w.delta("thinking", e["delta"]["thinking"].as_str().unwrap_or(""))?
                    }
                    (Some("content_block_start"), _)
                        if e["content_block"]["type"] == "tool_use" =>
                    {
                        w.delta("tool", e["content_block"]["name"].as_str().unwrap_or(""))?
                    }
                    _ => {}
                }
            }
            "assistant" => {
                for b in v["message"]["content"].as_array().into_iter().flatten() {
                    match b["type"].as_str() {
                        Some("text") if !sub => {
                            w.block(json!({ "type": "text", "text": b["text"] }))?
                        }
                        Some("thinking")
                            if !sub && b["thinking"].as_str().is_some_and(|t| !t.is_empty()) =>
                        {
                            w.block(json!({ "type": "thinking", "text": b["thinking"] }))?
                        }
                        Some("tool_use") => {
                            let n = b["name"].as_str().unwrap_or("");
                            if let Some((t, k)) = touched(n, &b["input"]) {
                                if k == "write" {
                                    remember(app, &t);
                                }
                                if !n.starts_with("mcp__neuralis") {
                                    tools::log(app, "Claude Code", n, &t, k, true, "", 0);
                                }
                            }
                            w.block(json!({ "type": "tool_use", "id": b["id"], "name": n, "input": b["input"], "sub": sub }))?;
                        }
                        _ => {}
                    }
                }
            }
            "user" => {
                let r: Vec<Value> = v["message"]["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_result").map(|b| {
                    let t = b["content"].as_str().map(String::from).unwrap_or_else(|| b["content"].as_array().into_iter().flatten().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"));
                    json!({ "type": "tool_result", "tool_use_id": b["tool_use_id"], "content": clip(&t, 60_000), "is_error": b["is_error"].as_bool().unwrap_or(false) })
                }).collect();
                if !r.is_empty() {
                    w.results(r)?;
                }
            }
            "control_request" => {
                let (r, rid) = (v["request"].clone(), v["request_id"].clone());
                let reply = |x: Value| {
                    agent.send(&json!({ "type": "control_response", "response": { "subtype": "success", "request_id": rid, "response": x } }))
                };
                if r["subtype"] != "can_use_tool" {
                    agent.send(&json!({ "type": "control_response", "response": { "subtype": "error", "request_id": rid, "error": "Not supported by Neuralis" } }))?;
                    continue;
                }
                let n = r["tool_name"].as_str().unwrap_or("").to_string();
                let vault_tool = n
                    .strip_prefix("mcp__neuralis__")
                    .and_then(|t| tools::all().into_iter().find(|x| x.name == t));
                // Vault tools carry their own permission; reading is already covered by sharing the vault with this provider.
                let free = vault_tool.as_ref().is_some_and(|t| {
                    t.need == tools::Need::Read
                        || t.name == "suggest_connection"
                        || !app
                            .cfg
                            .read()
                            .s("/ai/confirmWrites")
                            .as_bool()
                            .unwrap_or(true)
                        || tools::Actor::assistant(app).level < t.need as u8
                });
                if free || app.ai.allowed.lock().contains(&(conv, n.clone())) {
                    reply(json!({ "behavior": "allow", "updatedInput": r["input"] }))?;
                    continue;
                }
                let prev = vault_tool
                    .map(|t| chat::preview(app, t.name, &r["input"]))
                    .unwrap_or_else(|| change_preview(&n, &r["input"], &dir));
                let a = app.ask(conv, stop, json!({ "tool": n, "input": r["input"], "about": r["description"], "reason": r["decision_reason"], "command": matches!(n.as_str(), "Bash" | "PowerShell"), "preview": prev, "question": n == "AskUserQuestion" }));
                last = Instant::now();
                let Some(a) = a else {
                    let _ = reply(
                        json!({ "behavior": "deny", "message": "The user stopped this", "interrupt": true }),
                    );
                    continue;
                };
                if a["always"] == true {
                    app.ai.allowed.lock().insert((conv, n));
                }
                if a["allow"] == true {
                    let input = if a["input"].is_object() {
                        a["input"].clone()
                    } else {
                        r["input"].clone()
                    };
                    reply(json!({ "behavior": "allow", "updatedInput": input }))?;
                } else {
                    reply(
                        json!({ "behavior": "deny", "message": format!("The user declined this. {}", a["reason"].as_str().unwrap_or("")) }),
                    )?;
                }
            }
            "result" => {
                let u = &v["usage"];
                let input: u64 = [
                    "input_tokens",
                    "cache_creation_input_tokens",
                    "cache_read_input_tokens",
                ]
                .iter()
                .filter_map(|k| u[k].as_u64())
                .sum();
                let out = u["output_tokens"].as_u64().unwrap_or(0);
                // The program reports its running total, so only the difference belongs to this turn.
                let total = v["total_cost_usd"].as_f64();
                let before = if fresh {
                    0.0
                } else {
                    app.db.r().query_row("SELECT json_extract(meta,'$.total') FROM messages WHERE conv=?1 AND json_extract(meta,'$.total') IS NOT NULL ORDER BY id DESC LIMIT 1", [conv], |r| r.get::<_, f64>(0)).unwrap_or(0.0)
                };
                let cost = total.map(|t| if t >= before { t - before } else { t });
                let last_ctx = u["iterations"].as_array().and_then(|i| i.last()).map(|i| {
                    [
                        "input_tokens",
                        "cache_creation_input_tokens",
                        "cache_read_input_tokens",
                        "output_tokens",
                    ]
                    .iter()
                    .filter_map(|k| i[k].as_u64())
                    .sum::<u64>()
                });
                let max = v["modelUsage"]
                    .as_object()
                    .and_then(|m| m.values().filter_map(|x| x["contextWindow"].as_u64()).max());
                chat::usage(
                    app,
                    conv,
                    input,
                    out,
                    cost,
                    last_ctx.or(Some(input + out)),
                    max,
                );
                w.end(json!({ "input": input, "output": out, "cost": cost, "total": total, "ms": v["duration_ms"], "turns": v["num_turns"], "stop": if asked_to_stop.is_some() { "stopped" } else { "end" } }))?;
                if v["is_error"] == true && asked_to_stop.is_none() {
                    let m = v["result"]
                        .as_str()
                        .or_else(|| v["errors"][0].as_str())
                        .unwrap_or("Claude Code reported an error")
                        .to_string();
                    let low = m.to_lowercase();
                    if low.contains("login")
                        || low.contains("api key")
                        || low.contains("authenticat")
                    {
                        app.ai.agents.lock().remove(&conv);
                        return Err(format!("{m}. Sign in by running “claude” once in a terminal; Neuralis then uses that sign-in."));
                    }
                    return Err(m);
                }
                return Ok(());
            }
            _ => {}
        }
    }
}

pub fn codex(
    app: &Arc<App>,
    c: &Value,
    blocks: &[Value],
    ctx: &Context,
    stop: &Arc<AtomicBool>,
) -> Res<()> {
    let conv = c["id"].as_i64().unwrap();
    let (exe, name) = find(app, "codex");
    let exe = exe.ok_or_else(|| format!("Codex (“{name}”) was not found. Install it with “npm install -g @openai/codex” and sign in once by running “codex” in a terminal."))?;
    let dir = c["dir"]
        .as_str()
        .filter(|d| !d.is_empty())
        .map(PathBuf::from);
    if dir.is_none() && c["kind"] == "code" {
        return Err("Choose a project folder for this session first".into());
    }
    let work = dir.unwrap_or_else(|| app.cfg.read().paths.cache.join("chat"));
    std::fs::create_dir_all(&work).ctx("Could not open the folder")?;
    let mut cmd = command(&path_str(&exe));
    cmd.current_dir(&work).arg("exec");
    let session = c["session"].as_str().filter(|s| !s.is_empty());
    if session.is_some() {
        cmd.arg("resume");
    }
    cmd.args(["--json", "--skip-git-repo-check"]);
    // Codex runs without a person to ask, so its own sandbox sets the limit.
    let write = c["kind"] == "code" && c["mode"] == "acceptEdits";
    cmd.args([
        "-c",
        &format!(
            "sandbox_mode=\"{}\"",
            if write {
                "workspace-write"
            } else {
                "read-only"
            }
        ),
        "-c",
        "approval_policy=\"never\"",
    ]);
    if chat::shares_vault(app, "codex") {
        cmd.args([
            "-c",
            &format!("mcp_servers.neuralis.command={}", json!(cli_path())),
            "-c",
            "mcp_servers.neuralis.args=[\"mcp\",\"--client\",\"assistant\"]",
            "-c",
            &format!(
                "mcp_servers.neuralis.env.NEURALIS_HOME={}",
                json!(app.cfg.read().home)
            ),
        ]);
    }
    if let Some(m) = c["model"].as_str().filter(|m| !m.is_empty()) {
        cmd.args(["-m", m]);
    }
    if let Some(e) = c["effort"].as_str().filter(|e| !e.is_empty()) {
        cmd.args(["-c", &format!("model_reasoning_effort=\"{e}\"")]);
    }
    if let Some(s) = session {
        cmd.arg(s);
    }
    cmd.arg("-");
    let agent = Agent::start(cmd, "Codex")?;
    let mut prompt = if session.is_none() {
        format!("{}\n\n{}", ctx.system, recap(c))
    } else {
        String::new()
    };
    if !ctx.documents.is_empty() {
        prompt += &format!("Passages from my vault that may help:\n{}\n", ctx.documents);
    }
    prompt += &chat::expand(blocks)
        .iter()
        .filter_map(|b| b["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    agent.finish_input(&prompt)?;
    let mut w = Writer {
        app,
        conv,
        id: None,
        blocks: vec![],
        meta: json!({ "provider": "codex", "model": c["model"], "effort": c["effort"], "sources": ctx.sources }),
    };
    let lines = agent.lines.lock();
    let mut last = Instant::now();
    let timeout = Duration::from_secs(
        app.cfg
            .read()
            .s("/ai/providers/codex/timeout")
            .as_u64()
            .unwrap_or(600)
            .max(30),
    );
    let mut ended = false;
    loop {
        if stop.load(Ordering::Relaxed) {
            return w.end(json!({ "stop": "stopped" }));
        }
        let l = match lines.recv_timeout(Duration::from_millis(150)) {
            Ok(l) => l,
            Err(mpsc::RecvTimeoutError::Timeout) if last.elapsed() < timeout => continue,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err(format!(
                    "Codex was silent for {} seconds",
                    timeout.as_secs()
                ))
            }
            Err(_) if ended => return Ok(()),
            Err(_) => return Err(agent.why("Codex ended")),
        };
        last = Instant::now();
        let Ok(v) = serde_json::from_str::<Value>(&l) else {
            continue;
        };
        let i = &v["item"];
        match v["type"].as_str().unwrap_or("") {
            "thread.started" => {
                app.db.w().execute("UPDATE conversations SET session=?2 WHERE id=?1", params![conv, v["thread_id"].as_str()]).ctx("db")?;
            }
            "item.started" if i["type"] == "command_execution" => {
                tools::log(app, "Codex", "command", i["command"].as_str().unwrap_or(""), "command", true, "", 0);
                w.block(json!({ "type": "tool_use", "id": i["id"], "name": "Command", "input": { "command": i["command"] } }))?;
            }
            "item.completed" => match i["type"].as_str().unwrap_or("") {
                "agent_message" => w.block(json!({ "type": "text", "text": i["text"] }))?,
                "reasoning" => w.block(json!({ "type": "thinking", "text": i["text"] }))?,
                "command_execution" => w.results(vec![json!({ "type": "tool_result", "tool_use_id": i["id"], "content": clip(i["aggregated_output"].as_str().unwrap_or(""), 60_000), "is_error": i["exit_code"].as_i64().unwrap_or(0) != 0 })])?,
                "file_change" => {
                    for f in i["changes"].as_array().into_iter().flatten() {
                        tools::log(app, "Codex", "file_change", f["path"].as_str().unwrap_or(""), "write", true, f["kind"].as_str().unwrap_or(""), 0);
                    }
                    w.block(json!({ "type": "tool_use", "id": i["id"], "name": "File change", "input": { "changes": i["changes"] }, "done": true }))?;
                }
                "mcp_tool_call" => w.block(json!({ "type": "tool_use", "id": i["id"], "name": i["tool"], "input": i["arguments"], "done": true }))?,
                "error" if i["severity"] != "warning" => w.block(json!({ "type": "text", "text": format!("Codex reported: {}", i["message"].as_str().unwrap_or("")) }))?,
                _ => {}
            },
            "turn.completed" => {
                let u = &v["usage"];
                let (a, b) = (u["input_tokens"].as_u64().unwrap_or(0), u["output_tokens"].as_u64().unwrap_or(0));
                chat::usage(app, conv, a, b, None, Some(a + b), None);
                w.end(json!({ "input": a, "output": b, "stop": "end" }))?;
                ended = true;
            }
            "turn.failed" => return Err(v["error"]["message"].as_str().unwrap_or("Codex reported an error").into()),
            "error" => w.meta["note"] = v["message"].clone(),
            _ => {}
        }
    }
}
impl Agent {
    /// Writes the whole prompt and closes the input, which is how `codex exec -` knows it is complete.
    fn finish_input(&self, text: &str) -> Res<()> {
        let mut i = self
            .input
            .lock()
            .take()
            .ok_or("The agent no longer accepts input")?;
        i.write_all(text.as_bytes())
            .map_err(|_| self.why("The agent ended"))
    }
}
