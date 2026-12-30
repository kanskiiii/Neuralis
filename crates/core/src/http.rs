//! The local server. It listens on this computer only and answers nothing without a token.
//! `/mcp` and `/api/tool/*` go through AI permissions. `/rpc` (the full app) exists only when the interface itself is served, for browser use and tests.
use crate::{
    ai::{mcp_server, tools},
    rpc,
    util::*,
    vault, App,
};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use tiny_http::{Header, Method, Request, Response, StatusCode};

pub struct Server {
    pub port: u16,
    pub token: String,
    inner: Arc<tiny_http::Server>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.inner.unblock();
    }
}

/// Written next to the settings so the command line tool can reach the running app.
pub fn run_file(home: &Path) -> PathBuf {
    home.join("run.json")
}

pub fn start(app: &Arc<App>, port: u16, ui: Option<PathBuf>) -> Res<(u16, String)> {
    let inner = tiny_http::Server::http(("127.0.0.1", port))
        .or_else(|e| {
            if ui.is_none() {
                tiny_http::Server::http(("127.0.0.1", 0))
            } else {
                Err(e)
            }
        })
        .map_err(|e| format!("Could not start the local server: {e}"))?;
    let inner = Arc::new(inner);
    let port = inner
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .unwrap_or(port);
    let token = rand_id(24);
    let home = app.cfg.read().home.clone();
    let f = run_file(&home);
    atomic_write(
        &f,
        json!({ "port": port, "token": token, "pid": std::process::id() })
            .to_string()
            .as_bytes(),
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600));
    }
    let subs: Arc<Mutex<Vec<mpsc::Sender<String>>>> = Default::default();
    if ui.is_some() {
        let s = subs.clone();
        app.listen(move |t, v| {
            s.lock()
                .retain(|x| x.send(json!([t, v]).to_string()).is_ok())
        });
    }
    let ui = Arc::new(ui);
    for _ in 0..if ui.is_some() { 12 } else { 4 } {
        let (s, w, tok, ui, subs) = (
            inner.clone(),
            Arc::downgrade(app),
            token.clone(),
            ui.clone(),
            subs.clone(),
        );
        std::thread::spawn(move || loop {
            let Ok(r) = s.recv() else { return };
            let Some(app) = w.upgrade() else { return };
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                answer(&app, r, port, &tok, ui.as_deref(), &subs)
            }));
        });
    }
    *app.http.lock() = Some(Server {
        port,
        token: token.clone(),
        inner,
    });
    Ok((port, token))
}

fn header(r: &Request, n: &'static str) -> Option<String> {
    r.headers()
        .iter()
        .find(|h| h.field.equiv(n))
        .map(|h| h.value.as_str().to_string())
}
fn h(n: &str, v: &str) -> Header {
    Header::from_bytes(n.as_bytes(), v.as_bytes()).unwrap()
}
fn reply(r: Request, code: u16, v: &Value) {
    let _ = r.respond(
        Response::from_string(v.to_string())
            .with_status_code(code)
            .with_header(h("content-type", "application/json")),
    );
}
/// Compares without revealing where the first difference is.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (a, b)| x | (a ^ b)) == 0
}

