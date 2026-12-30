//! AI: providers, conversations, coding agents, tools and permissions.
pub mod agents;
pub mod chat;
pub mod mcp_client;
pub mod mcp_server;
pub mod providers;
pub mod skills;
pub mod tools;

use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

#[derive(Default)]
pub struct State {
    /// Conversations that are working right now, with their stop switches.
    pub running: Mutex<HashMap<i64, Arc<AtomicBool>>>,
    pub approvals: Mutex<HashMap<String, (Value, mpsc::Sender<Value>)>>,
    /// Tools the user allowed for the rest of a conversation.
    pub allowed: Mutex<HashSet<(i64, String)>>,
    pub agents: Mutex<HashMap<i64, Arc<agents::Agent>>>,
    pub mcp: Mutex<HashMap<String, Arc<mcp_client::Conn>>>,
    pub mcp_errors: Mutex<HashMap<String, String>>,
    pub view: Mutex<Value>,
}

impl crate::App {
    /// Shows an approval request and waits for the answer. None when the conversation was stopped.
    pub fn ask(&self, conv: i64, stop: &AtomicBool, mut req: Value) -> Option<Value> {
        let id = crate::util::rand_id(8);
        req["id"] = json!(id);
        req["conv"] = json!(conv);
        req["ts"] = json!(crate::util::now());
        let (tx, rx) = mpsc::channel();
        self.ai
            .approvals
            .lock()
            .insert(id.clone(), (req.clone(), tx));
        self.emit("approval", req);
        let out = loop {
            match rx.recv_timeout(std::time::Duration::from_millis(150)) {
                Ok(v) => break Some(v),
                Err(mpsc::RecvTimeoutError::Disconnected) => break None,
                Err(_) if stop.load(std::sync::atomic::Ordering::Relaxed) => break None,
                Err(_) => {}
            }
        };
        self.ai.approvals.lock().remove(&id);
        self.emit("approval_done", json!({ "id": id, "conv": conv }));
        out
    }
    pub fn answer(&self, id: &str, v: Value) -> crate::util::Res<Value> {
        let a = self.ai.approvals.lock();
        let (_, tx) = a
            .get(id)
            .ok_or("This request was already answered or stopped")?;
        tx.send(v)
            .map_err(|_| "This request is no longer waiting".to_string())?;
        Ok(json!({}))
    }
}
