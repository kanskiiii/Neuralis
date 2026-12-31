//! Reads a file of any type into text, title, tags, links and metadata. Never fails a file for being unreadable:
//! it returns what could be learned plus the reason the rest is missing.
use crate::util::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Default, Debug)]
pub struct Doc {
    pub title: String,
    pub text: String,
    pub tags: BTreeSet<String>,
    pub links: BTreeSet<(String, &'static str)>,
    pub meta: Map<String, Value>,
    pub words: usize,
    pub preview: String,
    pub error: Option<String>,
}

const CODE: &[&str] = &[
    "rs", "py", "js", "ts", "jsx", "tsx", "mjs", "cjs", "c", "h", "cpp", "hpp", "cc", "cs", "java",
    "kt", "go", "rb", "php", "swift", "lua", "luau", "sh", "bash", "ps1", "bat", "cmd", "sql",
    "css", "scss", "less", "vue", "svelte", "gd", "shader", "hlsl", "glsl", "wgsl", "r", "jl",
    "dart", "scala", "pl", "asm", "zig", "nim", "ex", "exs", "erl", "hs", "ml", "clj", "vb", "fs",
    "m", "mm", "ipynb", "cmake", "gradle", "sln", "csproj", "vcxproj", "uproject", "unity",
    "prefab",
];
const CONFIG: &[&str] = &[
    "toml",
    "ini",
    "cfg",
    "conf",
    "env",
    "properties",
    "editorconfig",
    "gitignore",
    "gitattributes",
    "dockerfile",
    "makefile",
    "lock",
    "reg",
    "plist",
];

pub fn ext_of(name: &str) -> String {
    let n = name.to_lowercase();
    match n.rsplit_once('.') {
        Some((_, e)) if e.len() <= 12 => e.to_string(),
        None if matches!(n.as_str(), "dockerfile" | "makefile") => n,
        _ => String::new(),
    }
}

/// The visual family of a file; colours and filters use it.
pub fn kind_of(ext: &str) -> &'static str {
    match ext {
        "md" | "markdown" | "mdx" | "txt" | "text" | "org" | "rst" | "adoc" => "note",
        "png" | "jpg" | "jpeg" | "webp" | "svg" | "gif" | "bmp" | "ico" | "avif" | "tif"
        | "tiff" | "heic" | "psd" => "image",
        "pdf" | "docx" | "doc" | "odt" | "rtf" | "pptx" | "ppt" | "odp" | "epub" => "document",
        "xlsx" | "xls" | "xlsm" | "xlsb" | "ods" | "csv" | "tsv" | "json" | "jsonl" | "yaml"
        | "yml" | "xml" | "db" | "sqlite" | "parquet" => "data",
        "html" | "htm" | "mhtml" | "url" | "webloc" => "web",
        e if CODE.contains(&e) || CONFIG.contains(&e) => "code",
        _ => "other",
    }
}

/// Whether a new, empty file with this extension is a valid one. An empty PDF or picture is just a broken file.
pub fn starts_as_text(ext: &str) -> bool {
    matches!(kind_of(ext), "note" | "code" | "web")
        || matches!(
            ext,
            "csv" | "tsv" | "json" | "jsonl" | "yaml" | "yml" | "xml" | "svg"
        )
}

pub fn mime_of(ext: &str) -> &'static str {
    match ext {
        "md" | "markdown" | "mdx" => "text/markdown",
        "txt" | "text" | "log" => "text/plain",
        "json" => "application/json",
        "yaml" | "yml" => "application/yaml",
        "xml" => "application/xml",
        "html" | "htm" => "text/html",
        "csv" => "text/csv",
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "zip" => "application/zip",
        e if CODE.contains(&e) || CONFIG.contains(&e) => "text/plain",
        _ => "application/octet-stream",
    }
}

