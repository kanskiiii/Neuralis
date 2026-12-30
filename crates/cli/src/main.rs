//! `neuralis-cli`: the vault for AI agents and scripts.
//! While the app runs, calls go through it, so changes show in the brain as they happen.
use neuralis_core::{
    ai::{mcp_server, tools},
    config, http, App,
};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const HELP: &str = "Neuralis command line

  neuralis-cli mcp [--client ID]        Serve the vault to an AI agent over MCP (stdio)
  neuralis-cli tool NAME [JSON]         Run one vault tool and print its answer
  neuralis-cli tools                    List the tools
  neuralis-cli search WORDS             Search the vault
  neuralis-cli serve --ui DIR [--port N]  Serve the interface to a browser on this computer
  neuralis-cli status                   Show whether the app is running

The permission a client has is set in Neuralis under Settings, Permissions.";

enum Link {
    App { port: u16, token: String },
    Own(Arc<App>),
}
fn link() -> Result<Link, String> {
    let home = config::home_dir();
    if let Some(v) = std::fs::read(http::run_file(&home))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    {
        let (port, token) = (
            v["port"].as_u64().unwrap_or(0) as u16,
            v["token"].as_str().unwrap_or("").to_string(),
        );
        let r = ureq::get(format!("http://127.0.0.1:{port}/api/status"))
            .config()
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .header("Authorization", format!("Bearer {token}"))
            .call();
        if r.is_ok() {
            return Ok(Link::App { port, token });
        }
    }
    App::open(&home, false).map(Link::Own)
}
fn post(
    port: u16,
    token: &str,
    client: &str,
    path: &str,
    v: &Value,
) -> Result<Option<Value>, String> {
    let mut r = ureq::post(format!("http://127.0.0.1:{port}{path}"))
        .config()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .header("Authorization", format!("Bearer {token}"))
        .header("X-Neuralis-Client", client)
        .send_json(v)
        .map_err(|e| format!("Neuralis did not answer: {e}"))?;
    let s = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    if s.is_empty() {
        Ok(None)
    } else {
        serde_json::from_str(&s)
            .map(Some)
            .map_err(|e| e.to_string())
    }
}

fn mcp(client: &str) -> Result<(), String> {
    let mut l = link()?;
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let r = match serde_json::from_str::<Value>(&line) {
            Err(e) => Some(
                json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } }),
            ),
            Ok(m) => {
                let ask = |l: &Link| match l {
                    Link::App { port, token } => post(*port, token, client, "/mcp", &m),
                    Link::Own(a) => Ok(mcp_server::handle(a, client, &m)),
                };
                // The app may have been closed or restarted since the last call: look for it again once.
                ask(&l).or_else(|_| {
                    l = link()?;
                    ask(&l)
                }).unwrap_or_else(|e| Some(json!({ "jsonrpc": "2.0", "id": m["id"], "error": { "code": -32000, "message": e } })))
            }
        };
        if let Some(r) = r {
            writeln!(out, "{r}")
                .and_then(|_| out.flush())
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
fn tool(client: &str, name: &str, args: &Value) -> Result<Value, String> {
    match link()? {
        Link::App { port, token } => {
            let v = post(port, &token, client, &format!("/api/tool/{name}"), args)?
                .unwrap_or(Value::Null);
            v["error"]
                .as_str()
                .map(|e| Err(e.to_string()))
                .unwrap_or(Ok(v.clone()))
        }
        Link::Own(a) => tools::run(
            &a,
            &mcp_server::actor(&a, client).ok_or("This client is not set up in Neuralis")?,
            name,
            args,
        ),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| {
        a.iter()
            .position(|x| x == k)
            .and_then(|i| a.get(i + 1))
            .cloned()
    };
    let client = opt("--client").unwrap_or_else(|| "assistant".into());
    let show = |r: Result<Value, String>| {
        r.map(|v| println!("{}", serde_json::to_string_pretty(&v).unwrap()))
    };
    let r = match a.first().map(|s| s.as_str()) {
        Some("mcp") => mcp(&client),
        Some("tools") => {
            tools::all()
                .iter()
                .for_each(|t| println!("{:<24}{}", t.name, t.about));
            Ok(())
        }
        Some("tool") if a.len() > 1 => serde_json::from_str(
            a.get(2)
                .map(|s| s.as_str())
                .filter(|s| s.starts_with('{'))
                .unwrap_or("{}"),
        )
        .map_err(|e| format!("The arguments are not valid JSON: {e}"))
        .and_then(|v| show(tool(&client, &a[1], &v))),
        Some("search") => show(tool(
            &client,
            "search_notes",
            &json!({ "query": a[1..].join(" ") }),
        )),
        Some("status") => {
            match link() {
                Ok(Link::App { port, .. }) => println!("Neuralis is running on port {port}"),
                Ok(_) => println!("Neuralis is not running. Commands use the vault directly."),
                Err(e) => println!("{e}"),
            }
            Ok(())
        }
        Some("serve") => (|| {
            let ui = PathBuf::from(opt("--ui").ok_or("--ui is missing")?);
            let app = App::open(&config::home_dir(), true)?;
            let (port, token) = http::start(
                &app,
                opt("--port").and_then(|p| p.parse().ok()).unwrap_or(47822),
                Some(ui),
            )?;
            println!("http://127.0.0.1:{port}/?t={token}");
            loop {
                std::thread::park();
            }
        })(),
        _ => {
            println!("{HELP}");
            Ok(())
        }
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
