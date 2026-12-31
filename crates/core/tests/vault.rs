//! End-to-end checks on real files in a temporary folder.
use neuralis_core::{
    ai::{mcp_server, tools},
    http, rpc, App,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

struct T {
    dir: tempfile::TempDir,
    app: Arc<App>,
}
fn put(p: &Path, s: impl AsRef<[u8]>) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}
impl T {
    fn new(live: bool) -> T {
        std::env::set_var("NEURALIS_NO_TRASH", "1");
        // The app stores full paths, and TEMP can be a short one such as RUNNER~1.
        let tmp = neuralis_core::vault::strip_unc(std::env::temp_dir().canonicalize().unwrap());
        let dir = tempfile::tempdir_in(tmp).unwrap();
        let app = App::open(&dir.path().join("home"), live).unwrap();
        let t = T { dir, app };
        // The way people type it: a trailing separator must not matter.
        t.ok(
            "app.setup",
            json!({ "vault": format!("{}{}", t.v(""), std::path::MAIN_SEPARATOR) }),
        );
        t
    }
    fn v(&self, p: &str) -> String {
        self.dir
            .path()
            .join("vault")
            .join(p)
            .components()
            .collect::<PathBuf>()
            .to_string_lossy()
            .into_owned()
    }
    fn call(&self, c: &str, a: Value) -> Result<Value, String> {
        rpc::call(&self.app, c, &a)
    }
    #[track_caller]
    fn ok(&self, c: &str, a: Value) -> Value {
        self.call(c, a).unwrap_or_else(|e| panic!("{c}: {e}"))
    }
    fn id(&self, n: &str) -> i64 {
        self.ok("file.find", json!({ "key": n }))["id"]
            .as_i64()
            .unwrap()
    }
    fn edge(&self, a: &str, b: &str, k: &str) -> bool {
        let id = self.id(a);
        self.ok("node.relations", json!({ "id": id }))["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["name"] == b && x["kind"] == k)
    }
    fn wait(&self, what: &str, f: impl Fn() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(12), "timed out: {what}");
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}

#[test]
fn notes_links_rename_versions_delete() {
    let t = T::new(false);
    let a = t.ok(
        "file.create",
        json!({ "title": "Alpha", "content": "# Alpha\nSee [[Beta]] and [[Missing]] #topic" }),
    )["id"]
        .as_i64()
        .unwrap();
    let b = t.ok(
        "file.create",
        json!({ "title": "Beta", "content": "Beta body #topic" }),
    )["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        t.ok("file.create", json!({ "title": "Report.pdf" }))["name"],
        "Report.pdf.md"
    ); // never an empty, broken PDF
    assert_eq!(
        t.ok("file.create", json!({ "title": "tool.py" }))["name"],
        "tool.py"
    );
    for n in ["Report.pdf.md", "tool.py"] {
        let id = t.ok("file.find", json!({ "key": n }))["id"].clone();
        t.ok("file.delete", json!({ "id": id }));
    }
    assert!(t.edge("Alpha.md", "Beta.md", "link") && t.edge("Beta.md", "Alpha.md", "tag"));
    assert_eq!(t.ok("gaps", json!({}))["broken"][0]["target"], "Missing");
    // Renaming keeps the identity and repairs the link.
    let r = t.ok("file.move", json!({ "id": b, "name": "Gamma" }));
    assert_eq!((r["updated"].as_i64(), t.id("Gamma.md")), (Some(1), b));
    assert!(t.ok("file.read", json!({ "id": a }))["text"]
        .as_str()
        .unwrap()
        .contains("[[Gamma]]"));
    assert!(t.edge("Alpha.md", "Gamma.md", "link"));
    // Conflicts are refused, earlier content can come back.
    let f = t.ok("file.read", json!({ "id": b }));
    std::fs::write(t.v("Notes/Gamma.md"), "changed elsewhere").unwrap();
    assert!(t
        .call(
            "file.write",
            json!({ "id": b, "text": "mine", "base": f["hash"] })
        )
        .unwrap_err()
        .starts_with("CONFLICT"));
    let f = t.ok("file.read", json!({ "id": b }));
    t.ok(
        "file.write",
        json!({ "id": b, "text": "mine", "base": f["hash"] }),
    );
    let v = t.ok("file.versions", json!({ "id": b }));
    let old = v
        .as_array()
        .unwrap()
        .iter()
        .find(|x| t.ok("file.version", json!({ "id": x["id"] }))["text"] == "changed elsewhere")
        .unwrap()["id"]
        .clone();
    t.ok("file.delete", json!({ "id": b }));
    assert!(t.call("file.read", json!({ "id": b })).is_err());
    assert!(t
        .ok("file.deleted", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["path"] == t.v("Notes/Gamma.md")));
    t.ok("file.restore", json!({ "id": old }));
    assert_eq!(
        std::fs::read_to_string(t.v("Notes/Gamma.md")).unwrap(),
        "changed elsewhere"
    );
    assert_eq!(t.app.db.check().unwrap(), "ok");
}

#[test]
fn line_endings_and_encodings_survive_editing() {
    let t = T::new(false);
    put(Path::new(&t.v("w.txt")), "\u{feff}one\r\ntwo\r\n");
    put(Path::new(&t.v("pl.txt")), b"za\xbf\xf3\xb3\xe6");
    t.ok("root.scan", json!({}));
    let f = t.ok("file.read", json!({ "id": t.id("w.txt") }));
    assert_eq!(f["text"], "one\ntwo\n");
    t.ok(
        "file.write",
        json!({ "id": f["id"], "text": "one\nTWO\n", "base": f["hash"] }),
    );
    assert_eq!(
        std::fs::read(t.v("w.txt")).unwrap(),
        "\u{feff}one\r\nTWO\r\n".as_bytes()
    );
    assert_eq!(
        t.ok("file.read", json!({ "id": t.id("pl.txt") }))["text"],
        "zażółć"
    );
    assert!(t
        .call("file.write", json!({ "id": t.id("pl.txt"), "text": "x" }))
        .is_err());
}

#[test]
fn import_modes_keep_originals_and_find_duplicates() {
    let t = T::new(false);
    let src = t.dir.path().join("src");
    put(&src.join("a/one.md"), "# One\nkernel memory paging");
    put(&src.join("a/two.json"), "{\"k\":1}");
    put(&src.join("b/copy.md"), "# One\nkernel memory paging");
    put(&src.join("node_modules/x.js"), "x");
    put(&src.join("blob.xyz"), [0u8, 1, 2]);
    let p = json!([src]);
    let v = t.ok("import.preview", json!({ "paths": p }));
    assert_eq!(
        (v["files"].as_i64(), v["ignoredCount"].as_i64()),
        (Some(4), Some(1))
    );
    let r = t.ok("import.run", json!({ "paths": p, "mode": "copy" }));
    assert_eq!(
        (r["added"].as_i64(), r["duplicates"].as_i64()),
        (Some(3), Some(1))
    );
    assert!(src.join("a/one.md").exists());
    let r = t.ok("import.run", json!({ "paths": p, "mode": "copy" }));
    assert_eq!(
        (r["added"].as_i64(), r["duplicates"].as_i64()),
        (Some(0), Some(4))
    );
    // Indexing in place changes nothing on disk; unknown formats still appear.
    let r = t.ok("import.run", json!({ "paths": p, "mode": "index" }));
    assert_eq!(r["added"], 4);
    assert!(t.id("blob.xyz") > 0);
    let d = t.ok("duplicates", json!({}));
    assert_eq!(d["same"].as_array().unwrap().len(), 3);
    let root = t.ok("overview", json!({}))["roots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "linked")
        .unwrap()["id"]
        .clone();
    t.ok("root.disconnect", json!({ "id": root }));
    assert!(src.join("a/one.md").exists());
    let r = t.ok(
        "import.run",
        json!({ "paths": [src.join("b")], "mode": "move", "skipDuplicates": false }),
    );
    assert_eq!(r["added"], 1);
    assert!(!src.join("b/copy.md").exists());
}

/// A folder that was copied into the vault is looked at again by "Scan all", without importing it once more.
#[test]
fn scanning_brings_what_is_new_in_copied_folders() {
    let t = T::new(false);
    let src = t.dir.path().join("src");
    put(&src.join("a/one.md"), "# One\nfirst");
    put(&src.join("two.md"), "# Two\nsecond");
    put(&src.join("three.md"), "# Three\nthird");
    let p = json!([src]);
    t.ok("import.run", json!({ "paths": p, "mode": "copy" }));
    let sum = |k: &str, r: &Value| -> u64 {
        r.as_array().unwrap().iter().filter_map(|x| x[k].as_u64()).sum()
    };
    let r = t.ok("root.scan", json!({}));
    assert_eq!((sum("added", &r), sum("changed", &r)), (0, 0), "{r}");

    put(&src.join("a/new.md"), "# New\nfresh");
    put(&src.join("two.md"), "# Two\nsecond, written again");
    // The copy of three.md was edited in the vault, and the original changed as well.
    let mine = t.id("three.md");
    t.ok("file.write", json!({ "id": mine, "text": "# Three\nmy words" }));
    put(&src.join("three.md"), "# Three\nother words here");
    std::fs::remove_file(src.join("a/one.md")).unwrap();
    let r = t.ok("root.scan", json!({}));
    assert!(t.id("new.md") > 0);
    let text = |n: &str| t.ok("file.read", json!({ "id": t.id(n) }))["text"].as_str().unwrap().to_string();
    assert!(text("two.md").contains("written again"));
    assert!(text("three.md").contains("my words"), "your own words are never overwritten");
    assert!(text("three 2.md").contains("other words"));
    assert!(t.id("one.md") > 0, "a copy stays when the original is deleted");
    assert_eq!((sum("added", &r), sum("changed", &r)), (2, 1), "{r}");
    // The words that were replaced can be brought back.
    let two = t.id("two.md");
    assert!(!t.ok("file.versions", json!({ "id": two })).as_array().unwrap().is_empty());
    let r = t.ok("root.scan", json!({}));
    assert_eq!((sum("added", &r), sum("changed", &r)), (0, 0), "{r}");

    // Forgetting the folder leaves the copies alone.
    let o = t.ok("overview", json!({}));
    assert_eq!(o["sources"].as_array().unwrap().len(), 1, "{o}");
    t.ok("source.forget", json!({ "path": o["sources"][0]["path"] }));
    put(&src.join("late.md"), "# Late");
    t.ok("root.scan", json!({}));
    assert!(t.call("file.find", json!({ "key": "late.md" })).is_err());
    assert!(t.id("two.md") > 0);
}

/// Folders imported by a version that did not remember them are not read again, and are followed from then on.
#[test]
fn importing_what_is_already_there_reads_nothing() {
    let t = T::new(false);
    let src = t.dir.path().join("src");
    for n in ["one.md", "two.md", "empty.md"] {
        put(&src.join(n), if n == "empty.md" { "" } else { n });
    }
    let p = json!([src]);
    let run = || {
        let r = t.ok("import.run", json!({ "paths": p, "mode": "copy" }));
        (r["added"].as_i64().unwrap(), r["duplicates"].as_i64().unwrap())
    };
    assert_eq!(run(), (3, 0));
    t.ok("source.forget", json!({ "path": t.ok("overview", json!({}))["sources"][0]["path"] }));
    assert_eq!(run(), (0, 3));
    assert_eq!(t.ok("overview", json!({}))["sources"].as_array().unwrap().len(), 1);
    // Same size, other words and another date: it has to come in.
    t.ok("source.forget", json!({ "path": t.ok("overview", json!({}))["sources"][0]["path"] }));
    std::thread::sleep(std::time::Duration::from_millis(20));
    put(&src.join("one.md"), "ONE.MD");
    assert_eq!(run(), (1, 2));
    assert!(t.id("one 2.md") > 0);
}

/// A connected folder that is away for a moment, such as a drive that was unplugged, keeps its documents.
#[test]
fn a_folder_inside_the_vault_that_is_away_keeps_its_documents() {
    let t = T::new(false);
    let sub = std::path::PathBuf::from(t.v("linked"));
    put(&sub.join("kept.md"), "# Kept");
    t.app.db.w().execute("INSERT INTO roots(path,name,kind,watch) VALUES(?1,'linked','linked',0)", [sub.to_str().unwrap()]).unwrap();
    let id = t.app.db.w().last_insert_rowid();
    t.ok("root.scan", json!({ "id": id }));
    assert!(t.id("kept.md") > 0);
    std::fs::rename(&sub, t.dir.path().join("away")).unwrap();
    neuralis_core::index::paths(&t.app, &[sub.join("kept.md")], "watch").unwrap();
    assert!(t.id("kept.md") > 0);
}

/// A note is found by its other names, in links and in search, and a link to a heading or block still is a link.
#[test]
fn other_names_headings_and_blocks_connect_notes() {
    let t = T::new(false);
    put(&PathBuf::from(t.v("Machine learning.md")), "---\naliases: [ML, Lernende Systeme]\n---\n# Machine learning\n\n## History\n\nold ^start");
    put(&PathBuf::from(t.v("a.md")), "See [[ML]].");
    put(&PathBuf::from(t.v("b.md")), "See [[Machine learning#History|how it began]] and ![[Machine learning#^start]].");
    t.ok("root.scan", json!({}));
    assert!(t.edge("a.md", "Machine learning.md", "link"));
    assert!(t.edge("b.md", "Machine learning.md", "link"));
    let id = t.id("a.md");
    let r = t.ok("node.relations", json!({ "id": id }));
    assert_eq!(r["items"].as_array().unwrap().iter().find(|x| x["kind"] == "link").unwrap()["why"], "This document links to it");
    let hits = t.ok("search", json!({ "q": "Lernende" }));
    assert!(hits.to_string().contains("Machine learning.md"), "{hits}");
    let g = t.ok("graph.get", json!({}));
    assert!(g["nodes"].as_array().unwrap().iter().any(|n| n[12][0] == "ML"));
}

/// Someone who watches an import always sees where it is, also when it is small.
#[test]
fn imports_and_scans_report_every_step() {
    let t = T::new(false);
    let src = t.dir.path().join("src");
    for i in 0..5 {
        put(&src.join(format!("n{i}.md")), format!("# N{i}"));
    }
    let seen = Arc::new(std::sync::Mutex::new(vec![]));
    let s = seen.clone();
    t.app.listen(move |k, v| {
        if k == "task" {
            s.lock().unwrap().push(v.clone());
        }
    });
    let steps = || -> Vec<String> {
        let mut v: Vec<String> = std::mem::take(&mut *seen.lock().unwrap())
            .iter()
            .map(|x| format!("{}:{}", x["job"].as_str().unwrap_or(""), x["step"].as_str().unwrap_or("")))
            .collect();
        v.dedup();
        v
    };
    t.ok("import.run", json!({ "paths": [src], "mode": "copy" }));
    assert_eq!(steps(), ["copy:look", "copy:copy", "copy:read", "copy:connect", "copy:done"]);
    t.ok("root.scan", json!({}));
    let s = steps();
    assert_eq!((s.first().unwrap().as_str(), s.last().unwrap().as_str()), ("scan:look", "scan:done"), "{s:?}");
    // A folder that cannot be reached is reported, not called up to date.
    t.ok("import.run", json!({ "paths": [src], "mode": "index" }));
    std::fs::rename(&src, t.dir.path().join("away")).unwrap();
    let r = t.ok("root.scan", json!({}));
    assert!(r.as_array().unwrap().iter().any(|x| x["error"].is_string()));
    let last = t.ok("app.state", json!({}))["tasks"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["status"], "error", "{last}");
}

/// The new place is reported before the old one is known to be gone, as when a file is moved during a scan.
#[test]
fn a_move_seen_in_two_parts_keeps_its_identity() {
    let t = T::new(false);
    let (old, new) = (t.v("x/plan.md"), t.v("y/plan.md"));
    put(Path::new(&old), "# Plan\nunique words here");
    let see = |p: &str| neuralis_core::index::paths(&t.app, &[p.into()], "disk").unwrap();
    see(&old);
    let id = t.id("plan.md");
    std::fs::create_dir_all(t.v("y")).unwrap();
    std::fs::copy(&old, &new).unwrap();
    assert_eq!(see(&new).added.len(), 1); // a copy is a document of its own
    std::fs::remove_file(&new).unwrap();
    see(&new);
    std::fs::rename(&old, &new).unwrap();
    assert_eq!(see(&new).moved, [id]);
    assert_eq!(see(&old).removed, 0);
    assert_eq!(t.id("plan.md"), id);
}

#[test]
fn moving_a_file_on_disk_keeps_its_identity() {
    let t = T::new(true);
    put(Path::new(&t.v("x/plan.md")), "# Plan\nunique words here");
    // With its content: a file can be seen while it is still empty, and an empty one cannot be recognised later.
    t.wait("watcher reads the new file", || {
        t.call("file.find", json!({ "key": "plan.md" }))
            .is_ok_and(|f| t.ok("file.read", json!({ "id": f["id"] }))["size"] != 0)
    });
    let id = t.id("plan.md");
    t.ok("node.favorite", json!({ "id": id, "on": true }));
    std::fs::create_dir_all(t.v("y")).unwrap();
    std::fs::rename(t.v("x/plan.md"), t.v("y/plan 2.md")).unwrap();
    t.wait("watcher follows the move", || {
        t.call("file.find", json!({ "key": "plan 2.md" })).is_ok()
    });
    assert_eq!(t.id("plan 2.md"), id);
    assert_eq!(t.ok("node.card", json!({ "id": id }))["favorite"], 1);
    std::fs::remove_dir_all(t.v("y")).unwrap();
    t.wait("watcher sees the deletion", || {
        t.call("file.find", json!({ "key": "plan 2.md" })).is_err()
    });
    assert!(t
        .ok("activity", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["type"] == "deleted" && e["source"] == "disk"));
}

#[test]
fn search_groups_and_similarity() {
    let t = T::new(false);
    for (n, b) in [
        (
            "Buffer overflow",
            "stack canary shellcode exploit return address memory corruption #security/exploits",
        ),
        (
            "Heap spraying",
            "heap exploit shellcode memory corruption allocator stack #security/exploits",
        ),
        (
            "Pierogi",
            "dough potato cheese onion butter boil fry #cooking",
        ),
        (
            "Żurek",
            "sour rye soup sausage egg potato onion butter #cooking",
        ),
    ] {
        t.ok("file.create", json!({ "title": n, "content": b }));
    }
    let find = |q: &str, m: &str| {
        t.ok("search", json!({ "q": q, "mode": m }))["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(find("shellcode allocator", "smart")[0], "Heap spraying.md");
    assert_eq!(find("tag:cooking", "smart").len(), 2);
    assert_eq!(
        find("tag:security shellcode -heap", "smart"),
        ["Buffer overflow.md"]
    );
    assert_eq!(find("bufovr", "smart")[0], "Buffer overflow.md");
    assert_eq!(find("zurek", "smart")[0], "Żurek.md");
    assert_eq!(find(r"rye\s+soup", "regex"), ["Żurek.md"]);
    assert_eq!(find("\"rye soup\"", "exact"), ["Żurek.md"]);
    assert!(t
        .call("search", json!({ "q": "(", "mode": "regex" }))
        .unwrap_err()
        .contains("not valid"));
    for q in ["\"", "*", "AND", "NEAR(", "a:b", "';--", "-", "tag:"] {
        t.ok("search", json!({ "q": q }));
    }
    assert!(t.edge("Buffer overflow.md", "Heap spraying.md", "similar"));
    let g = t.ok(
        "group.save",
        json!({ "name": "Kitchen", "rules": [{ "type": "tag", "value": "#cooking" }] }),
    )["id"]
        .as_i64()
        .unwrap();
    let p = t.ok("group.save", json!({ "name": "Home" }))["id"]
        .as_i64()
        .unwrap();
    t.ok("group.save", json!({ "id": g, "parent": p }));
    assert!(t
        .call("group.save", json!({ "id": p, "parent": g }))
        .is_err());
    assert_eq!(
        t.ok("groups", json!({}))
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == p)
            .unwrap()["files"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(find("group:Home", "smart").len(), 2);
}

#[test]
fn ai_permissions_hold() {
    let t = T::new(false);
    t.ok(
        "file.create",
        json!({ "title": "Secret plan", "content": "the text" }),
    );
    t.ok(
        "client.save",
        json!({ "id": "x", "name": "Agent", "level": 1 }),
    );
    let run =
        |n: &str, a: Value| tools::run(&t.app, &tools::Actor::client(&t.app, "x").unwrap(), n, &a);
    let level =
        |l: i64, d: bool| t.ok("client.save", json!({ "id": "x", "level": l, "delete": d }));
    assert_eq!(
        run("read_note", json!({ "note": "Secret plan" })).unwrap()["text"],
        "the text"
    );
    assert!(run("create_note", json!({ "title": "n", "content": "c" })).is_err());
    level(2, false);
    let p = run(
        "update_note",
        json!({ "note": "Secret plan", "find": "the", "replace": "a" }),
    )
    .unwrap()["proposed"]
        .clone();
    assert_eq!(
        std::fs::read_to_string(t.v("Notes/Secret plan.md")).unwrap(),
        "the text"
    );
    assert_eq!(
        t.ok("proposal.preview", json!({ "id": p }))["new"],
        "a text"
    );
    t.ok("proposal.decide", json!({ "id": p, "yes": true }));
    assert_eq!(
        std::fs::read_to_string(t.v("Notes/Secret plan.md")).unwrap(),
        "a text"
    );
    assert!(t
        .call("proposal.decide", json!({ "id": p, "yes": true }))
        .is_err());
    level(3, false);
    run("create_note", json!({ "title": "n", "content": "c" })).unwrap();
    assert!(
        run("update_note", json!({ "note": "n", "content": "z" })).unwrap()["proposed"].is_i64()
    );
    for f in ["../../evil", "/etc", "a/../../.."] {
        assert!(
            run(
                "create_note",
                json!({ "title": "e", "content": "c", "folder": f })
            )
            .is_err(),
            "{f}"
        );
    }
    run(
        "create_note",
        json!({ "title": "../../up", "content": "c" }),
    )
    .unwrap();
    assert!(!t.dir.path().join("up.md").exists());
    level(5, false);
    assert!(run("delete_note", json!({ "note": "n" })).unwrap()["proposed"].is_i64());
    assert!(Path::new(&t.v("Notes/n.md")).exists());
    level(5, true);
    run("delete_note", json!({ "note": "n" })).unwrap();
    assert!(!Path::new(&t.v("Notes/n.md")).exists());
    t.ok("client.save", json!({ "id": "x", "enabled": false }));
    assert!(run("read_note", json!({ "note": "Secret plan" })).is_err());
    assert!(t.ok("ai.log", json!({})).as_array().unwrap().len() > 8);
}

#[test]
fn suggested_connections_wait_for_review() {
    let t = T::new(false);
    for n in ["A one", "B two"] {
        t.ok("file.create", json!({ "title": n, "content": n }));
    }
    let who = tools::Actor {
        id: "x".into(),
        name: "Agent".into(),
        level: 4,
        delete: false,
    };
    let e = tools::run(&t.app, &who, "suggest_connection", &json!({ "source": "A one", "target": "B two", "relationship": "extends", "explanation": "because", "confidence": 0.8 })).unwrap()["id"].clone();
    assert!(t.edge("A one.md", "B two.md", "suggested"));
    let s = t.ok("edge.suggestions", json!({}));
    assert_eq!(
        (
            s[0]["note"].as_str(),
            s[0]["provider"].as_str(),
            s[0]["confidence"].as_f64()
        ),
        (Some("because"), Some("Agent"), Some(0.8))
    );
    t.ok("edge.review", json!({ "id": e, "status": "approved" }));
    assert!(t.edge("A one.md", "B two.md", "ai") && !t.edge("A one.md", "B two.md", "suggested"));
    t.ok("edge.review", json!({ "id": e, "status": "rejected" }));
    assert!(!t.edge("A one.md", "B two.md", "ai"));
}

#[test]
fn backup_restore_export_and_storage_move() {
    let t = T::new(false);
    t.ok(
        "file.create",
        json!({ "title": "Keep", "content": "precious" }),
    );
    t.ok(
        "group.save",
        json!({ "name": "G", "rules": [{ "type": "folder", "value": t.v("Notes") }] }),
    );
    let b = t.ok("backup.run", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        t.ok("backup.verify", json!({ "path": b }))["files"]
            .as_i64()
            .unwrap()
            >= 2
    );
    let mut raw = std::fs::read(&b).unwrap();
    let n = raw.len() / 3;
    raw[n] ^= 0xff;
    let bad = t.dir.path().join("neuralis-bad.zip");
    std::fs::write(&bad, raw).unwrap();
    assert!(t.call("backup.verify", json!({ "path": bad })).is_err());
    let out = t.dir.path().join("restored");
    t.ok("backup.restore", json!({ "path": b, "dest": out }));
    assert!(walk(&out)
        .iter()
        .any(|p| std::fs::read(p).unwrap() == b"precious"));
    assert!(t
        .call("backup.restore", json!({ "path": b, "dest": out }))
        .is_err());
    for (w, f) in [
        ("files", ""),
        ("graph", "json"),
        ("graph", "graphml"),
        ("metadata", ""),
    ] {
        assert!(
            t.ok("export", json!({ "what": w, "format": f }))["size"]
                .as_i64()
                .unwrap()
                > 40
        );
    }
    // Moving the vault verifies, repoints and keeps the original.
    let id = t.id("Keep.md");
    let dest = t.dir.path().join("elsewhere");
    let r = t.ok("storage.move", json!({ "key": "vault", "path": dest }));
    assert_eq!(r["kept"], t.v(""));
    assert_eq!(t.id("Keep.md"), id);
    assert_eq!(
        t.ok("file.read", json!({ "id": id }))["path"],
        dest.join("Notes")
            .join("Keep.md")
            .to_string_lossy()
            .as_ref()
    );
    assert_eq!(
        t.ok("groups", json!({}))[0]["files"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    t.ok("file.create", json!({ "title": "After", "content": "x" }));
    assert!(dest.join("Notes/After.md").exists() && Path::new(&t.v("Notes/Keep.md")).exists());
    // The database moves on the next start, and a restore replaces it then too.
    let dbs = t.dir.path().join("dbs");
    assert_eq!(
        t.ok("storage.move", json!({ "key": "database", "path": dbs }))["restart"],
        true
    );
    let T { dir, app } = t;
    drop(app);
    let app = App::open(&dir.path().join("home"), false).unwrap();
    assert!(dbs.join("neuralis.db").exists());
    assert_eq!(
        rpc::call(&app, "groups", &json!({})).unwrap()[0]["name"],
        "G"
    );
    rpc::call(&app, "group.save", &json!({ "name": "Later" })).unwrap();
    rpc::call(&app, "backup.restore", &json!({ "path": b, "data": true })).unwrap();
    drop(app);
    let app = App::open(&dir.path().join("home"), false).unwrap();
    assert_eq!(
        rpc::call(&app, "groups", &json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
fn walk(p: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(p)
        .unwrap()
        .flatten()
        .flat_map(|e| {
            if e.path().is_dir() {
                walk(&e.path())
            } else {
                vec![e.path()]
            }
        })
        .collect()
}

#[test]
fn local_server_needs_a_token_and_speaks_mcp() {
    let t = T::new(false);
    t.ok(
        "file.create",
        json!({ "title": "Hello", "content": "world" }),
    );
    t.ok(
        "client.save",
        json!({ "id": "c1", "name": "Codex", "level": 1 }),
    );
    let (port, token) = http::start(&t.app, 0, None).unwrap();
    let go = |tok: &str, host: Option<&str>, path: &str, v: Value| {
        let mut r = ureq::post(format!("http://127.0.0.1:{port}{path}"))
            .config()
            .http_status_as_error(false)
            .build()
            .header("Authorization", format!("Bearer {tok}"))
            .header("X-Neuralis-Client", "c1");
        if let Some(h) = host {
            r = r.header("Host", h);
        }
        let mut r = r.send_json(v).unwrap();
        (
            r.status().as_u16(),
            serde_json::from_str::<Value>(&r.body_mut().read_to_string().unwrap())
                .unwrap_or(Value::Null),
        )
    };
    let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    assert_eq!(go("wrong", None, "/mcp", init.clone()).0, 401);
    assert_eq!(
        go(&token, Some("evil.example"), "/mcp", init.clone()).0,
        403
    );
    assert_eq!(
        go(&token, None, "/mcp", init.clone()).1["result"]["serverInfo"]["name"],
        "neuralis"
    );
    assert_eq!(
        go(&token, None, "/rpc", json!({ "cmd": "app.state" })).0,
        404
    ); // never offered by the desktop app
    let own = neuralis_core::secrets::get(&t.app.cfg.read().home.clone(), "client.c1").unwrap();
    assert_eq!(go(&own, None, "/mcp", init.clone()).0, 401); // off until the user turns the HTTP address on
    t.ok(
        "settings.set",
        json!({ "patch": { "mcp": { "http": true } } }),
    );
    assert_eq!(go(&own, None, "/mcp", init).0, 200);
    let r = go(&own, None, "/mcp", json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "read_note", "arguments": { "note": "Hello" } } })).1;
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("world"));
    let l = mcp_server::handle(&t.app, "c1", &json!({ "id": 3, "method": "tools/list" })).unwrap();
    assert!(l["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["annotations"]["readOnlyHint"] == true));
    assert!(mcp_server::handle(
        &t.app,
        "c1",
        &json!({ "method": "notifications/initialized" })
    )
    .is_none());
}

#[test]
fn large_import_groups_its_activity() {
    let t = T::new(false);
    let src = t.dir.path().join("big");
    for i in 0..1500 {
        put(
            &src.join(format!("d{}/n{i}.md", i % 12)),
            format!(
                "# Note {i}\nsubject{} word{} shared text about area{} #t{}",
                i % 12,
                i % 50,
                i % 12,
                i % 9
            ),
        );
    }
    let n = Arc::new(AtomicUsize::new(0));
    let m = n.clone();
    t.app.listen(move |k, _| {
        if k == "event" {
            m.fetch_add(1, Ordering::Relaxed);
        }
    });
    let s = Instant::now();
    let r = t.ok("import.run", json!({ "paths": [src], "mode": "index" }));
    assert_eq!(r["added"], 1500);
    assert!(s.elapsed() < Duration::from_secs(30), "{:?}", s.elapsed());
    assert!(
        n.load(Ordering::Relaxed) < 60,
        "{} events",
        n.load(Ordering::Relaxed)
    );
    let again = t.ok("root.scan", json!({}));
    assert!(again
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["added"] == 0 && r["changed"] == 0));
    let g = t.ok("graph.get", json!({}));
    assert!(
        g["clusters"].as_array().unwrap().len() >= 6,
        "{}",
        g["clusters"]
    );
    t.ok("index.rebuild", json!({}));
    assert_eq!(t.ok("library", json!({})).as_array().unwrap().len(), 1500);
}
