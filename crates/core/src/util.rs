//! Small helpers shared by every module.
use std::path::{Component, Path, PathBuf};

pub type Res<T> = Result<T, String>;

/// Converts any error into the user-facing string the dispatcher returns.
pub trait Ctx<T> {
    fn ctx(self, what: &str) -> Res<T>;
}
impl<T, E: std::fmt::Display> Ctx<T> for Result<T, E> {
    fn ctx(self, what: &str) -> Res<T> {
        self.map_err(|e| format!("{what}: {e}"))
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d_%H%M%S").to_string()
}

pub fn rand_id(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).expect("the system random source is unavailable");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Writes through a temporary file and a rename, so a crash leaves the old or the new content, never half of it.
pub fn atomic_write(path: &Path, data: &[u8]) -> Res<()> {
    use std::io::Write;
    let dir = path.parent().ok_or("this path has no parent folder")?;
    std::fs::create_dir_all(dir).ctx("Could not create the folder")?;
    let tmp = dir.join(format!(".neuralis-{}.tmp", rand_id(6)));
    let write = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not write {}: {e}", path.display())
    })
}

pub fn hash_file(path: &Path) -> Res<String> {
    let mut f = std::fs::File::open(path).ctx("Could not open the file")?;
    let mut h = blake3::Hasher::new();
    pour(&mut f, |b| {
        h.update(b);
        Ok(())
    })
    .ctx("Could not read the file")?;
    Ok(h.finalize().to_hex()[..32].to_string())
}
/// Reads to the end in large pieces: small ones make big files several times slower.
fn pour(
    f: &mut std::fs::File,
    mut each: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::Read;
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = vec![0; (size + 1).clamp(4096, 1 << 20) as usize];
    loop {
        match f.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => each(&buf[..n])?,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}
/// Copies into a new file with the given date, reads the copy back and compares it with what was read. Returns the hash.
/// `body` is the content where it was already read. `step` hears how many bytes went through.
/// The copy stays open from the first byte to its date, because a virus scanner looks at a file each time it is opened.
pub fn copy_hashed(
    from: &Path,
    to: &Path,
    body: Option<&[u8]>,
    when: Option<std::time::SystemTime>,
    step: impl Fn(u64),
) -> std::io::Result<String> {
    use std::io::{Error, Seek, Write};
    let new = || {
        std::fs::File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(to)
    };
    let mut source = match body {
        Some(_) => None,
        None => Some(std::fs::File::open(from)?),
    };
    let mut out = new().or_else(|e| match to.parent() {
        Some(d) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(d)?;
            new()
        }
        _ => Err(e),
    })?;
    let mut run = || {
        let mut h = blake3::Hasher::new();
        let mut put = |b: &[u8]| {
            h.update(b);
            step(b.len() as u64);
            out.write_all(b)
        };
        match (&mut source, body) {
            (Some(f), _) => pour(f, put)?,
            (_, b) => put(b.unwrap_or_default())?,
        }
        let mut copy = blake3::Hasher::new();
        out.rewind()?;
        pour(&mut out, |b| {
            copy.update(b);
            Ok(())
        })?;
        let hash = h.finalize();
        if hash != copy.finalize() {
            return Err(Error::other(
                "the copy did not match the original",
            ));
        }
        if let Some(t) = when {
            let _ = out.set_modified(t);
        }
        Ok(hash.to_hex()[..32].to_string())
    };
    let done = run();
    drop(out);
    done.inspect_err(|_| drop(std::fs::remove_file(to)))
}

pub fn hash_bytes(b: &[u8]) -> String {
    blake3::hash(b).to_hex()[..32].to_string()
}

/// Resolves `.` and `..` without touching the disk, so the result can be checked against allowed folders.
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// True when `p` is inside `root`, following symlinks for the part of `p` that already exists.
pub fn inside(p: &Path, root: &Path) -> bool {
    let p = normalize(p);
    let root = normalize(root);
    if !p.starts_with(&root) {
        return false;
    }
    let mut probe = p.as_path();
    while !probe.exists() {
        match probe.parent() {
            Some(x) => probe = x,
            None => return true,
        }
    }
    match (probe.canonicalize(), root.canonicalize()) {
        (Ok(a), Ok(b)) => a.starts_with(&b) || b.starts_with(&a) && probe != p,
        _ => true,
    }
}

