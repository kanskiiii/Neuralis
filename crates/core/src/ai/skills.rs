//! Agent skills: folders with a SKILL.md, from the vault and from Claude Code's own skills folder.
use crate::{extract, util::*, App};
use serde_json::{json, Value};
use std::path::PathBuf;

fn places(app: &App) -> Vec<(&'static str, PathBuf)> {
    let mut v = vec![(
        "vault",
        app.cfg.read().paths.vault.join(".neuralis").join("skills"),
    )];
    if let Some(h) = std::env::home_dir() {
        v.push(("claude", h.join(".claude/skills")));
    }
    v
}
pub fn list(app: &App) -> Vec<Value> {
    let off: Vec<String> = app
        .cfg
        .read()
        .s("/ai/skillsOff")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(String::from))
        .collect();
    let mut out = vec![];
    for (from, d) in places(app) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let f = e.path().join("SKILL.md");
            let Some((t, _)) = std::fs::read(&f).ok().and_then(|b| extract::decode(&b)) else {
                continue;
            };
            let (m, _) = extract::frontmatter(&t.replace("\r\n", "\n"));
            let name = m
                .get("name")
                .and_then(|v| v.as_str())
                .map(String::from)
                .unwrap_or_else(|| e.file_name().to_string_lossy().into_owned());
            out.push(json!({ "name": name, "description": m.get("description").and_then(|v| v.as_str()).unwrap_or(""), "from": from, "path": f, "enabled": !off.contains(&name) }));
        }
    }
    out.sort_by_key(|s| s["name"].as_str().unwrap_or("").to_lowercase());
    out
}
pub fn read(app: &App, name: &str) -> Res<String> {
    let s = list(app)
        .into_iter()
        .find(|s| s["name"] == name && s["enabled"] == true)
        .ok_or_else(|| format!("There is no enabled skill called {name}"))?;
    std::fs::read_to_string(s["path"].as_str().unwrap_or("")).ctx("Could not read the skill")
}
pub fn save(app: &App, name: &str, about: &str, body: &str) -> Res<Value> {
    let n: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let n = n.trim_matches('-').to_string();
    if n.is_empty() || about.trim().is_empty() {
        return Err("A skill needs a name and a description of when to use it".into());
    }
    let f = places(app)[0].1.join(&n).join("SKILL.md");
    atomic_write(
        &f,
        format!(
            "---\nname: {n}\ndescription: {}\n---\n\n{}\n",
            about.trim().replace('\n', " "),
            body.trim()
        )
        .as_bytes(),
    )?;
    Ok(json!({ "name": n, "path": f }))
}
/// Copies a skill folder into the vault. Only a folder with a SKILL.md is accepted.
pub fn install(app: &App, from: &str) -> Res<Value> {
    let src = PathBuf::from(from);
    if !src.join("SKILL.md").is_file() {
        return Err("That folder has no SKILL.md file".into());
    }
    let dest = places(app)[0]
        .1
        .join(src.file_name().ok_or("Choose a folder")?);
    if dest.exists() {
        return Err("A skill with this name is already installed".into());
    }
    for e in walkdir::WalkDir::new(&src)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
    {
        crate::vault::copy_verified(e.path(), &dest.join(e.path().strip_prefix(&src).unwrap()))?;
    }
    Ok(json!({ "path": dest }))
}
pub fn remove(app: &App, name: &str) -> Res<Value> {
    let s = list(app)
        .into_iter()
        .find(|s| s["name"] == name && s["from"] == "vault")
        .ok_or("Only skills stored in the vault can be removed here")?;
    let d = PathBuf::from(s["path"].as_str().unwrap_or(""))
        .parent()
        .unwrap()
        .to_path_buf();
    trash::delete(&d).ctx("Could not move the skill to the recycle bin")?;
    Ok(json!({}))
}