fn answer(
    app: &Arc<App>,
    mut r: Request,
    port: u16,
    token: &str,
    ui: Option<&Path>,
    subs: &Mutex<Vec<mpsc::Sender<String>>>,
) {
    // A web page can point its own domain at 127.0.0.1; the Host and Origin checks stop it.
    let host = header(&r, "host").unwrap_or_default();
    let own = |x: &str| x == format!("127.0.0.1:{port}") || x == format!("localhost:{port}");
    if !own(&host) || header(&r, "origin").is_some_and(|o| !own(o.trim_start_matches("http://"))) {
        return reply(r, 403, &json!({ "error": "Not allowed" }));
    }
    let url = r.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let path = path.to_string();
    let bearer = header(&r, "authorization")
        .and_then(|a| a.strip_prefix("Bearer ").map(String::from))
        .or_else(|| {
            ui.and_then(|_| {
                query
                    .split('&')
                    .find_map(|q| q.strip_prefix("t="))
                    .map(String::from)
            })
        })
        .unwrap_or_default();
    let full = same(&bearer, token);
    if let Some(dir) = ui
        .filter(|_| r.method() == &Method::Get && !path.starts_with("/file/") && path != "/events")
    {
        let rel = if path == "/" {
            "index.html"
        } else {
            path.trim_start_matches('/')
        };
        let p = normalize(&dir.join(rel));
        let Some(f) = inside(&p, dir)
            .then(|| std::fs::File::open(&p).ok())
            .flatten()
        else {
            return reply(r, 404, &json!({ "error": "Not found" }));
        };
        let m = match crate::extract::ext_of(rel).as_str() {
            "js" | "mjs" => "text/javascript",
            "css" => "text/css",
            "wasm" => "application/wasm",
            "woff2" => "font/woff2",
            e => crate::extract::mime_of(e),
        };
        let _ = r.respond(Response::from_file(f).with_header(h("content-type", m)));
        return;
    }
    // External programs use their own token, which is what ties them to a permission level.
    let client = if full {
        header(&r, "x-neuralis-client").unwrap_or_else(|| "assistant".into())
    } else {
        let c = app.cfg.read();
        let on = c.s("/mcp/http").as_bool().unwrap_or(false);
        let id = c
            .s("/ai/clients")
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x["id"].as_str())
            .find(|i| {
                on && !bearer.is_empty()
                    && crate::secrets::get(&c.home, &format!("client.{i}"))
                        .is_some_and(|t| same(&t, &bearer))
            })
            .map(String::from);
        drop(c);
        match id {
            Some(i) => i,
            None => return reply(r, 401, &json!({ "error": "A valid token is needed" })),
        }
    };
    let mut body = String::new();
    if r.method() == &Method::Post
        && r.as_reader()
            .take(64 << 20)
            .read_to_string(&mut body)
            .is_err()
    {
        return reply(r, 400, &json!({ "error": "The request could not be read" }));
    }
    let v: Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_str(&body) {
            Ok(v) => v,
            Err(e) => return reply(r, 400, &json!({ "error": format!("Not valid JSON: {e}") })),
        }
    };
    match (r.method(), path.as_str()) {
        (Method::Post, "/mcp") => match mcp_server::handle(app, &client, &v) {
            Some(x) => reply(r, 200, &x),
            None => drop(r.respond(Response::empty(202))),
        },
        (Method::Get, "/mcp") => drop(r.respond(Response::empty(405))),
        (Method::Get, "/api/status") => reply(
            r,
            200,
            &json!({ "app": "Neuralis", "version": env!("CARGO_PKG_VERSION"), "client": client }),
        ),
        (Method::Post, p) if p.starts_with("/api/tool/") => {
            let who = mcp_server::actor(app, &client);
            match who
                .ok_or("This client was removed".to_string())
                .and_then(|w| tools::run(app, &w, &p[10..], &v))
            {
                Ok(x) => reply(r, 200, &x),
                Err(e) => reply(r, 400, &json!({ "error": e })),
            }
        }
        (Method::Post, "/rpc") if full && ui.is_some() => {
            match rpc::call(app, v["cmd"].as_str().unwrap_or(""), &v["args"]) {
                Ok(x) => reply(r, 200, &x),
                Err(e) => reply(r, 400, &json!({ "error": e })),
            }
        }
        (Method::Get, "/events") if full && ui.is_some() => {
            let (tx, rx) = mpsc::channel();
            subs.lock().push(tx);
            let mut w = r.into_writer();
            std::thread::spawn(move || {
                if w.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n: ok\n\n").and_then(|_| w.flush()).is_err() {
                    return;
                }
                while let Ok(s) = rx.recv() {
                    if w.write_all(format!("data: {s}\n\n").as_bytes())
                        .and_then(|_| w.flush())
                        .is_err()
                    {
                        return;
                    }
                }
            });
        }
        (Method::Get, p) if p.starts_with("/file/") && full && ui.is_some() => {
            let range = header(&r, "range");
            match file(app, p[6..].parse().unwrap_or(0), range.as_deref()) {
                Ok(f) => {
                    let mut x = Response::from_data(f.body)
                        .with_status_code(StatusCode(f.code))
                        .with_header(h("content-type", f.mime))
                        .with_header(h("accept-ranges", "bytes"))
                        .with_header(h("content-security-policy", FILE_CSP));
                    if let Some(c) = f.range {
                        x = x.with_header(h("content-range", &c));
                    }
                    let _ = r.respond(x);
                }
                Err(e) => reply(r, 404, &json!({ "error": e })),
            }
        }
        _ => reply(r, 404, &json!({ "error": "Not found" })),
    }
}

/// Documents are shown, never run: scripts inside an SVG or HTML file stay off.
pub const FILE_CSP: &str =
    "default-src 'none'; style-src 'unsafe-inline'; img-src data:; media-src 'self'; sandbox";
pub struct Part {
    pub code: u16,
    pub mime: &'static str,
    pub range: Option<String>,
    pub body: Vec<u8>,
}
/// The bytes of an indexed document, whole or in part, for viewers and media players.
pub fn file(app: &App, id: i64, range: Option<&str>) -> Res<Part> {
    let p = vault::path_of(app, id)?;
    let mime = crate::extract::mime_of(&crate::extract::ext_of(&p.to_string_lossy()));
    let mut f = std::fs::File::open(&p).ctx("Could not open the file")?;
    let n = f.metadata().ctx("file")?.len();
    let asked = range
        .and_then(|r| r.strip_prefix("bytes="))
        .and_then(|r| r.split_once('-'))
        .and_then(|(a, b)| match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(a), Ok(b)) => Some((a, b)),
            (Ok(a), _) => Some((a, n.saturating_sub(1))),
            (_, Ok(b)) => Some((n.saturating_sub(b), n.saturating_sub(1))),
            _ => None,
        })
        .filter(|(a, b)| a <= b && *a < n);
    let mut body = vec![];
    match asked {
        Some((a, b)) => {
            let b = b.min(n - 1).min(a + (16 << 20) - 1);
            f.seek(SeekFrom::Start(a)).ctx("file")?;
            f.take(b - a + 1).read_to_end(&mut body).ctx("file")?;
            Ok(Part {
                code: 206,
                mime,
                range: Some(format!("bytes {a}-{b}/{n}")),
                body,
            })
        }
        None => {
            f.read_to_end(&mut body).ctx("file")?;
            Ok(Part {
                code: 200,
                mime,
                range: None,
                body,
            })
        }
    }
}
