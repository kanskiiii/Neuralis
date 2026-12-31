//! Neuralis core: everything the app does, reachable through one entry point, `App::call`.
//! The desktop shell, the command line, the local API and the tests all use it.
pub mod ai;
pub mod backup;
pub mod config;
pub mod db;
pub mod dev;
pub mod extract;
pub mod graph;
pub mod groups;
pub mod http;
pub mod index;
pub mod insight;
pub mod layout;
pub mod rpc;
pub mod search;
pub mod secrets;
mod shapes;
pub mod store;
pub mod util;
pub mod vault;

use parking_lot::{Mutex, RwLock};
use rusqlite::params;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use util::*;

type Listener = Box<dyn Fn(&str, &Value) + Send + Sync>;

pub struct App {
    pub cfg: RwLock<config::Config>,
    pub db: db::Db,
    pub graph: RwLock<graph::Graph>,
    pub terms: RwLock<graph::Terms>,
    pub(crate) graph_lock: Mutex<()>,
    pub(crate) index_lock: Mutex<()>,
    listeners: RwLock<Vec<Listener>>,
    tasks: Mutex<Vec<Value>>,
    next: AtomicU64,
    watcher: Mutex<Option<mpsc::Sender<index::Job>>>,
    /// How many imports run. What the watcher sees meanwhile waits, because the import reads those files itself.
    pub(crate) importing: AtomicUsize,
    pub ai: ai::State,
    pub dev: dev::State,
    pub http: Mutex<Option<http::Server>>,
    pub started: i64,
}

impl App {
    /// Opens the data folder. `live` starts watching the disk, scheduled backups and the local AI server.
    pub fn open(home: &Path, live: bool) -> Res<Arc<App>> {
        let mut cfg = config::Config::load(home)?;
        if cfg.paths.database.as_os_str().is_empty() {
            let docs = std::env::home_dir()
                .map(|h| h.join("Documents"))
                .unwrap_or_else(|| home.into());
            cfg.paths = config::Paths::defaults(&docs.join("Neuralis Vault"), home);
        }
        store::finish_pending_moves(&mut cfg)?;
        let db = db::Db::open(&cfg.db_file(), &cfg.index_file())?;
        let app = Arc::new(App {
            cfg: RwLock::new(cfg),
            db,
            graph: Default::default(),
            terms: Default::default(),
            graph_lock: Default::default(),
            index_lock: Default::default(),
            listeners: Default::default(),
            tasks: Default::default(),
            next: AtomicU64::new(1),
            watcher: Default::default(),
            importing: Default::default(),
            ai: Default::default(),
            dev: Default::default(),
            http: Default::default(),
            started: now(),
        });
        index::load_terms(&app)?;
        graph::refresh(&app, Some(false), "start")?;
        if live {
            let tx = index::watch(&app);
            let _ = tx.send(index::Job::Roots);
            *app.watcher.lock() = Some(tx);
            backup::schedule(&app);
            ai::mcp_client::connect_enabled(&app);
        }
        Ok(app)
    }
    /// Tells the watcher that the list of folders changed.
    pub fn rewatch(&self) {
        if let Some(t) = &*self.watcher.lock() {
            let _ = t.send(index::Job::Roots);
        }
    }
    pub fn listen(&self, f: impl Fn(&str, &Value) + Send + Sync + 'static) {
        self.listeners.write().push(Box::new(f));
    }
    pub fn emit(&self, topic: &str, v: Value) {
        self.listeners.read().iter().for_each(|f| f(topic, &v));
    }
    pub fn uid(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    /// Records something that really happened and shows it in the brain.
    #[allow(clippy::too_many_arguments)]
    pub fn event(
        &self,
        ty: &str,
        cat: &str,
        file: Option<i64>,
        name: &str,
        related: Value,
        source: &str,
        text: &str,
        status: &str,
        n: i64,
    ) {
        let ts = now();
        let c = self.db.w();
        let r = c.execute("INSERT INTO events(ts,type,cat,file,name,related,source,text,status,n) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)", params![ts, ty, cat, file, name, related.to_string(), source, text, status, n]);
        let id = c.last_insert_rowid();
        drop(c);
        if let Err(e) = r {
            eprintln!("could not record an event: {e}");
        }
        self.emit("event", json!({ "id": id, "ts": ts, "type": ty, "cat": cat, "file": file, "name": name, "related": related, "source": source, "text": text, "status": status, "n": n }));
    }

    pub fn task(&self, title: &str, total: usize) -> Task<'_> {
        self.begin(json!({ "title": title, "total": total }))
    }
    /// A task whose steps can be followed: `look`, `copy`, `read`, `connect`, then `done`. `job` is `import`, `copy`, `move` or `scan`.
    pub fn job(&self, job: &str, title: &str) -> Task<'_> {
        self.begin(json!({ "title": title, "total": 0, "job": job, "step": "look", "since": now() }))
    }
    fn begin(&self, mut v: Value) -> Task<'_> {
        let id = self.uid();
        config::merge(
            &mut v,
            &json!({ "id": id, "done": 0, "status": "running", "text": "", "started": now() }),
        );
        let mut t = self.tasks.lock();
        t.push(v.clone());
        let extra = t.len().saturating_sub(60);
        t.drain(..extra);
        drop(t);
        self.emit("task", v);
        Task {
            app: self,
            id,
            closed: AtomicBool::new(false),
            told: Mutex::new(Instant::now()),
        }
    }
    fn update_task(&self, id: u64, f: impl FnOnce(&mut Value)) {
        let mut t = self.tasks.lock();
        if let Some(x) = t.iter_mut().find(|x| x["id"] == id) {
            f(x);
            let v = x.clone();
            drop(t);
            self.emit("task", v);
        }
    }
    pub fn tasks(&self) -> Vec<Value> {
        self.tasks.lock().clone()
    }
}

