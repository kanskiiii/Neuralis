//! The developer workspace: terminals, project files, commands and git.
use crate::{extract, util::*, App};
use parking_lot::Mutex;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Term {
    title: String,
    dir: String,
    master: Box<dyn MasterPty + Send>,
    input: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    screen: Arc<Mutex<Vec<u8>>>,
}
#[derive(Default)]
pub struct State {
    terms: Mutex<HashMap<u64, Term>>,
}

pub fn shell() -> String {
    if cfg!(windows) {
        ["pwsh", "powershell"]
            .iter()
            .find_map(|s| find_program(s))
            .map(|p| path_str(&p))
            .unwrap_or_else(|| "cmd.exe".into())
    } else {
        std::env::var("SHELL")
            .ok()
            .filter(|s| Path::new(s).exists())
            .unwrap_or_else(|| "/bin/sh".into())
    }
}

pub fn term_open(app: &Arc<App>, a: &Value) -> Res<Value> {
    let dir = a["dir"]
        .as_str()
        .filter(|d| Path::new(d).is_dir())
        .map(PathBuf::from)
        .or_else(std::env::home_dir)
        .unwrap_or_else(|| ".".into());
    let size = PtySize {
        rows: a["rows"].as_u64().unwrap_or(24) as u16,
        cols: a["cols"].as_u64().unwrap_or(80) as u16,
        pixel_width: 0,
        pixel_height: 0,
    };
    let p = native_pty_system()
        .openpty(size)
        .ctx("Could not open a terminal")?;
    let sh = a["shell"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(shell);
    let mut c = CommandBuilder::new(&sh);
    if let Some(x) = a["run"].as_str().filter(|x| !x.is_empty()) {
        if cfg!(windows) {
            c.args(["-NoExit", "-Command", x])
        } else {
            c.args(["-lc", &format!("{x}; exec {sh}")])
        }
    }
    c.cwd(&dir);
    c.env("TERM", "xterm-256color");
    c.env("COLORTERM", "truecolor");
    let child = p.slave.spawn_command(c).ctx("Could not start the shell")?;
    drop(p.slave);
    let mut out = p.master.try_clone_reader().ctx("terminal")?;
    let input = p.master.take_writer().ctx("terminal")?;
    let id = app.uid();
    let screen: Arc<Mutex<Vec<u8>>> = Default::default();
    let title = Path::new(&sh)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    app.dev.terms.lock().insert(
        id,
        Term {
            title: title.clone(),
            dir: path_str(&dir),
            master: p.master,
            input,
            child,
            screen: screen.clone(),
        },
    );
    let w = Arc::downgrade(app);
    std::thread::spawn(move || {
        let mut b = [0u8; 16384];
        let mut held: Vec<u8> = vec![]; // a character split between two reads
        while let Ok(n) = out.read(&mut b) {
            if n == 0 {
                break;
            }
            let Some(app) = w.upgrade() else { break };
            held.extend_from_slice(&b[..n]);
            let cut = match std::str::from_utf8(&held) {
                Ok(_) => held.len(),
                Err(e) if e.error_len().is_none() => e.valid_up_to(),
                Err(_) => held.len(),
            };
            let part: Vec<u8> = held.drain(..cut).collect();
            let mut s = screen.lock();
            s.extend_from_slice(&part);
            let extra = s.len().saturating_sub(400_000);
            s.drain(..extra);
            drop(s);
            app.emit(
                "term",
                json!({ "id": id, "data": String::from_utf8_lossy(&part) }),
            );
        }
        if let Some(app) = w.upgrade() {
            app.emit("term", json!({ "id": id, "closed": true }));
            app.dev.terms.lock().remove(&id);
        }
    });
    Ok(json!({ "id": id, "title": title, "dir": dir }))
}
pub fn term_list(app: &App) -> Value {
    json!(app.dev.terms.lock().iter().map(|(i, t)| json!({ "id": i, "title": t.title, "dir": t.dir, "screen": String::from_utf8_lossy(&t.screen.lock()) })).collect::<Vec<_>>())
}
pub fn term_write(app: &App, id: u64, data: &str) -> Res<Value> {
    let mut t = app.dev.terms.lock();
    let t = t.get_mut(&id).ok_or("This terminal was closed")?;
    t.input
        .write_all(data.as_bytes())
        .and_then(|_| t.input.flush())
        .ctx("terminal")?;
    Ok(json!({}))
}
pub fn term_resize(app: &App, id: u64, rows: u16, cols: u16) -> Res<Value> {
    if let Some(t) = app.dev.terms.lock().get(&id) {
        t.master
            .resize(PtySize {
                rows: rows.max(2),
                cols: cols.max(2),
                pixel_width: 0,
                pixel_height: 0,
            })
            .ctx("terminal")?;
    }
    Ok(json!({}))
}
pub fn term_close(app: &App, id: u64) -> Res<Value> {
    if let Some(mut t) = app.dev.terms.lock().remove(&id) {
        let _ = t.child.kill();
        let _ = t.child.wait();
    }
    Ok(json!({}))
}

// ---- project files -----------------------------------------------------------------------------------------

fn at(dir: &Path, rel: &str) -> Res<PathBuf> {
    let p = normalize(&dir.join(rel));
    if inside(&p, dir) {
        Ok(p)
    } else {
        Err("That path is outside the project folder".into())
    }
}
pub fn tree(dir: &Path, rel: &str) -> Res<Value> {
    let d = at(dir, rel)?;
    let mut v: Vec<(bool, String, u64)> = std::fs::read_dir(&d)
        .map_err(|e| format!("Could not open {}: {e}", d.display()))?
        .flatten()
        .map(|e| {
            let m = e.metadata().ok();
            (
                m.as_ref().is_some_and(|m| m.is_dir()),
                e.file_name().to_string_lossy().into_owned(),
                m.map(|m| m.len()).unwrap_or(0),
            )
        })
        .collect();
    v.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
    });
    let more = v.len() > 3000;
    v.truncate(3000);
    Ok(
        json!({ "items": v.into_iter().map(|(d, n, s)| json!({ "name": n, "dir": d, "size": s })).collect::<Vec<_>>(), "more": more }),
    )
}
pub fn read(dir: &Path, rel: &str) -> Res<Value> {
    let p = at(dir, rel)?;
    if p.metadata()
        .map_err(|_| format!("{rel} does not exist"))?
        .len()
        > 8 << 20
    {
        return Err("This file is too large to open here".into());
    }
    let b = std::fs::read(&p).ctx("Could not read the file")?;
    let (t, enc) = extract::decode(&b).ok_or("This is not a text file")?;
    Ok(
        json!({ "text": t.replace("\r\n", "\n"), "crlf": t.contains("\r\n"), "encoding": enc, "hash": hash_bytes(&b), "path": p }),
    )
}
pub fn write(
    app: &Arc<App>,
    dir: &Path,
    rel: &str,
    text: &str,
    base: Option<&str>,
    source: &str,
) -> Res<Value> {
    let p = at(dir, rel)?;
    let cur = std::fs::read(&p).ok();
    if let (Some(c), Some(b)) = (&cur, base) {
        if hash_bytes(c) != b {
            return Err("CONFLICT: this file was changed since you opened it".into());
        }
    }
    let crlf = cur
        .as_ref()
        .and_then(|c| extract::decode(c))
        .is_some_and(|t| t.0.contains("\r\n"));
    let t = if crlf {
        text.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        text.to_string()
    };
    if let Some(c) = cur.filter(|c| c.len() < 4 << 20 && c.as_slice() != t.as_bytes()) {
        app.db
            .w()
            .execute(
                "INSERT INTO versions(path,ts,hash,source,content) VALUES(?1,?2,?3,?4,?5)",
                rusqlite::params![path_str(&p), now(), hash_bytes(&c), source, c],
            )
            .ctx("Could not keep the previous version")?;
    }
    atomic_write(&p, t.as_bytes())?;
    crate::index::paths(app, &[p], source)?;
    Ok(json!({ "hash": hash_bytes(t.as_bytes()) }))
}

