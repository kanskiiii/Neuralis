//! Connects to MCP servers the user added, over stdio or HTTP, and calls their tools.
use crate::{util::*, App};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<Value>>>>;
enum Link {
    Stdio {
        child: Mutex<Child>,
        input: Mutex<ChildStdin>,
        waiting: Waiting,
        errors: Arc<Mutex<String>>,
    },
    Http {
        url: String,
        headers: Vec<(String, String)>,
        session: Mutex<Option<String>>,
    },
}
pub struct Conn {
    link: Link,
    next: AtomicU64,
    pub info: Value,
    pub tools: Vec<Value>,
}

impl Conn {
    pub fn open(cfg: &Value, secrets: &dyn Fn(&str) -> Option<String>) -> Res<Conn> {
        let id = cfg["id"].as_str().unwrap_or("");
        let link = if cfg["transport"] == "http" {
            let url = cfg["url"]
                .as_str()
                .filter(|u| u.starts_with("http"))
                .ok_or("Enter the server's address")?
                .to_string();
            let mut headers: Vec<(String, String)> = cfg["headers"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").into()))
                .collect();
            if let Some(t) = secrets(&format!("mcp.{id}")).filter(|t| !t.is_empty()) {
                headers.push(("Authorization".into(), format!("Bearer {t}")));
            }
            Link::Http {
                url,
                headers,
                session: Default::default(),
            }
        } else {
            let cmd = cfg["command"]
                .as_str()
                .filter(|c| !c.is_empty())
                .ok_or("Enter the command that starts this server")?;
            let mut c = command(cmd);
            c.args(
                cfg["args"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|x| x.as_str()),
            );
            c.envs(
                cfg["env"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| (k, v.as_str().unwrap_or(""))),
            );
            if let Some(t) = secrets(&format!("mcp.{id}")).filter(|t| !t.is_empty()) {
                c.env(
                    cfg["secretEnv"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("API_KEY"),
                    t,
                );
            }
            let mut child = c
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("Could not start “{cmd}”: {e}"))?;
            let input = child.stdin.take().unwrap();
            let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
            let waiting: Waiting = Default::default();
            let errors: Arc<Mutex<String>> = Default::default();
            let (w, e) = (waiting.clone(), errors.clone());
            std::thread::spawn(move || {
                for l in BufReader::new(out).lines().map_while(Result::ok) {
                    let Ok(v) = serde_json::from_str::<Value>(&l) else {
                        continue;
                    };
                    if v.get("method").is_none() {
                        if let Some(tx) = v["id"].as_u64().and_then(|i| w.lock().remove(&i)) {
                            let _ = tx.send(v);
                        }
                    }
                }
                w.lock().clear(); // whoever still waits learns that the server ended
            });
            std::thread::spawn(move || {
                for l in BufReader::new(err).lines().map_while(Result::ok) {
                    let mut e = e.lock();
                    e.push_str(&l);
                    e.push('\n');
                    let cut = e.len().saturating_sub(6000);
                    let cut = (cut..e.len()).find(|&i| e.is_char_boundary(i)).unwrap_or(0);
                    e.drain(..cut);
                }
            });
            Link::Stdio {
                child: Mutex::new(child),
                input: Mutex::new(input),
                waiting,
                errors,
            }
        };
        let mut c = Conn {
            link,
            next: AtomicU64::new(1),
            info: Value::Null,
            tools: vec![],
        };
        c.info = c.call("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "Neuralis", "version": env!("CARGO_PKG_VERSION") } }), 60)?;
        c.notify("notifications/initialized")?;
        let mut cursor = Value::Null;
        loop {
            let r = c.call(
                "tools/list",
                if cursor.is_null() {
                    json!({})
                } else {
                    json!({ "cursor": cursor })
                },
                30,
            )?;
            c.tools
                .extend(r["tools"].as_array().cloned().unwrap_or_default());
            cursor = r["nextCursor"].clone();
            if cursor.is_null() || c.tools.len() > 1000 {
                break;
            }
        }
        Ok(c)
    }
    pub fn alive(&self) -> bool {
        match &self.link {
            Link::Stdio { child, .. } => matches!(child.lock().try_wait(), Ok(None)),
            Link::Http { .. } => true,
        }
    }
    fn notify(&self, method: &str) -> Res<()> {
        self.send(&json!({ "jsonrpc": "2.0", "method": method }), 10)
            .map(drop)
    }
    fn send(&self, v: &Value, secs: u64) -> Res<Option<Value>> {
        match &self.link {
            Link::Stdio { input, .. } => {
                let mut i = input.lock();
                i.write_all(format!("{v}\n").as_bytes())
                    .and_then(|_| i.flush())
                    .ctx("The server closed its input")?;
                Ok(None)
            }
            Link::Http {
                url,
                headers,
                session,
            } => {
                let mut r = ureq::post(url)
                    .config()
                    .http_status_as_error(false)
                    .timeout_global(Some(Duration::from_secs(secs)))
                    .build()
                    .header("Accept", "application/json, text/event-stream")
                    .header("MCP-Protocol-Version", "2025-06-18");
                for (k, h) in headers {
                    r = r.header(k, h);
                }
                if let Some(s) = &*session.lock() {
                    r = r.header("Mcp-Session-Id", s);
                }
                let mut res = r.send_json(v).ctx("Could not reach the server")?;
                let code = res.status().as_u16();
                if let Some(s) = res
                    .headers()
                    .get("mcp-session-id")
                    .and_then(|h| h.to_str().ok())
                {
                    *session.lock() = Some(s.into());
                }
                let sse = res
                    .headers()
                    .get("content-type")
                    .and_then(|h| h.to_str().ok())
                    .is_some_and(|c| c.contains("event-stream"));
                if code >= 300 {
                    let b = res.body_mut().read_to_string().unwrap_or_default();
                    return Err(match code {
                        401 | 403 => "The server wants a valid access token".into(),
                        _ => format!("The server answered {code}: {}", clip(&b, 200)),
                    });
                }
                if v.get("id").is_none() {
                    return Ok(None);
                }
                if sse {
                    for l in BufReader::new(res.body_mut().as_reader()).lines() {
                        let l = l.ctx("The connection ended early")?;
                        if let Some(x) = l
                            .strip_prefix("data:")
                            .and_then(|d| serde_json::from_str::<Value>(d.trim()).ok())
                        {
                            if x["id"] == v["id"] && x.get("method").is_none() {
                                return Ok(Some(x));
                            }
                        }
                    }
                    return Err("The server ended without an answer".into());
                }
                let mut s = String::new();
                res.body_mut()
                    .as_reader()
                    .take(32 << 20)
                    .read_to_string(&mut s)
                    .ctx("answer")?;
                serde_json::from_str(&s)
                    .map(Some)
                    .map_err(|_| "The server did not answer in the MCP format".into())
            }
        }
    }
    pub fn call(&self, method: &str, params: Value, secs: u64) -> Res<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let v = match &self.link {
            Link::Http { .. } => self.send(&msg, secs)?.ok_or("The server gave no answer")?,
            Link::Stdio {
                waiting, errors, ..
            } => {
                let (tx, rx) = mpsc::channel();
                waiting.lock().insert(id, tx);
                self.send(&msg, secs)?;
                rx.recv_timeout(Duration::from_secs(secs)).map_err(|e| {
                    waiting.lock().remove(&id);
                    let tail = errors
                        .lock()
                        .lines()
                        .rev()
                        .take(4)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect::<Vec<_>>()
                        .join(" ");
                    match e {
                        mpsc::RecvTimeoutError::Timeout => {
                            format!("The server did not answer within {secs} seconds. {tail}")
                        }
                        _ => format!("The server ended. {tail}"),
                    }
                })?
            }
        };
        match v.get("error") {
            Some(e) => Err(e["message"]
                .as_str()
                .unwrap_or("The server reported an error")
                .into()),
            None => Ok(v["result"].clone()),
        }
    }
    /// The tool's answer as text, and whether the tool itself reported a failure.
    pub fn tool(&self, name: &str, args: &Value) -> Res<(String, bool)> {
        let r = self.call(
            "tools/call",
            json!({ "name": name, "arguments": args }),
            300,
        )?;
        let t: Vec<String> = r["content"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| match c["type"].as_str() {
                Some("text") => c["text"].as_str().unwrap_or("").into(),
                Some("resource") => c["resource"]["text"]
                    .as_str()
                    .unwrap_or("[binary resource]")
                    .into(),
                Some(k) => format!("[{k}]"),
                None => String::new(),
            })
            .collect();
        let t = if t.is_empty() && !r["structuredContent"].is_null() {
            r["structuredContent"].to_string()
        } else {
            t.join("\n")
        };
        Ok((t, r["isError"].as_bool().unwrap_or(false)))
    }
}
impl Drop for Conn {
    fn drop(&mut self) {
        if let Link::Stdio { child, .. } = &self.link {
            let mut c = child.lock();
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn configured(app: &App) -> Vec<Value> {
    app.cfg
        .read()
        .s("/ai/mcpServers")
        .as_array()
        .cloned()
        .unwrap_or_default()
}
pub fn connect(app: &App, id: &str) -> Res<Value> {
    app.ai.mcp.lock().remove(id);
    let cfg = configured(app)
        .into_iter()
        .find(|c| c["id"] == id)
        .ok_or("This server is no longer configured")?;
    let home = app.cfg.read().home.clone();
    let r = Conn::open(&cfg, &|k| crate::secrets::get(&home, k));
    let out = match r {
        Ok(c) => {
            app.ai.mcp_errors.lock().remove(id);
            let n = c.tools.len();
            app.ai.mcp.lock().insert(id.into(), Arc::new(c));
            Ok(json!({ "tools": n }))
        }
        Err(e) => {
            app.ai.mcp_errors.lock().insert(id.into(), e.clone());
            Err(e)
        }
    };
    app.emit("mcp", json!({}));
    out
}
pub fn connect_enabled(app: &Arc<App>) {
    for c in configured(app)
        .into_iter()
        .filter(|c| c["enabled"].as_bool().unwrap_or(false))
    {
        let app = app.clone();
        std::thread::spawn(move || drop(connect(&app, c["id"].as_str().unwrap_or(""))));
        // the reason is kept for the integrations page
    }
}
pub fn status(app: &App) -> Value {
    let live = app.ai.mcp.lock();
    let err = app.ai.mcp_errors.lock();
    json!(configured(app)
        .into_iter()
        .map(|mut c| {
            let id = c["id"].as_str().unwrap_or("").to_string();
            let l = live.get(&id).filter(|l| l.alive());
            c["connected"] = json!(l.is_some());
            c["server"] = l
                .map(|l| l.info["serverInfo"].clone())
                .unwrap_or(Value::Null);
            c["tools"] = l.map(|l| json!(l.tools)).unwrap_or(json!([]));
            c["error"] = json!(err.get(&id));
            c
        })
        .collect::<Vec<_>>())
}