/// Decodes text the way editors do: BOMs, UTF-8, then Windows-1250 (Polish) for legacy files. None when binary.
pub fn decode(b: &[u8]) -> Option<(String, &'static str)> {
    if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return Some((String::from_utf8_lossy(r).into_owned(), "utf-8-bom"));
    }
    let wide = |r: &[u8], f: fn([u8; 2]) -> u16| {
        String::from_utf16_lossy(
            &r.as_chunks::<2>()
                .0
                .iter()
                .map(|c| f([c[0], c[1]]))
                .collect::<Vec<_>>(),
        )
    };
    if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
        return Some((wide(r, u16::from_le_bytes), "utf-16le"));
    }
    if let Some(r) = b.strip_prefix(&[0xFE, 0xFF]) {
        return Some((wide(r, u16::from_be_bytes), "utf-16be"));
    }
    if b.iter().take(8192).any(|&x| x == 0) {
        return None;
    }
    match std::str::from_utf8(b) {
        Ok(s) => Some((s.to_string(), "utf-8")),
        // A cut at the size limit can split the last character.
        Err(e) if e.valid_up_to() + 4 > b.len() => Some((
            String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
            "utf-8",
        )),
        Err(_) => Some((b.iter().map(|&x| cp1250(x)).collect(), "windows-1250")),
    }
}
fn cp1250(b: u8) -> char {
    const T: [char; 128] = [
        '€', '\u{81}', '‚', '\u{83}', '„', '…', '†', '‡', '\u{88}', '‰', 'Š', '‹', 'Ś', 'Ť', 'Ž',
        'Ź', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '\u{98}', '™', 'š', '›', 'ś', 'ť', 'ž',
        'ź', '\u{a0}', 'ˇ', '˘', 'Ł', '¤', 'Ą', '¦', '§', '¨', '©', 'Ş', '«', '¬', '\u{ad}', '®',
        'Ż', '°', '±', '˛', 'ł', '´', 'µ', '¶', '·', '¸', 'ą', 'ş', '»', 'Ľ', '˝', 'ľ', 'ż', 'Ŕ',
        'Á', 'Â', 'Ă', 'Ä', 'Ĺ', 'Ć', 'Ç', 'Č', 'É', 'Ę', 'Ë', 'Ě', 'Í', 'Î', 'Ď', 'Đ', 'Ń', 'Ň',
        'Ó', 'Ô', 'Ő', 'Ö', '×', 'Ř', 'Ů', 'Ú', 'Ű', 'Ü', 'Ý', 'Ţ', 'ß', 'ŕ', 'á', 'â', 'ă', 'ä',
        'ĺ', 'ć', 'ç', 'č', 'é', 'ę', 'ë', 'ě', 'í', 'î', 'ď', 'đ', 'ń', 'ň', 'ó', 'ô', 'ő', 'ö',
        '÷', 'ř', 'ů', 'ú', 'ű', 'ü', 'ý', 'ţ', '˙',
    ];
    if b < 128 {
        b as char
    } else {
        T[b as usize - 128]
    }
}