pub fn run(dir: &Path, cmd: &str, secs: u64, stop: &AtomicBool) -> Res<Value> {
    run_env(dir, cmd, secs, stop, &[])
}
pub fn run_env(
    dir: &Path,
    cmd: &str,
    secs: u64,
    stop: &AtomicBool,
    env: &[(String, String)],
) -> Res<Value> {
    let mut c = if cfg!(windows) {
        command("powershell")
    } else {
        command("sh")
    };
    if cfg!(windows) {
        c.args(["-NoProfile", "-NonInteractive", "-Command", cmd])
    } else {
        c.args(["-c", cmd])
    };
    c.envs(env.iter().map(|(a, b)| (a, b)));
    let mut p = c
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ctx("Could not run the command")?;
    let buf: Arc<Mutex<Vec<u8>>> = Default::default();
    let hs: Vec<_> = [
        Box::new(p.stdout.take().unwrap()) as Box<dyn Read + Send>,
        Box::new(p.stderr.take().unwrap()),
    ]
    .into_iter()
    .map(|mut r| {
        let b = buf.clone();
        std::thread::spawn(move || {
            let mut x = [0u8; 8192];
            while let Ok(n) = r.read(&mut x) {
                if n == 0 {
                    break;
                }
                let mut b = b.lock();
                if b.len() < 2 << 20 {
                    b.extend_from_slice(&x[..n]);
                }
            }
        })
    })
    .collect();
    let t0 = Instant::now();
    let (mut code, mut note) = (None, "");
    loop {
        if let Some(s) = p.try_wait().ctx("command")? {
            code = s.code();
            break;
        }
        if stop.load(Ordering::Relaxed) || t0.elapsed() > Duration::from_secs(secs) {
            note = if stop.load(Ordering::Relaxed) {
                "\n[stopped]"
            } else {
                "\n[stopped: it ran too long]"
            };
            let _ = p.kill();
            let _ = p.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    if note.is_empty() {
        hs.into_iter().for_each(|h| drop(h.join()));
    }
    let out = String::from_utf8_lossy(&buf.lock()).into_owned() + note;
    Ok(json!({ "code": code, "output": out, "ms": t0.elapsed().as_millis() as u64 }))
}

// ---- git ---------------------------------------------------------------------------------------------------

fn git(dir: &Path, args: &[&str]) -> Res<String> {
    let o = command("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|_| "Git is not installed or not on PATH".to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        Err(clip(String::from_utf8_lossy(&o.stderr).trim(), 600))
    }
}
pub fn git_status(dir: &Path) -> Res<Value> {
    if git(dir, &["rev-parse", "--is-inside-work-tree"]).is_err() {
        return Ok(json!({ "repo": false }));
    }
    let s = git(
        dir,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--branch",
            "--untracked-files=all",
        ],
    )?;
    let mut it = s.split('\0').filter(|x| !x.is_empty());
    let branch = it
        .next()
        .unwrap_or("")
        .trim_start_matches("## ")
        .to_string();
    let mut files = vec![];
    while let Some(l) = it.next() {
        if l.len() < 4 {
            continue;
        }
        let (x, y, p) = (&l[..1], &l[1..2], &l[3..]);
        if x == "R" || x == "C" {
            it.next(); // the old name follows a rename
        }
        files.push(json!({ "path": p, "staged": x != " " && x != "?", "changed": y != " ", "state": if x == "?" { "new" } else if x == "D" || y == "D" { "deleted" } else if x == "A" { "added" } else if x == "R" { "renamed" } else { "modified" } }));
    }
    let log = git(
        dir,
        &["log", "-n", "30", "--pretty=format:%h%x1f%an%x1f%at%x1f%s"],
    )
    .unwrap_or_default();
    let remote = git(dir, &["remote", "get-url", "origin"])
        .unwrap_or_default()
        .trim()
        .to_string();
    // An address can carry a password; it is never shown.
    let remote = regex::Regex::new(r"//[^/@]*@")
        .unwrap()
        .replace(&remote, "//")
        .into_owned();
    Ok(
        json!({ "repo": true, "branch": branch, "files": files, "remote": remote, "log": log.lines().filter_map(|l| { let v: Vec<&str> = l.split('\u{1f}').collect(); (v.len() == 4).then(|| json!({ "hash": v[0], "author": v[1], "ts": v[2].parse::<i64>().unwrap_or(0) * 1000, "subject": v[3] })) }).collect::<Vec<_>>() }),
    )
}
pub fn git_diff(dir: &Path, file: Option<&str>, staged: bool, commit: Option<&str>) -> Res<Value> {
    if let Some(c) = commit {
        if !c.chars().all(|x| x.is_ascii_hexdigit()) {
            return Err("Not a commit".into());
        }
        return Ok(json!({ "diff": git(dir, &["show", "--no-color", "--stat", "-p", c])? }));
    }
    let mut a = vec!["diff", "--no-color"];
    if staged {
        a.push("--cached");
    }
    if let Some(f) = file {
        a.extend(["--", f]);
    }
    let mut d = git(dir, &a)?;
    if d.is_empty() && !staged {
        // A new file has no diff yet: show all of it as added.
        if let Some(t) = file
            .and_then(|f| read(dir, f).ok())
            .and_then(|v| v["text"].as_str().map(String::from))
            .filter(|_| git(dir, &["ls-files", "--error-unmatch", file.unwrap_or("")]).is_err())
        {
            d = format!(
                "+++ {}\n@@ new file @@\n{}",
                file.unwrap_or(""),
                t.lines()
                    .map(|l| format!("+{l}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
    }
    Ok(json!({ "diff": d }))
}
pub fn git_act(dir: &Path, a: &Value) -> Res<Value> {
    let f = a["file"].as_str();
    match a["act"].as_str().unwrap_or("") {
        "stage" => git(dir, &["add", "-A", "--", f.unwrap_or(".")]),
        "unstage" => git(dir, &["reset", "-q", "--", f.unwrap_or(".")])
            .or_else(|_| git(dir, &["rm", "-r", "-q", "--cached", "--", f.unwrap_or(".")])),
        "commit" => {
            let m = a["message"]
                .as_str()
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .ok_or("Write a commit message")?;
            git(dir, &["commit", "-m", m])
        }
        "init" => git(dir, &["init"]),
        "pull" => git(dir, &["pull", "--ff-only"]),
        "push" => git(dir, &["push"]),
        _ => Err("Unknown git action".into()),
    }
    .map(|o| json!({ "output": o }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_time_out_and_report() {
        let d = tempfile::tempdir().unwrap();
        let s = AtomicBool::new(false);
        let r = run(d.path(), "echo hi; exit 3", 10, &s).unwrap();
        assert_eq!(
            (r["code"].as_i64(), r["output"].as_str().unwrap().trim()),
            (Some(3), "hi")
        );
        let r = run(d.path(), "sleep 20", 1, &s).unwrap();
        assert!(r["output"].as_str().unwrap().contains("too long"));
        assert!(at(d.path(), "../x").is_err());
        assert!(at(d.path(), "a/../b").is_ok());
    }
}
