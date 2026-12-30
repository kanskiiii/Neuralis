//! Global search: operators, full text, fuzzy names, exact phrases and regular expressions.
use crate::{db::rows, util::*, App};
use rayon::prelude::*;
use rusqlite::{params, params_from_iter, types::Value as Sql};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Default, Debug, PartialEq)]
pub struct Query {
    pub words: Vec<String>,
    pub phrases: Vec<String>,
    pub not: Vec<String>,
    pub ops: Vec<(String, String)>,
}
pub const OPS: [&str; 11] = [
    "tag", "type", "ext", "path", "folder", "name", "before", "after", "is", "group", "cluster",
];

pub fn parse(q: &str) -> Query {
    let mut out = Query::default();
    let mut toks: Vec<(String, bool)> = vec![];
    let (mut cur, mut quoted, mut was) = (String::new(), false, false);
    for c in q.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                was = true;
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    toks.push((std::mem::take(&mut cur), was));
                }
                was = false;
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        toks.push((cur, was));
    }
    for (t, quoted) in toks {
        match t.split_once(':') {
            Some((k, v)) if OPS.contains(&k.to_lowercase().as_str()) && !v.is_empty() => {
                out.ops.push((k.to_lowercase(), v.to_string()))
            }
            _ if t.starts_with('-') && t.len() > 1 => out.not.push(t[1..].to_string()),
            _ if t.starts_with('#') && t.len() > 1 => {
                out.ops.push(("tag".into(), t[1..].to_string()))
            }
            _ if quoted => out.phrases.push(t),
            _ => out.words.push(t),
        }
    }
    out
}