macro_rules! re {
    ($n:ident, $s:expr) => {
        static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap());
    };
}
re!(
    WIKI,
    r"!?\[\[([^\]\|#\n]+)(?:#[^\]\|\n]*)?(?:\|[^\]\n]*)?\]\]"
);
re!(
    MDLINK,
    r"!?\[[^\]\n]*\]\(<?([^)>\s]+)>?(?:\s+\x22[^\x22]*\x22)?\)"
);
re!(TAG, r"(?:^|[\s(,;])#([\p{L}][\p{L}\p{N}_/\-]{1,48})");
re!(HREF, r#"(?i)(?:href|src)\s*=\s*["']([^"'#?]+)"#);
re!(
    FILEREF,
    r"(?:^|[\s`'\x22(\[<=])((?:[\w\-.]+[/\\])*[\w\-]{2,}[\w\-.]*\.(?:md|txt|json|ya?ml|xml|pdf|docx|xlsx|csv|html?|png|jpe?g|webp|svg|rs|py|js|ts|tsx|jsx|cs|cpp|h|lua|luau|go|java|toml|sh|ps1|sql|css|svelte|vue|gd))\b"
);
re!(
    HTMLTAG,
    r"(?is)<(script|style|noscript|svg|head)\b.*?</(script|style|noscript|svg|head)>|<!--.*?-->|<[^>]+>"
);
re!(TITLE, r"(?is)<title[^>]*>(.*?)</title>");
re!(SPACES, r"[ \t]{2,}|\n{3,}");

pub fn html_text(h: &str) -> String {
    let t = HTMLTAG.replace_all(h, " \n");
    let t = unescape(&t);
    SPACES
        .replace_all(
            &t.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
            " ",
        )
        .into_owned()
}
fn unescape(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Splits `---` frontmatter from the body. Only the flat subset of YAML that notes use.
pub fn frontmatter(t: &str) -> (Map<String, Value>, &str) {
    let none = (Map::new(), t);
    let Some(r) = t
        .strip_prefix("---\n")
        .or_else(|| t.strip_prefix("---\r\n"))
    else {
        return none;
    };
    let Some(end) = r.find("\n---") else {
        return none;
    };
    let body = r[end + 4..].split_once('\n').map(|x| x.1).unwrap_or("");
    let mut m = Map::new();
    let mut last = String::new();
    for l in r[..end].lines() {
        let l = l.trim_end();
        if let Some(i) = l.trim_start().strip_prefix("- ") {
            if let Some(Value::Array(a)) = m.get_mut(&last) {
                a.push(json!(unquote(i)));
            }
        } else if let Some((k, v)) = l
            .split_once(':')
            .filter(|_| !l.starts_with([' ', '\t', '#']))
        {
            last = k.trim().to_lowercase();
            let v = v.trim();
            let val = if v.is_empty() {
                json!([])
            } else if let Some(x) = v.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
                json!(x
                    .split(',')
                    .map(unquote)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>())
            } else {
                json!(unquote(v))
            };
            m.insert(last.clone(), val);
        }
    }
    (m, body)
}
/// Other names of a note, from `aliases` in its frontmatter. Links and search find it by them.
pub fn aliases(meta: &Map<String, Value>) -> Vec<String> {
    let mut v: Vec<String> = ["aliases", "alias"]
        .iter()
        .filter_map(|k| meta.get(*k))
        .flat_map(|v| match v {
            Value::Array(a) => a
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect(),
            Value::String(s) => s.split(',').map(unquote).collect(),
            _ => vec![],
        })
        .filter(|s| !s.is_empty())
        .collect();
    v.dedup();
    v
}
fn unquote(s: &str) -> String {
    s.trim().trim_matches(['"', '\'']).to_string()
}

pub fn clean_tag(t: &str) -> Option<String> {
    let t = t
        .trim()
        .trim_start_matches('#')
        .trim_end_matches(['-', '/'])
        .to_lowercase()
        .replace(' ', "-");
    let hex = matches!(t.len(), 3 | 6 | 8)
        && t.chars().all(|c| c.is_ascii_hexdigit())
        && t.chars().any(|c| c.is_ascii_digit());
    (!t.is_empty() && !hex).then_some(t)
}

/// Removes fenced and inline code so `#include` or `[[ -f x ]]` in a snippet is not read as a tag or a link.
fn without_code(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut fence = false;
    for l in t.lines() {
        if l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~") {
            fence = !fence;
        } else if !fence {
            out.extend(l.split('`').step_by(2));
        }
        out.push('\n');
    }
    out
}

fn markdown(d: &mut Doc, raw: &str) {
    let raw = raw.replace("\r\n", "\n");
    let (fm, body) = frontmatter(&raw);
    for k in ["tags", "tag", "keywords"] {
        let list: Vec<String> = match fm.get(k) {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect(),
            Some(Value::String(s)) => s.split([',', ' ']).map(String::from).collect(),
            _ => vec![],
        };
        d.tags.extend(list.iter().filter_map(|t| clean_tag(t)));
    }
    let prose = without_code(body);
    d.tags
        .extend(TAG.captures_iter(&prose).filter_map(|c| clean_tag(&c[1])));
    d.links.extend(
        WIKI.captures_iter(&prose)
            .map(|c| (c[1].trim().to_string(), "link")),
    );
    for c in MDLINK.captures_iter(&prose) {
        let u = c[1].split(['#', '?']).next().unwrap_or("");
        if !u.is_empty()
            && !u.contains("://")
            && !u.starts_with("mailto:")
            && !u.starts_with("data:")
        {
            d.links.insert((percent(u), "link"));
        }
    }
    let heading = body.lines().find_map(|l| {
        l.strip_prefix("# ")
            .map(|x| x.trim().trim_matches(['#', '*', ' ']).to_string())
    });
    d.title = fm
        .get("title")
        .and_then(|v| v.as_str())
        .map(String::from)
        .or(heading)
        .unwrap_or_default();
    d.meta.extend(fm);
    d.preview = clip(&plain_md(&prose), 420);
    d.text = body.to_string();
}

