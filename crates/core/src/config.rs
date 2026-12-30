//! `config.json`: where things are stored, plus every user setting. Lives outside the vault.
use crate::util::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Paths {
    pub vault: PathBuf,
    pub notes: PathBuf,
    pub imports: PathBuf,
    pub attachments: PathBuf,
    pub database: PathBuf,
    pub index: PathBuf,
    pub cache: PathBuf,
    pub backup: PathBuf,
    pub export: PathBuf,
}
pub const PATH_KEYS: [&str; 9] = [
    "vault",
    "notes",
    "imports",
    "attachments",
    "database",
    "index",
    "cache",
    "backup",
    "export",
];

impl Paths {
    pub fn defaults(vault: &Path, home: &Path) -> Self {
        let beside = vault.parent().unwrap_or(vault);
        Paths {
            vault: vault.into(),
            notes: vault.join("Notes"),
            imports: vault.join("Imported"),
            attachments: vault.join("Attachments"),
            database: home.join("Database"),
            index: home.join("Index"),
            cache: home.join("Cache"),
            backup: beside.join("Neuralis Backups"),
            export: beside.join("Neuralis Exports"),
        }
    }
    pub fn get(&self, k: &str) -> Option<&PathBuf> {
        Some(match k {
            "vault" => &self.vault,
            "notes" => &self.notes,
            "imports" => &self.imports,
            "attachments" => &self.attachments,
            "database" => &self.database,
            "index" => &self.index,
            "cache" => &self.cache,
            "backup" => &self.backup,
            "export" => &self.export,
            _ => return None,
        })
    }
    pub fn set(&mut self, k: &str, v: PathBuf) {
        match k {
            "vault" => self.vault = v,
            "notes" => self.notes = v,
            "imports" => self.imports = v,
            "attachments" => self.attachments = v,
            "database" => self.database = v,
            "index" => self.index = v,
            "cache" => self.cache = v,
            "backup" => self.backup = v,
            "export" => self.export = v,
            _ => {}
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub ready: bool,
    pub paths: Paths,
    pub settings: Value,
    #[serde(skip)]
    pub home: PathBuf,
}

pub fn home_dir() -> PathBuf {
    if let Some(h) = std::env::var_os("NEURALIS_HOME") {
        return h.into();
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from)
    };
    base.or_else(|| std::env::home_dir().map(|h| h.join(".local/share")))
        .unwrap_or_else(|| ".".into())
        .join("Neuralis")
}

impl Config {
    pub fn load(home: &Path) -> Res<Self> {
        std::fs::create_dir_all(home).ctx("Could not create the Neuralis data folder")?;
        let file = home.join("config.json");
        let mut c: Config = match std::fs::read(&file) {
            Ok(b) => match serde_json::from_slice(&b) {
                Ok(c) => c,
                Err(e) => {
                    // Keep the unreadable file so nothing the user configured is lost.
                    let kept = home.join(format!("config-unreadable-{}.json", stamp()));
                    std::fs::rename(&file, &kept)
                        .ctx("Could not set the damaged settings file aside")?;
                    return Err(format!("The settings file could not be read ({e}). It was kept as {}. Start again to use defaults.", kept.display()));
                }
            },
            Err(_) => Config::default(),
        };
        let mut s = default_settings();
        // Settings from before the redesign describe a look that no longer exists, so the look starts fresh.
        if c.settings["graph3d"].is_object() && c.settings["graph3d"]["mode"].is_null() {
            for (at, k) in [
                ("", "theme"),
                ("", "graph3d"),
                ("", "graph2d"),
                ("/appearance", "accent"),
            ] {
                if let Some(o) = c.settings.pointer_mut(at).and_then(|v| v.as_object_mut()) {
                    o.remove(k);
                }
            }
        }
        merge(&mut s, &c.settings);
        c.settings = s;
        c.home = home.into();
        Ok(c)
    }
    pub fn save(&self) -> Res<()> {
        atomic_write(
            &self.home.join("config.json"),
            &serde_json::to_vec_pretty(self).ctx("settings")?,
        )
    }
    pub fn s(&self, ptr: &str) -> &Value {
        self.settings.pointer(ptr).unwrap_or(&Value::Null)
    }
    pub fn db_file(&self) -> PathBuf {
        self.paths.database.join("neuralis.db")
    }
    pub fn index_file(&self) -> PathBuf {
        self.paths.index.join("index.db")
    }
}

/// Deep merge; `b` wins. A `null` in `b` removes the key.
pub fn merge(a: &mut Value, b: &Value) {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                if v.is_null() {
                    a.shift_remove(k);
                } else {
                    merge(a.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
        }
        (a, b) if !b.is_null() => *a = b.clone(),
        _ => {}
    }
}

pub fn default_settings() -> Value {
    json!({
        "general": { "startView": "home", "language": "en", "confirmDelete": true, "updateLinksOnRename": true, "checkUpdates": true },
        "appearance": { "glass": "liquid", "blur": 28, "opacity": 0.52, "accent": "#e9edf3", "fontSize": 13.5, "editorFont": "sans", "editorSize": 15.5, "reducedMotion": false, "hints": true },
        "theme": { "id": "black", "effects": true, "effect": "auto", "density": 1.0, "speed": 1.0, "brightness": 1.0, "contrast": 1.0, "custom": { "bg": "#010605", "ambient": "#12664e", "particle": "#cfe9de" } },
        "graph3d": { "mode": "organic", "arrange": "auto", "nodeSize": 1.0, "shape": "auto", "material": "auto", "links": 0.6, "thick": 1.0, "curve": 0.5, "glow": 0.5, "light": 1.0, "reflect": 0.6, "cluster": "auto", "shell": 0.75, "depth": 0.5, "fov": 42, "spread": 1.0, "speed": 1.0, "spin": true, "multi": false, "autoRotate": 0.25, "damping": 0.08, "labels": true },
        "graph2d": { "mode": "radiant", "arrange": "auto", "nodeSize": 1.0, "shape": "auto", "material": "auto", "links": 0.6, "thick": 1.0, "spread": 1.0, "curve": 0.25, "glow": 0.5, "light": 1.0, "reflect": 0.4, "cluster": "auto", "shell": 0.5, "labels": true },
        "graph": {
            "colorBy": "cluster",
            "kindColors": { "note": "#5cc8ff", "image": "#a98bff", "project": "#ff9d4d", "research": "#3fe0c5", "code": "#6fe38a", "document": "#dfe9ff", "data": "#ffd166", "web": "#ff8fb1", "folder": "#8d9bb5", "other": "#7f8aa3" },
            "show": { "folder": true, "link": true, "reference": true, "tag": true, "name": true, "similar": true, "meta": true, "project": true, "user": true, "ai": true, "suggested": true },
            "folders": true, "isolateDim": 0.32, "density": 1.0, "sizeBy": "links", "palette": "mono", "customPalette": ["#1f6dff", "#ee2470", "#00b87c", "#7f3dff", "#e98a00", "#e53a1a"],
            "linkColor": "node", "recentDays": 3, "comets": true, "cometRate": 1.0,
            "linkColors": { "direct": "#1f6dff", "semantic": "#8a3ffc", "topic": "#12b35f", "structure": "#e8770c", "active": "#0fc4dc", "problem": "#f0203c" }
        },
        "looks": [],
        "spine": { "autoFolders": true, "hidden": [] },
        "activity": {
            "enabled": true, "intensity": 0.8, "speed": 1.0, "size": 1.0, "duration": 1.0, "glow": 0.8, "frequency": 1.0, "count": 5, "retentionDays": 365,
            "colors": { "modified": "#4d8dff", "connected": "#41e0f0", "ai": "#b07bff", "indexed": "#54e08a", "imported": "#ff9d4d", "error": "#ff5a5f" },
            "categories": { "files": true, "imports": true, "ai": true, "connections": true, "indexing": true, "errors": true, "groups": true }
        },
        "files": { "autosaveMs": 700, "versions": true, "maxVersions": 60, "deleteToTrash": true },
        "import": { "mode": "index", "skipDuplicates": true, "watch": true },
        "indexing": { "ignore": [".git", "node_modules", "target", ".obsidian", ".trash", "__pycache__", ".venv", ".idea", ".vs", "$RECYCLE.BIN", "System Volume Information"], "maxTextMb": 8, "similarity": 0.2, "neighbors": 4 },
        "ai": {
            "defaultProvider": "claude-code", "defaultModel": "", "defaultEffort": "", "taskModels": {}, "confirmWrites": true, "confirmCommands": true, "maxSteps": 24, "contextFiles": 6, "contextChars": 24000, "rag": true,
            "providers": {
                "claude-code": { "enabled": true, "command": "claude", "timeout": 600 },
                "anthropic": { "enabled": true, "base": "https://api.anthropic.com", "model": "", "maxTokens": 8192, "timeout": 300 },
                "openai": { "enabled": true, "base": "https://api.openai.com/v1", "model": "", "maxTokens": 8192, "timeout": 300 },
                "ollama": { "enabled": true, "base": "http://127.0.0.1:11434", "model": "", "maxTokens": 4096, "timeout": 600 },
                "codex": { "enabled": true, "command": "codex", "timeout": 600 },
                "custom": { "enabled": false, "base": "", "model": "", "maxTokens": 4096, "timeout": 300 }
            },
            "assistant": { "enabled": true, "level": 4, "delete": false },
            "clients": [], "mcpServers": [], "customTools": [], "skillsOff": []
        },
        "mcp": { "http": false, "port": 47821 },
        "backup": { "auto": true, "everyHours": 24, "keep": 10, "includeFiles": true },
        "keys": {},
        "performance": { "bloom": true, "pixelRatio": 1.5, "samples": 4, "maxEdges": 60000, "fpsCap": 0, "lowPower": false, "lod": true },
        "ui": {}
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merge_and_reload() {
        let mut a = json!({"a": {"b": 1, "c": 2}});
        merge(&mut a, &json!({"a": {"b": 5, "c": null}, "d": [1]}));
        assert_eq!(a, json!({"a": {"b": 5}, "d": [1]}));
        let d = tempfile::tempdir().unwrap();
        let mut c = Config::load(d.path()).unwrap();
        merge(&mut c.settings, &json!({"theme": {"id": "aurora"}}));
        c.save().unwrap();
        let c = Config::load(d.path()).unwrap();
        assert_eq!(c.s("/theme/id"), "aurora");
        let old = json!({"theme": {"id": "space"}, "graph3d": {"style": "brain"}, "general": {"confirmDelete": false}});
        let o = Config {
            settings: old,
            ..Default::default()
        };
        std::fs::write(
            d.path().join("config.json"),
            serde_json::to_vec(&o).unwrap(),
        )
        .unwrap();
        let c2 = Config::load(d.path()).unwrap();
        assert_eq!(c2.s("/theme/id"), "black");
        assert_eq!(c2.s("/general/confirmDelete"), false);
        assert_eq!(c.s("/backup/keep"), 10);
        std::fs::write(d.path().join("config.json"), "{broken").unwrap();
        assert!(Config::load(d.path()).is_err());
        assert!(Config::load(d.path()).is_ok());
    }
}