/// Turns a title into a file name every operating system accepts.
pub fn safe_name(s: &str) -> String {
    let t: String = s
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.trim_matches(['.', ' ']).chars().take(120).collect();
    let up = t.split('.').next().unwrap_or("").to_uppercase();
    let reserved = matches!(up.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (up.len() == 4
            && (up.starts_with("COM") || up.starts_with("LPT"))
            && up.as_bytes()[3].is_ascii_digit());
    match (t.is_empty(), reserved) {
        (true, _) => "Untitled".into(),
        (_, true) => format!("{t}_"),
        _ => t,
    }
}

/// `name.ext`, then `name 2.ext`, ... until nothing is at the path.
pub fn unique_path(p: &Path) -> PathBuf {
    if !p.exists() {
        return p.to_path_buf();
    }
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|i| p.with_file_name(format!("{stem} {i}{ext}")))
        .find(|c| !c.exists())
        .unwrap()
}

pub fn clip(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", s[..i].trim_end()),
        None => s.to_string(),
    }
}

pub fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// A child process that never flashes a console window on Windows.
pub fn command(program: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut c = std::process::Command::new(find_program(program).unwrap_or_else(|| program.into()));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Finds a program on PATH, including `.cmd` shims on Windows and the usual per-user install folders.
pub fn find_program(name: &str) -> Option<PathBuf> {
    let direct = Path::new(name);
    if direct.components().count() > 1 {
        return direct.exists().then(|| direct.to_path_buf());
    }
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(h) = std::env::home_dir() {
        dirs.push(h.join(".local/bin"));
        dirs.push(h.join(".claude/local"));
        dirs.push(h.join("AppData/Roaming/npm"));
    }
    let exts: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ".com"]
    } else {
        &[""]
    };
    dirs.iter()
        .flat_map(|d| exts.iter().map(move |e| d.join(format!("{name}{e}"))))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copies_are_whole_dated_and_never_overwrite() {
        let d = tempfile::tempdir().unwrap();
        let from = d.path().join("a.bin");
        let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        for (n, size) in [0usize, 5, 3 << 20].into_iter().enumerate() {
            let b: Vec<u8> = (0..size).map(|i| (i * 7 % 251) as u8).collect();
            std::fs::write(&from, &b).unwrap();
            for body in [None, Some(b.as_slice())] {
                let to = d.path().join(format!("new {n} {}/deep/b.bin", body.is_some()));
                let h = copy_hashed(&from, &to, body, Some(when), |_| {}).unwrap();
                assert_eq!(h, hash_bytes(&b));
                assert_eq!(std::fs::read(&to).unwrap(), b);
                assert_eq!(to.metadata().unwrap().modified().unwrap(), when);
                let again = copy_hashed(&from, &to, body, None, |_| {}).unwrap_err();
                assert_eq!(again.kind(), std::io::ErrorKind::AlreadyExists);
                assert!(to.exists());
            }
        }
    }
    #[test]
    fn names_and_paths() {
        assert_eq!(safe_name("a/b: c?"), "a b c");
        assert_eq!(safe_name("CON"), "CON_");
        assert_eq!(safe_name(" .. "), "Untitled");
        let d = tempfile::tempdir().unwrap();
        assert!(inside(&d.path().join("x/y.md"), d.path()));
        assert!(!inside(&d.path().join("../y.md"), d.path()));
        atomic_write(&d.path().join("a/b.txt"), b"hi").unwrap();
        assert_eq!(std::fs::read(d.path().join("a/b.txt")).unwrap(), b"hi");
        assert_eq!(
            unique_path(&d.path().join("a/b.txt")),
            d.path().join("a/b 2.txt")
        );
    }
    #[cfg(unix)]
    #[test]
    fn symlink_escape_is_outside() {
        let d = tempfile::tempdir().unwrap();
        let o = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(o.path(), d.path().join("l")).unwrap();
        assert!(!inside(&d.path().join("l/secret.md"), d.path()));
    }
}