fn plain_md(t: &str) -> String {
    re!(IMG, r"!\[[^\]]*\]\([^)]*\)|<[^>]+>");
    re!(LNK, r"\[([^\]]*)\]\([^)]*\)|\[\[(?:[^\]|]*\|)?([^\]]*)\]\]");
    let t = IMG.replace_all(t, " ");
    let t = LNK.replace_all(&t, "$1$2");
    t.lines()
        .filter(|l| !l.starts_with("# ") && !l.starts_with("|--") && !l.trim().is_empty())
        .map(|l| {
            l.trim_start_matches(['#', '>', '-', '*', ' ', '|', '='])
                .trim()
        })
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace("**", "")
        .replace("__", "")
        .replace('`', "")
}

pub fn percent(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (
            b[i],
            b.get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok()),
        ) {
            (b'%', Some(x)) => {
                o.push(x);
                i += 3;
            }
            (c, _) => {
                o.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

fn zip_entry(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let f = z.by_name(name).ok()?;
    let mut s = Vec::new();
    f.take(64 << 20).read_to_end(&mut s).ok()?; // a crafted archive cannot fill memory
    Some(String::from_utf8_lossy(&s).into_owned())
}

/// Office Open XML text: `text` elements joined, one line per `para` element.
fn ooxml(xml: &str, text: &str, para: &str) -> String {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let (mut out, mut on) = (String::new(), false);
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) if e.name().as_ref() == text.as_bytes() => on = true,
            Ok(Event::End(e)) if e.name().as_ref() == text.as_bytes() => on = false,
            Ok(Event::End(e)) if e.name().as_ref() == para.as_bytes() => out.push('\n'),
            Ok(Event::Empty(e))
                if e.name().as_ref() == b"w:tab" || e.name().as_ref() == b"w:br" =>
            {
                out.push(' ')
            }
            Ok(Event::Text(t)) if on => out.push_str(&String::from_utf8_lossy(&t)),
            Ok(Event::GeneralRef(t)) if on => {
                out.push_str(&unescape(&format!("&{};", String::from_utf8_lossy(&t))))
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn core_props(z: &mut zip::ZipArchive<std::fs::File>, d: &mut Doc) {
    let Some(x) = zip_entry(z, "docProps/core.xml") else {
        return;
    };
    for (tag, key) in [
        ("dc:title", "title"),
        ("dc:creator", "author"),
        ("cp:keywords", "keywords"),
    ] {
        let v = ooxml(&x, tag, "-").trim().to_string();
        if !v.is_empty() {
            if key == "title" {
                d.title = v.clone();
            }
            if key == "keywords" {
                d.tags.extend(v.split([',', ';']).filter_map(clean_tag));
            }
            d.meta.insert(key.into(), json!(v));
        }
    }
}

pub fn sheets(path: &Path, max_rows: usize) -> Res<Vec<Value>> {
    use calamine::Reader;
    let mut wb = calamine::open_workbook_auto(path).ctx("Could not read this spreadsheet")?;
    let names = wb.sheet_names().to_vec();
    Ok(names
        .iter()
        .map(|n| match wb.worksheet_range(n) {
            Ok(r) => json!({ "name": n, "total": r.height(), "rows": r.rows().take(max_rows).map(|row| row.iter().take(200).map(|c| c.to_string()).collect::<Vec<_>>()).collect::<Vec<_>>() }),
            Err(e) => json!({ "name": n, "total": 0, "rows": [], "error": e.to_string() }),
        })
        .collect())
}

/// DOCX to simple, script-free HTML for the viewer.
pub fn docx_html(path: &Path) -> Res<String> {
    use quick_xml::events::Event;
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).ctx("Could not open the document")?)
        .ctx("Not a valid DOCX")?;
    let xml = zip_entry(&mut z, "word/document.xml").ok_or("This DOCX has no document body")?;
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut r = quick_xml::Reader::from_str(&xml);
    let (mut out, mut para, mut tag, mut on, mut bold, mut ital) = (
        String::new(),
        String::new(),
        "p".to_string(),
        false,
        false,
        false,
    );
    loop {
        let ev = r.read_event();
        match &ev {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let val = || {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == b"w:val")
                        .map(|a| String::from_utf8_lossy(&a.value).into_owned())
                };
                let off = matches!(val().as_deref(), Some("0") | Some("false"));
                match e.name().as_ref() {
                    b"w:p" if matches!(ev, Ok(Event::Start(_))) => {
                        (para, tag) = (String::new(), "p".into())
                    }
                    b"w:pStyle" => {
                        let v = val().unwrap_or_default().to_lowercase();
                        if v == "title" {
                            tag = "h1".into();
                        } else if v.starts_with("heading") || v.starts_with("nagwek") {
                            tag = format!(
                                "h{}",
                                v.chars()
                                    .last()
                                    .and_then(|c| c.to_digit(10))
                                    .unwrap_or(2)
                                    .clamp(1, 6)
                            );
                        }
                    }
                    b"w:numPr" => tag = "li".into(),
                    b"w:r" => (bold, ital) = (false, false),
                    b"w:b" => bold = !off,
                    b"w:i" => ital = !off,
                    b"w:t" => on = matches!(ev, Ok(Event::Start(_))),
                    b"w:br" => para.push_str("<br>"),
                    b"w:tab" => para.push_str("&emsp;"),
                    b"w:tbl" => out.push_str("<table>"),
                    b"w:tr" => out.push_str("<tr>"),
                    b"w:tc" => out.push_str("<td>"),
                    _ => {}
                }
            }
            Ok(Event::End(e)) => match e.name().as_ref() {
                b"w:t" => on = false,
                b"w:p" => out.push_str(&format!("<{tag}>{para}</{tag}>")),
                b"w:tbl" => out.push_str("</table>"),
                b"w:tr" => out.push_str("</tr>"),
                b"w:tc" => out.push_str("</td>"),
                _ => {}
            },
            Ok(Event::Text(t)) if on => {
                let mut s = esc(&String::from_utf8_lossy(t));
                if bold {
                    s = format!("<b>{s}</b>");
                }
                if ital {
                    s = format!("<i>{s}</i>");
                }
                para.push_str(&s);
            }
            Ok(Event::GeneralRef(t)) if on => {
                para.push_str(&format!("&{};", esc(&String::from_utf8_lossy(t))))
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    Ok(out)
}

fn pdf(path: &Path) -> Res<String> {
    // The PDF library can panic on damaged files; one bad PDF must not stop the index.
    // shortcut: a PDF that takes too long is given up, but its thread runs on until it is done. Move it to a process of its own if that ever hurts.
    let (p, (tx, rx)) = (path.to_path_buf(), std::sync::mpsc::channel());
    std::thread::spawn(move || tx.send(pdf_extract::extract_text(&p)));
    rx.recv_timeout(std::time::Duration::from_secs(20))
        .map_err(|e| match e {
            std::sync::mpsc::RecvTimeoutError::Timeout => "Reading this PDF took too long",
            _ => "This PDF is damaged or uses an unsupported feature",
        })?
        .ctx("Could not read text from this PDF")
}

pub fn extract(path: &Path, size: u64, max: u64) -> Doc {
    extract_read(path, size, max, None)
}
/// `body` is the content of the file where it was already read.
pub fn extract_read(path: &Path, size: u64, max: u64, body: Option<Vec<u8>>) -> Doc {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = ext_of(&name);
    let mut d = Doc::default();
    let r: Res<()> = (|| {
        match (kind_of(&ext), ext.as_str()) {
            ("image", e) if e != "svg" => {
                if let Ok(s) = imagesize::size(path) {
                    d.meta.insert("width".into(), json!(s.width));
                    d.meta.insert("height".into(), json!(s.height));
                }
            }
            (_, "pdf") if size <= max * 12 => d.text = pdf(path)?,
            (_, "docx" | "pptx" | "odt" | "odp" | "epub") if size <= max * 25 => {
                let mut z = zip::ZipArchive::new(std::fs::File::open(path).ctx("Could not open")?)
                    .ctx("This document is damaged")?;
                core_props(&mut z, &mut d);
                match ext.as_str() {
                    "docx" => {
                        d.text = ooxml(
                            &zip_entry(&mut z, "word/document.xml")
                                .ok_or("This DOCX has no document body")?,
                            "w:t",
                            "w:p",
                        )
                    }
                    "pptx" => {
                        for i in 1.. {
                            let Some(x) = zip_entry(&mut z, &format!("ppt/slides/slide{i}.xml"))
                            else {
                                break;
                            };
                            d.text += &ooxml(&x, "a:t", "a:p");
                        }
                    }
                    "epub" => {
                        let names: Vec<String> = z
                            .file_names()
                            .filter(|n| n.ends_with("html") || n.ends_with(".htm"))
                            .map(String::from)
                            .collect();
                        for n in names.iter().take(400) {
                            d.text += &zip_entry(&mut z, n)
                                .map(|h| html_text(&h) + "\n")
                                .unwrap_or_default();
                        }
                    }
                    _ => {
                        d.text = html_text(
                            &zip_entry(&mut z, "content.xml")
                                .ok_or("This document has no content")?,
                        )
                    }
                }
            }
            (_, "xlsx" | "xls" | "xlsm" | "xlsb" | "ods") if size <= max * 8 => {
                for s in sheets(path, 3000)? {
                    d.text += &format!("{}\n", s["name"].as_str().unwrap_or(""));
                    for r in s["rows"].as_array().into_iter().flatten() {
                        d.text += &r
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|c| c.as_str())
                            .filter(|c| !c.is_empty())
                            .collect::<Vec<_>>()
                            .join(" ");
                        d.text.push('\n');
                    }
                }
            }
            _ => {
                let b = match body {
                    Some(b) => b,
                    None => {
                        let mut b = Vec::new();
                        let mut f = std::fs::File::open(path).ctx("Could not open")?.take(8192);
                        f.read_to_end(&mut b).ctx("Could not read")?;
                        // The beginning tells whether it is text at all. The rest of a film or an archive is not needed.
                        if decode(&b).is_some() {
                            f.set_limit(max.saturating_sub(b.len() as u64));
                            f.read_to_end(&mut b).ctx("Could not read")?;
                        }
                        b
                    }
                };
                if let Some((t, enc)) = decode(&b) {
                    if enc != "utf-8" {
                        d.meta.insert("encoding".into(), json!(enc));
                    }
                    match ext.as_str() {
                        "md" | "markdown" | "mdx" => markdown(&mut d, &t),
                        "html" | "htm" | "svg" => {
                            d.title = TITLE
                                .captures(&t)
                                .map(|c| unescape(c[1].trim()))
                                .unwrap_or_default();
                            d.links.extend(
                                HREF.captures_iter(&t)
                                    .map(|c| percent(c[1].trim()))
                                    .filter(|u| !u.contains(':') && !u.starts_with("//"))
                                    .take(500)
                                    .map(|u| (u, "link")),
                            );
                            d.text = html_text(&t);
                        }
                        _ => d.text = t,
                    }
                }
            }
        }
        if size > max && d.text.is_empty() && kind_of(&ext) != "image" {
            return Err(format!(
                "Larger than the {} MB text limit, so only its details are indexed",
                max >> 20
            ));
        }
        Ok(())
    })();
    d.error = r.err();
    // Mentions of another file by name count as references.
    if d.text.len() < 2_000_000 {
        let own = name.to_lowercase();
        d.links.extend(
            FILEREF
                .captures_iter(&d.text)
                .map(|c| c[1].replace('\\', "/"))
                .filter(|r| r.to_lowercase() != own)
                .take(300)
                .map(|r| (r, "reference"))
                .collect::<Vec<_>>(),
        );
    }
    let links = d
        .links
        .iter()
        .filter(|(t, k)| *k == "link" || !d.links.contains(&(t.clone(), "link")))
        .cloned()
        .collect();
    d.links = links;
    d.words = d.text.split_whitespace().count();
    if d.preview.is_empty() {
        d.preview = clip(
            &d.text
                .split_whitespace()
                .take(80)
                .collect::<Vec<_>>()
                .join(" "),
            420,
        );
    }
    if d.title.is_empty() {
        d.title = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or(name);
    }
    d.title = clip(d.title.trim(), 200);
    d
}

const STOP: &str = " the and for that this with from are was were has have had not but you your our can will its they their them then than there here what when where which who how why all any each into onto out over under more most some such only own same too very just also may might must should would could about above after again against because been before being below between both did does doing down during few further her his him she himself itself nor once other those through until while use used using see via per one two three new get set let etc http https www com org html example true false null none undefined return function const var import export class public private static void int string bool self def else elif end nil local type value name file data code note notes nbsp \
 nie jest się sie oraz ale jak czy dla przez przy tym tego jego jej ich być byc był była było były może moze można mozna które ktore który ktory która ktora tylko już juz także takze lub albo bez pod nad niż niz tak gdy ten tej tych jako więc wiec aby żeby zeby kiedy gdzie wszystko bardzo jeszcze jeśli jesli ";

/// The words that say what a document is about, with a weight for how much it uses them.
pub fn terms(title: &str, tags: &BTreeSet<String>, text: &str) -> Vec<(String, f32)> {
    let mut m: std::collections::HashMap<String, f32> = Default::default();
    let mut add = |s: &str, w: f32| {
        for t in s.split(|c: char| !c.is_alphanumeric()) {
            let n = t.chars().count();
            if !(3..=28).contains(&n) || t.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let mut t = t.to_lowercase();
            if STOP.contains(&format!(" {t} ")) {
                continue;
            }
            if n > 4
                && t.is_ascii()
                && t.ends_with('s')
                && !t.ends_with("ss")
                && !t.ends_with("us")
                && !t.ends_with("is")
                && !t.ends_with("ics")
            {
                t.pop();
            }
            *m.entry(t).or_default() += w;
        }
    };
    add(title, 4.0);
    tags.iter().for_each(|t| add(t, 5.0));
    let cut = text
        .char_indices()
        .nth(120_000)
        .map(|x| x.0)
        .unwrap_or(text.len());
    add(&text[..cut], 1.0);
    let mut v: Vec<_> = m.into_iter().map(|(t, n)| (t, 1.0 + n.ln_1p())).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(60);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(name: &str, body: &[u8]) -> Doc {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join(name);
        std::fs::write(&p, body).unwrap();
        extract(&p, body.len() as u64, 8 << 20)
    }
    #[test]
    fn markdown_parts() {
        let d = doc("a.md", b"---\ntitle: My Note\ntags: [Alpha, beta]\nproject: X\n---\n# Head\nText #gamma/x and [[Other Note|alias]] ![](img%20a.png) see config.yaml\n```\n#include [[no]]\n```\n`#nope` color #fff000");
        assert_eq!(d.title, "My Note");
        assert_eq!(
            d.tags.iter().cloned().collect::<Vec<_>>(),
            ["alpha", "beta", "gamma/x"]
        );
        assert!(
            d.links.contains(&("Other Note".into(), "link"))
                && d.links.contains(&("img a.png".into(), "link"))
                && d.links.contains(&("config.yaml".into(), "reference"))
        );
        assert!(!d.links.iter().any(|l| l.0 == "no"));
        assert_eq!(d.meta["project"], "X");
    }
    #[test]
    fn odd_files_never_panic() {
        assert!(doc("x.pdf", b"%PDF-1.4 broken").error.is_some());
        assert!(doc("x.docx", b"nope").error.is_some());
        assert!(doc("x.xlsx", b"nope").error.is_some());
        assert_eq!(doc("x.bin", &[0, 1, 2]).text, "");
        assert_eq!(doc("pl.txt", b"za\xbf\xf3\xb3\xe6").text, "zażółć");
        assert_eq!(doc("u.txt", &[0xff, 0xfe, b'h', 0, b'i', 0]).text, "hi");
        assert_eq!(doc("empty.md", b"").title, "empty");
    }
    #[test]
    fn term_weights() {
        let t = terms(
            "Kernel exploits",
            &BTreeSet::new(),
            "the kernel kernel memory and exploits",
        );
        assert_eq!(t[0].0, "kernel");
        assert!(!t.iter().any(|x| x.0 == "the"));
    }
}
