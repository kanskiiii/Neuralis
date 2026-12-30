#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The desktop window. All logic is in `neuralis-core`; this connects it to the system.
use neuralis_core::{config, http, rpc, App};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;
use tauri::{ipc::Response, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_updater::UpdaterExt;

type Core = Arc<App>;
/// Set when the page answers that it is saving before the window closes.
static SAVING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
async fn rpc(core: State<'_, Core>, cmd: String, args: Value) -> Result<Response, String> {
    let app = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || rpc::call(&app, &cmd, &args))
        .await
        .map_err(|e| format!("Neuralis hit an internal problem: {e}"))?
        .map(|v| Response::new(v.to_string()))
}

/// Native folder and file pickers.
#[tauri::command]
async fn pick(
    app: tauri::AppHandle,
    folder: bool,
    many: bool,
    title: String,
    start: Option<PathBuf>,
) -> Result<Vec<PathBuf>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut d = app.dialog().file().set_title(title);
        if let Some(s) = start.filter(|s| s.exists()) {
            d = d.set_directory(s);
        }
        let r = match (folder, many) {
            (true, true) => d.blocking_pick_folders(),
            (true, false) => d.blocking_pick_folder().map(|x| vec![x]),
            (false, true) => d.blocking_pick_files(),
            (false, false) => d.blocking_pick_file().map(|x| vec![x]),
        };
        r.unwrap_or_default()
            .into_iter()
            .filter_map(|p| p.into_path().ok())
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn window(w: WebviewWindow, act: &str) -> Result<bool, String> {
    let e = |e: tauri::Error| e.to_string();
    match act {
        "close" => w.close().map_err(e)?,
        "wait" => SAVING.store(true, Relaxed),
        "leave" => return w.destroy().map(|_| false).map_err(e),
        "minimize" => w.minimize().map_err(e)?,
        "maximize" => if w.is_maximized().map_err(e)? {
            w.unmaximize()
        } else {
            w.maximize()
        }
        .map_err(e)?,
        "fullscreen" => w
            .set_fullscreen(!w.is_fullscreen().map_err(e)?)
            .map_err(e)?,
        "drag" => w.start_dragging().map_err(e)?,
        "restart" => {
            // The databases must be closed before the new instance moves or replaces them.
            w.state::<Core>().http.lock().take();
            w.app_handle().restart();
        }
        _ => {}
    }
    w.is_fullscreen().map_err(e)
}

/// Opens a web address in the user's browser. Nothing else can be opened this way.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://"))
        || url.contains(['"', '\'', '`', '\n', ' '])
    {
        return Err("Only web addresses can be opened".into());
    }
    let r = if cfg!(windows) {
        neuralis_core::util::command("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .spawn()
    } else {
        neuralis_core::util::command("xdg-open").arg(&url).spawn()
    };
    r.map(drop).map_err(|e| e.to_string())
}

/// The newer version on GitHub, or nothing. Only the version number and the notes are asked for, nothing is sent.
#[tauri::command]
async fn update_check(app: tauri::AppHandle) -> Result<Option<Value>, String> {
    let e = |e: tauri_plugin_updater::Error| e.to_string();
    let u = app.updater().map_err(e)?.check().await.map_err(e)?;
    Ok(u.map(|u| json!({ "version": u.version, "notes": u.body })))
}

/// Downloads the newer version, checks its signature and hands over to the installer, which starts Neuralis again.
#[tauri::command]
async fn update_install(app: tauri::AppHandle) -> Result<(), String> {
    let e = |e: tauri_plugin_updater::Error| e.to_string();
    let u = app.updater().map_err(e)?.check().await.map_err(e)?;
    let u = u.ok_or("Neuralis is up to date")?;
    let (mut done, mut told) = (0u64, 0u64);
    let file = u
        .download(
            |n, all| {
                done += n as u64;
                let part = done * 100 / all.unwrap_or(done).max(1);
                if part > told {
                    told = part;
                    drop(app.emit("neuralis", json!(["update", part])));
                }
            },
            || {},
        )
        .await
        .map_err(e)?;
    app.state::<Core>().http.lock().take();
    u.install(file).map_err(e)
}

fn main() {
    let home = config::home_dir();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .register_asynchronous_uri_scheme_protocol("neuralis", |ctx, req, out| {
            let core = ctx.app_handle().state::<Core>().inner().clone();
            let id = req
                .uri()
                .path()
                .rsplit('/')
                .next()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0);
            let range = req
                .headers()
                .get("range")
                .and_then(|r| r.to_str().ok())
                .map(String::from);
            std::thread::spawn(move || {
                let b = tauri::http::Response::builder()
                    .header("Access-Control-Allow-Origin", "*")
                    .header("Accept-Ranges", "bytes");
                let r = match http::file(&core, id, range.as_deref()) {
                    Ok(f) => {
                        let b = b
                            .status(f.code)
                            .header("Content-Type", f.mime)
                            .header("Content-Security-Policy", http::FILE_CSP);
                        f.range
                            .iter()
                            .fold(b, |b, r| b.header("Content-Range", r))
                            .body(f.body)
                    }
                    Err(e) => b.status(404).body(e.into_bytes()),
                };
                if let Ok(r) = r {
                    out.respond(r);
                }
            });
        })
        .on_window_event(|w, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // The page writes the last words first. If it does not answer, the window closes anyway.
                api.prevent_close();
                SAVING.store(false, Relaxed);
                let _ = w.emit("neuralis", json!(["leave", null]));
                let w = w.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(2));
                    if !SAVING.load(Relaxed) {
                        let _ = w.destroy();
                    }
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            rpc,
            pick,
            window,
            open_url,
            update_check,
            update_install
        ])
        .setup(move |app| {
            let core = match App::open(&home, true) {
                Ok(c) => c,
                Err(e) => {
                    app.dialog()
                        .message(e)
                        .title("Neuralis could not start")
                        .blocking_show();
                    std::process::exit(1);
                }
            };
            let h = app.handle().clone();
            core.listen(move |topic, v| drop(h.emit("neuralis", json!([topic, v]))));
            let port = core.cfg.read().s("/mcp/port").as_u64().unwrap_or(47821) as u16;
            if let Err(e) = http::start(&core, port, None) {
                core.event(
                    "server_error",
                    "errors",
                    None,
                    "",
                    json!([]),
                    "app",
                    &e,
                    "error",
                    1,
                );
            }
            app.manage(core);
            if let Some(w) = app.get_webview_window("main") {
                // On a small screen the usual size would run past the edges.
                if let (Ok(Some(m)), Ok(z)) = (w.current_monitor(), w.outer_size()) {
                    if z.width > m.size().width || z.height > m.size().height {
                        w.maximize()?;
                    }
                }
                w.show()?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the window could not be created");
}