fn like(s: &str) -> String {
    format!(
        "%{}%",
        s.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}
fn day(s: &str) -> Option<i64> {
    let s = match s.len() {
        4 => format!("{s}-01-01"),
        7 => format!("{s}-01"),
        _ => s.to_string(),
    };
    Some(
        chrono::NaiveDate::parse_from_str(&s, "%Y-%m-%d")
            .ok()?
            .and_hms_opt(0, 0, 0)?
            .and_utc()
            .timestamp_millis(),
    )
}

/// Operators as an SQL condition over `f`.
fn filter(app: &App, ops: &[(String, String)]) -> Res<(String, Vec<Sql>)> {
    let (mut w, mut p): (Vec<String>, Vec<Sql>) = (vec!["1".into()], vec![]);
    for (k, v) in ops {
        let mut any = vec![];
        for v in v.split(',').filter(|v| !v.is_empty()) {
            let low = v.to_lowercase();
            match k.as_str() {
                "tag" => {
                    any.push("EXISTS(SELECT 1 FROM tags t WHERE t.file=f.id AND (t.tag=? OR t.tag LIKE ? ESCAPE '\\'))".to_string());
                    let t = low.trim_start_matches('#').to_string();
                    p.push(t.clone().into());
                    p.push(format!("{}/%", t.replace('_', "\\_")).into());
                }
                "type" => {
                    any.push("f.kind=?".into());
                    p.push(low.trim_end_matches('s').to_string().into());
                }
                "ext" => {
                    any.push("f.ext=?".into());
                    p.push(low.trim_start_matches('.').to_string().into());
                }
                "path" | "folder" => {
                    any.push("replace(f.path,'\\','/') LIKE ? ESCAPE '\\'".into());
                    p.push(like(&v.replace('\\', "/")).into());
                }
                "name" => {
                    any.push("f.name LIKE ? ESCAPE '\\'".into());
                    p.push(like(v).into());
                }
                "before" | "after" => {
                    let d = day(v).ok_or_else(|| {
                        format!("“{v}” is not a date. Use 2026, 2026-05 or 2026-05-31.")
                    })?;
                    any.push(format!(
                        "f.modified{}?",
                        if k == "before" { "<" } else { ">=" }
                    ));
                    p.push(d.into());
                }
                "is" => any.push(
                    match low.as_str() {
                        "favorite" | "fav" | "starred" => "f.favorite=1",
                        "error" | "failed" => "f.status='error'",
                        "untagged" => "NOT EXISTS(SELECT 1 FROM tags t WHERE t.file=f.id)",
                        "summarized" => "f.summary IS NOT NULL",
                        _ => {
                            return Err(format!(
                            "“is:{v}” is not known. Use favorite, error, untagged or summarized."
                        ))
                        }
                    }
                    .into(),
                ),
                "group" => {
                    let id: Option<i64> = app
                        .db
                        .r()
                        .query_row(
                            "SELECT id FROM groups WHERE name=?1 COLLATE NOCASE",
                            [v],
                            |r| r.get(0),
                        )
                        .ok();
                    let ids = id
                        .map(|i| crate::groups::members(app, i))
                        .transpose()?
                        .unwrap_or_default();
                    any.push(format!(
                        "f.id IN ({})",
                        ids.iter()
                            .filter(|i| **i > 0)
                            .map(|i| i.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    ));
                }
                _ => {
                    any.push(
                        "f.cluster IN (SELECT id FROM clusters WHERE label LIKE ? ESCAPE '\\')"
                            .into(),
                    );
                    p.push(like(v).into());
                }
            }
        }
        w.push(format!(
            "({})",
            if any.is_empty() {
                "0".into()
            } else {
                any.join(" OR ")
            }
        ));
    }
    Ok((w.join(" AND "), p))
}

/// Scores how well `q` matches `s` when letters may be missing or spread out. None when it does not.
pub fn fuzzy(q: &str, s: &str) -> Option<f32> {
    let (q, s): (Vec<char>, Vec<char>) = (
        q.to_lowercase()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect(),
        s.to_lowercase().chars().collect(),
    );
    if q.is_empty() || q.len() > s.len() + 1 {
        return None;
    }
    if let Some(i) = s.windows(q.len()).position(|w| w == q) {
        return Some(
            100.0
                + if i == 0 {
                    30.0
                } else if !s[i - 1].is_alphanumeric() {
                    18.0
                } else {
                    0.0
                }
                - (s.len() - q.len()) as f32 * 0.3,
        );
    }
    let (mut score, mut i, mut run) = (0.0, 0, 0.0);
    let mut miss = 0;
    for &c in &q {
        match s[i..].iter().position(|&x| x == c) {
            Some(d) => {
                run = if d == 0 { run + 1.0 } else { 0.0 };
                let start = i + d == 0 || !s[i + d - 1].is_alphanumeric();
                score +=
                    3.0 + run * 2.0 + if start { 5.0 } else { 0.0 } - (d as f32).min(8.0) * 0.6;
                i += d + 1;
            }
            None => {
                miss += 1; // one typo is forgiven in longer words
                if miss > q.len() / 5 {
                    return None;
                }
            }
        }
    }
    (score > q.len() as f32 * 3.4).then_some(score)
}

const COLS: &str = "f.id,f.name,f.title,f.path,f.rel,f.kind,f.ext,f.size,f.modified,f.favorite,f.cluster,f.preview";

pub fn search(app: &App, a: &Value) -> Res<Value> {
    let q = a["q"].as_str().unwrap_or("").trim().to_string();
    let limit = a["limit"].as_u64().unwrap_or(60).min(2000) as usize;
    let mode = a["mode"].as_str().unwrap_or("smart");
    let t0 = std::time::Instant::now();
    if mode == "regex" {
        let v = regex(app, &q, limit)?;
        return Ok(json!({ "ms": t0.elapsed().as_millis() as u64, "results": v }));
    }
    let mut p = parse(&q);
    if mode == "exact" {
        p.phrases.append(&mut p.words);
    }
    let (cond, args) = filter(app, &p.ops)?;
    let mut hits: HashMap<i64, (f32, Value)> = HashMap::new();
    let clean = |w: &str| {
        w.split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let mut parts: Vec<String> = p
        .phrases
        .iter()
        .map(|x| format!("\"{}\"", clean(x).join(" ")))
        .filter(|x| x.len() > 2)
        .collect();
    let words: Vec<String> = p.words.iter().flat_map(|w| clean(w)).collect();
    parts.extend(words.iter().map(|w| format!("\"{w}\"*")));
    let nothing = parts.is_empty() && p.words.is_empty() && p.phrases.is_empty();
    if nothing {
        let mut v = args.clone();
        v.push((limit as i64).into());
        for mut r in rows(
            &app.db.r(),
            &format!("SELECT {COLS} FROM files f WHERE {cond} ORDER BY f.modified DESC LIMIT ?"),
            params_from_iter(v),
        )? {
            r["snippet"] = r["preview"].clone();
            hits.insert(
                r["id"].as_i64().unwrap_or(0),
                (r["modified"].as_f64().unwrap_or(0.0) as f32 / 1e9, r),
            );
        }
    } else {
        if !parts.is_empty() {
            let not: Vec<String> = p
                .not
                .iter()
                .flat_map(|w| clean(w))
                .map(|w| format!(" NOT \"{w}\""))
                .collect();
            let run = |m: String, boost: f32, hits: &mut HashMap<i64, (f32, Value)>| -> Res<()> {
                let mut v: Vec<Sql> = vec![m.into()];
                v.extend(args.clone());
                v.push((limit as i64).into());
                let sql = format!("SELECT {COLS}, snippet(idx.fts,3,char(1),char(2),'…',22) AS snippet, bm25(idx.fts,9.0,2.0,6.0,1.0) AS rank FROM idx.fts JOIN files f ON f.id=idx.fts.rowid WHERE idx.fts MATCH ? AND {cond} ORDER BY rank LIMIT ?");
                // FTS5 wants the bare table name in MATCH and its functions.
                for r in rows(
                    &app.db.r(),
                    &sql.replace("snippet(idx.fts", "snippet(fts")
                        .replace("bm25(idx.fts", "bm25(fts")
                        .replace("WHERE idx.fts MATCH", "WHERE fts MATCH")
                        .replace("idx.fts.rowid", "fts.rowid"),
                    params_from_iter(v),
                )? {
                    let s = boost - r["rank"].as_f64().unwrap_or(0.0) as f32 * 3.0;
                    hits.entry(r["id"].as_i64().unwrap_or(0)).or_insert((s, r));
                }
                Ok(())
            };
            run(
                format!("({}){}", parts.join(" AND "), not.concat()),
                40.0,
                &mut hits,
            )?;
            if hits.len() < 8 && parts.len() > 1 && mode != "exact" {
                run(
                    format!("({}){}", parts.join(" OR "), not.concat()),
                    5.0,
                    &mut hits,
                )?;
            }
        }
        if mode != "exact" && !p.words.is_empty() {
            let name = p.words.join(" ");
            let allowed: Option<std::collections::HashSet<i64>> = if p.ops.is_empty() {
                None
            } else {
                Some(
                    rows(
                        &app.db.r(),
                        &format!("SELECT f.id FROM files f WHERE {cond}"),
                        params_from_iter(args.clone()),
                    )?
                    .iter()
                    .filter_map(|r| r["id"].as_i64())
                    .collect(),
                )
            };
            let mut best: Vec<(i64, f32)> = {
                let g = app.graph.read();
                g.nodes
                    .par_iter()
                    .filter(|n| {
                        n.id > 0
                            && allowed.as_ref().is_none_or(|a| a.contains(&n.id))
                            && !p
                                .not
                                .iter()
                                .any(|x| n.name.to_lowercase().contains(&x.to_lowercase()))
                    })
                    .filter_map(|n| fuzzy(&name, &n.name).map(|s| (n.id, s)))
                    .collect()
            };
            best.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (id, s) in best.into_iter().take(40) {
                match hits.get_mut(&id) {
                    Some(h) => h.0 += s,
                    None => {
                        if let Some(mut r) = rows(
                            &app.db.r(),
                            &format!("SELECT {COLS} FROM files f WHERE f.id=?1"),
                            [id],
                        )?
                        .pop()
                        {
                            r["snippet"] = r["preview"].clone();
                            hits.insert(id, (s, r));
                        }
                    }
                }
            }
        }
    }
    let mut v: Vec<(f32, Value)> = hits.into_values().collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.truncate(limit);
    if a["remember"].as_bool() == Some(true) && !q.is_empty() {
        app.db.w().execute("INSERT INTO searches(q,ts) VALUES(?1,?2) ON CONFLICT(q) DO UPDATE SET ts=excluded.ts", params![q, now()]).ctx("db")?;
    }
    Ok(
        json!({ "ms": t0.elapsed().as_millis() as u64, "results": v.into_iter().map(|(s, mut r)| { r["score"] = json!(s); r }).collect::<Vec<_>>() }),
    )
}

fn regex(app: &App, q: &str, limit: usize) -> Res<Vec<Value>> {
    let re = regex::RegexBuilder::new(q)
        .case_insensitive(true)
        .size_limit(4 << 20)
        .build()
        .map_err(|e| {
            format!(
                "This regular expression is not valid: {}",
                e.to_string().lines().last().unwrap_or("")
            )
        })?;
    let db = app.db.r();
    let mut st = db
        .prepare("SELECT rowid,name,body FROM idx.fts")
        .ctx("search")?;
    let mut it = st.query([]).ctx("search")?;
    let mut out = vec![];
    while let Some(r) = it.next().ctx("search")? {
        let (id, name, body): (i64, String, String) = (
            r.get(0).ctx("db")?,
            r.get(1).ctx("db")?,
            r.get(2).ctx("db")?,
        );
        let hit = re.find(&body).map(|m| {
            let s = body[..m.start()]
                .char_indices()
                .rev()
                .nth(60)
                .map(|x| x.0)
                .unwrap_or(0);
            let e = body[m.end()..]
                .char_indices()
                .nth(120)
                .map(|x| m.end() + x.0)
                .unwrap_or(body.len());
            format!(
                "{}\u{1}{}\u{2}{}",
                &body[s..m.start()],
                m.as_str(),
                &body[m.end()..e]
            )
        });
        if hit.is_some() || re.is_match(&name) {
            out.push((id, hit));
            if out.len() >= limit {
                break;
            }
        }
    }
    drop(it);
    drop(st);
    let mut v = vec![];
    for (id, s) in out {
        if let Some(mut r) = rows(
            &db,
            &format!("SELECT {COLS} FROM files f WHERE f.id=?1"),
            [id],
        )?
        .pop()
        {
            r["snippet"] = s.map(Value::String).unwrap_or(r["preview"].clone());
            v.push(r);
        }
    }
    Ok(v)
}

/// The passages of the vault that bear on a question, for the AI's context. Returns what was used, so it can be shown.
pub fn retrieve(
    app: &App,
    question: &str,
    scope: Option<&[i64]>,
    files: usize,
    chars: usize,
) -> Res<Vec<Value>> {
    let set: Option<std::collections::HashSet<i64>> = scope.map(|s| s.iter().copied().collect());
    let ok = |i: &i64| set.as_ref().is_none_or(|s| s.contains(i));
    let mut score: HashMap<i64, f32> = HashMap::new();
    for (i, s) in app
        .terms
        .read()
        .query(question, 60)
        .into_iter()
        .filter(|x| ok(&x.0))
    {
        *score.entry(i).or_default() += s * 2.0;
    }
    let words: Vec<String> = crate::extract::terms("", &Default::default(), question)
        .into_iter()
        .map(|x| x.0)
        .collect();
    if !words.is_empty() {
        let m = words
            .iter()
            .map(|w| format!("\"{w}\"*"))
            .collect::<Vec<_>>()
            .join(" OR ");
        for (n, r) in rows(&app.db.r(), "SELECT rowid AS id FROM idx.fts WHERE fts MATCH ?1 ORDER BY bm25(fts,9.0,2.0,6.0,1.0) LIMIT 60", [m])?.iter().enumerate() {
            let id = r["id"].as_i64().unwrap_or(0);
            if ok(&id) {
                *score.entry(id).or_default() += 1.0 / (1.0 + n as f32 * 0.25);
            }
        }
    }
    let mut top: Vec<_> = score.into_iter().collect();
    top.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    top.truncate(files);
    let each = chars / top.len().max(1);
    let mut out = vec![];
    for (id, s) in top {
        let Ok((name, rel, body)) = app.db.r().query_row(
            "SELECT f.name,f.rel,x.body FROM files f JOIN idx.fts x ON x.rowid=f.id WHERE f.id=?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        ) else {
            continue;
        };
        out.push(json!({ "id": id, "name": name, "rel": rel, "score": s, "text": passages(&body, &words, each) }));
    }
    Ok(out)
}
/// Picks the paragraphs that mention the asked words most, in document order.
fn passages(body: &str, words: &[String], max: usize) -> String {
    if body.chars().count() <= max {
        return body.to_string();
    }
    let paras: Vec<&str> = body
        .split("\n\n")
        .flat_map(|p| {
            if p.len() > 1800 {
                p.lines().collect()
            } else {
                vec![p]
            }
        })
        .filter(|p| !p.trim().is_empty())
        .collect();
    let mut s: Vec<(usize, f32)> = paras
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let l = p.to_lowercase();
            (
                i,
                words.iter().filter(|w| l.contains(w.as_str())).count() as f32
                    + if i == 0 { 0.5 } else { 0.0 },
            )
        })
        .collect();
    s.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let (mut n, mut pick) = (0, vec![]);
    for (i, _) in s {
        n += paras[i].chars().count().min(1800);
        if n > max && !pick.is_empty() {
            break;
        }
        pick.push(i);
    }
    pick.sort();
    pick.into_iter()
        .map(|i| clip(paras[i], 1800.min(max)))
        .collect::<Vec<_>>()
        .join("\n…\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operators() {
        let q =
            parse(r#"kernel "buffer overflow" tag:linux -windows path:"my notes" #sec http://x"#);
        assert_eq!(q.words, ["kernel", "http://x"]);
        assert_eq!(q.phrases, ["buffer overflow"]);
        assert_eq!(q.not, ["windows"]);
        assert_eq!(
            q.ops,
            [
                ("tag".into(), "linux".into()),
                ("path".into(), "my notes".into()),
                ("tag".into(), "sec".to_string())
            ]
        );
    }
    #[test]
    fn fuzzy_names() {
        assert!(fuzzy("netsec", "network_security.md").is_some());
        assert!(fuzzy("network", "network.md") > fuzzy("network", "my network notes.md"));
        assert!(fuzzy("zzz", "network.md").is_none());
        assert!(fuzzy("", "a").is_none());
    }
}
