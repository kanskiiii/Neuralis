//! API keys. Windows Credential Manager on Windows; a file only the user can read elsewhere.
use crate::util::*;
use std::path::Path;

pub const STORE: &str = if cfg!(windows) {
    "Windows Credential Manager"
} else {
    "a private file in the Neuralis data folder"
};

#[cfg(windows)]
mod imp {
    use super::*;
    fn e(name: &str) -> Res<keyring::Entry> {
        keyring::Entry::new("Neuralis", name).ctx("Credential Manager")
    }
    pub fn get(_: &Path, name: &str) -> Option<String> {
        e(name).ok()?.get_password().ok()
    }
    pub fn set(_: &Path, name: &str, v: &str) -> Res<()> {
        if v.is_empty() {
            return match e(name)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(x) => Err(x.to_string()),
            };
        }
        e(name)?.set_password(v).ctx("Could not save the key")
    }
}
#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::collections::BTreeMap;
    fn load(home: &Path) -> BTreeMap<String, String> {
        std::fs::read(home.join("secrets.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn get(home: &Path, name: &str) -> Option<String> {
        load(home).remove(name)
    }
    pub fn set(home: &Path, name: &str, v: &str) -> Res<()> {
        use std::os::unix::fs::PermissionsExt;
        let mut m = load(home);
        if v.is_empty() {
            m.remove(name);
        } else {
            m.insert(name.into(), v.into());
        }
        let f = home.join("secrets.json");
        if !f.exists() {
            std::fs::write(&f, "{}").ctx("Could not save the key")?;
        }
        // The temporary file is created next to it, so the folder itself is closed to others first.
        std::fs::set_permissions(home, std::fs::Permissions::from_mode(0o700))
            .ctx("Could not protect the key file")?;
        atomic_write(&f, &serde_json::to_vec(&m).ctx("keys")?)?;
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600))
            .ctx("Could not protect the key file")
    }
}
pub use imp::{get, set};