/// Keeps the watcher waiting while it lives.
pub(crate) struct Quiet<'a>(&'a App);
impl<'a> Quiet<'a> {
    pub fn new(app: &'a App) -> Self {
        app.importing.fetch_add(1, Ordering::SeqCst);
        Quiet(app)
    }
}
impl Drop for Quiet<'_> {
    fn drop(&mut self) {
        self.0.importing.fetch_sub(1, Ordering::SeqCst);
    }
}

pub struct Task<'a> {
    app: &'a App,
    id: u64,
    closed: AtomicBool,
    told: Mutex<Instant>,
}
impl Task<'_> {
    pub fn step(&self, step: &str, total: usize, file: &str) {
        self.app.update_task(self.id, |t| {
            t["step"] = json!(step);
            t["since"] = json!(now());
            t["done"] = json!(0);
            t["part"] = Value::Null;
            t["total"] = json!(total);
            t["file"] = json!(file);
        });
    }
    /// Progress with the file it is at, ten times a second at most.
    /// `part` is how much of the work is done, from 0 to 1, where files differ a lot in size.
    pub fn at(&self, done: usize, file: &str, part: Option<f64>) {
        let Some(mut told) = self.told.try_lock() else {
            return;
        };
        if told.elapsed() > Duration::from_millis(100) {
            *told = Instant::now();
            self.app.update_task(self.id, |t| {
                t["done"] = json!(done);
                t["file"] = json!(file);
                t["part"] = json!(part);
            });
        }
    }
    pub fn progress(&self, done: usize) {
        self.app.update_task(self.id, |t| t["done"] = json!(done));
    }
    pub fn done(&self, status: &str, text: &str) {
        self.closed.store(true, Ordering::Relaxed);
        self.app.update_task(self.id, |t| {
            t["status"] = json!(status);
            t["text"] = json!(text);
            t["ended"] = json!(now());
            if t["step"].is_string() {
                t["step"] = json!("done");
            }
            if status == "ok" {
                t["done"] = t["total"].clone();
            }
        });
    }
}
impl Drop for Task<'_> {
    fn drop(&mut self) {
        if !self.closed.load(Ordering::Relaxed) {
            self.done("error", "Stopped before it finished");
        }
    }
}
