//! Streaming adapters. Anthropic uses its Messages API; OpenAI, Ollama and compatible servers use Chat Completions.
use crate::{secrets, util::*, App};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const API: [&str; 4] = ["anthropic", "openai", "ollama", "custom"];

pub struct Provider {
    pub id: String,
    pub base: String,
    pub key: Option<String>,
    pub max_tokens: u64,
    pub timeout: u64,
    pub params: Value,
}
pub struct Request {
    pub model: String,
    pub system: String,
    pub messages: Vec<Value>, // {role, blocks} in Neuralis' own block format
    pub tools: Vec<Value>,    // {name, description, schema}
    pub effort: String,       // how hard the model works; empty is its own default
    pub fast: bool,
    pub last: bool, // no more tool calls, only an answer
}
#[derive(Default, Debug)]
pub struct Turn {
    pub blocks: Vec<Value>,
    pub input: u64,
    pub output: u64,
    pub stop: String,
    pub model: String, // the one that really answered
}
pub enum Delta<'a> {
    Text(&'a str),
    Thinking(&'a str),
    Tool(&'a str),
}

pub fn load(app: &App, id: &str) -> Res<Provider> {
    if !API.contains(&id) {
        return Err(format!("{id} is not an API provider"));
    }
    let c = app.cfg.read();
    let p = c.s(&format!("/ai/providers/{id}"));
    let mut base = p["base"]
        .as_str()
        .unwrap_or("")
        .trim_end_matches('/')
        .to_string();
    if base.is_empty() {
        return Err("Set this provider's address in Settings, under AI providers".into());
    }
    if id == "ollama" && !base.ends_with("/v1") {
        base += "/v1";
    }
    let key = secrets::get(&c.home, &format!("ai.{id}")).filter(|k| !k.is_empty());
    if key.is_none() && matches!(id, "anthropic" | "openai") {
        return Err(format!(
            "Add your {} API key in Settings, under AI providers",
            if id == "openai" {
                "OpenAI"
            } else {
                "Anthropic"
            }
        ));
    }
    Ok(Provider {
        id: id.into(),
        base,
        key,
        max_tokens: p["maxTokens"].as_u64().unwrap_or(4096),
        timeout: p["timeout"].as_u64().unwrap_or(300).clamp(5, 7200),
        params: p["params"].clone(),
    })
}

fn auth<B>(p: &Provider, r: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
    match (&p.key, p.id == "anthropic") {
        (Some(k), true) => r
            .header("x-api-key", k)
            .header("anthropic-version", "2023-06-01"),
        (Some(k), false) => r.header("Authorization", format!("Bearer {k}")),
        _ => r,
    }
}
fn explain(p: &Provider, code: u16, body: &str) -> String {
    let m = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or(v.get("error"))
                .or(v.get("message"))
                .and_then(|x| x.as_str().map(String::from))
        })
        .unwrap_or_else(|| clip(body.trim(), 300));
    let hint = match code {
        401 | 403 => "The key was not accepted",
        404 => "The address or model was not found",
        429 => "The provider's rate or spending limit was reached",
        500.. => "The provider had a problem",
        _ => "The provider refused the request",
    };
    format!("{hint} ({} {code}). {m}", p.id)
}
fn net(p: &Provider, e: ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => format!("{} did not answer in time", p.id),
        e if p.id == "ollama" => {
            format!("Could not reach Ollama at {}. Is it running? ({e})", p.base)
        }
        e => format!("Could not reach {}: {e}", p.id),
    }
}

pub fn models(p: &Provider) -> Res<Vec<Value>> {
    let url = if p.id == "anthropic" {
        format!("{}/v1/models?limit=100", p.base)
    } else {
        format!("{}/models", p.base)
    };
    let mut r = auth(p, ureq::get(&url))
        .config()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .call()
        .map_err(|e| net(p, e))?;
    let code = r.status().as_u16();
    let body = r.body_mut().read_to_string().ctx("models")?;
    if code >= 300 {
        return Err(explain(p, code, &body));
    }
    let v: Value = serde_json::from_str(&body)
        .map_err(|_| "This address did not answer like an AI provider".to_string())?;
    let list = v["data"]
        .as_array()
        .ok_or("This address did not return a list of models")?;
    Ok(list.iter().map(|m| json!({ "id": m["id"], "name": m["display_name"].as_str().or(m["id"].as_str()), "context": m["max_input_tokens"].as_u64().or(m["context_window"].as_u64()).or(m["context_length"].as_u64()), "created": m["created"].as_i64() })).collect())
}

fn to_anthropic(m: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for x in m {
        let blocks: Vec<Value> = x["blocks"].as_array().into_iter().flatten().filter_map(|b| match b["type"].as_str()? {
            "text" if !b["text"].as_str()?.is_empty() => Some(json!({ "type": "text", "text": b["text"] })),
            "tool_use" => Some(json!({ "type": "tool_use", "id": b["id"], "name": b["name"], "input": b["input"] })),
            "tool_result" => Some(json!({ "type": "tool_result", "tool_use_id": b["tool_use_id"], "content": b["content"], "is_error": b["is_error"].as_bool().unwrap_or(false) })),
            "image" => Some(json!({ "type": "image", "source": { "type": "base64", "media_type": b["mime"], "data": b["data"] } })),
            "thinking" if b["signature"].is_string() => Some(json!({ "type": "thinking", "thinking": b["text"], "signature": b["signature"] })),
            _ => None,
        }).collect();
        if blocks.is_empty() {
            continue;
        }
        match out.last_mut().filter(|l| l["role"] == x["role"]) {
            Some(l) => l["content"].as_array_mut().unwrap().extend(blocks),
            None => out.push(json!({ "role": x["role"], "content": blocks })),
        }
    }
    out
}
fn to_openai(system: &str, m: &[Value]) -> Vec<Value> {
    let mut out = vec![json!({ "role": "system", "content": system })];
    for x in m {
        let (mut text, mut calls, mut imgs) = (String::new(), vec![], vec![]);
        for b in x["blocks"].as_array().into_iter().flatten() {
            match b["type"].as_str() {
                Some("text") => text += b["text"].as_str().unwrap_or(""),
                Some("tool_use") => calls.push(json!({ "id": b["id"], "type": "function", "function": { "name": b["name"], "arguments": b["input"].to_string() } })),
                Some("tool_result") => out.push(json!({ "role": "tool", "tool_call_id": b["tool_use_id"], "content": b["content"] })),
                Some("image") => imgs.push(json!({ "type": "image_url", "image_url": { "url": format!("data:{};base64,{}", b["mime"].as_str().unwrap_or("image/png"), b["data"].as_str().unwrap_or("")) } })),
                _ => {}
            }
        }
        if !text.is_empty() || !calls.is_empty() || !imgs.is_empty() {
            let mut o = json!({ "role": x["role"], "content": text });
            if !imgs.is_empty() {
                imgs.insert(0, json!({ "type": "text", "text": text }));
                o["content"] = json!(imgs);
            }
            if !calls.is_empty() {
                o["tool_calls"] = json!(calls);
            }
            out.push(o);
        }
    }
    out
}

/// Family and version of a Claude model: "claude-opus-5-6" is ("opus", 5, 6). A date behind the name is not a version.
fn claude_version(id: &str) -> Option<(&str, u32, u32)> {
    let mut p = id.strip_prefix("claude-")?.split('-');
    let (family, major) = (p.next()?, p.next()?.parse().ok()?);
    let minor = p.next().and_then(|x| x.parse().ok()).filter(|x| *x < 100);
    Some((family, major, minor.unwrap_or(0)))
}
/// Thinking and effort, in the form the chosen Claude model accepts. Models before 4.6 know neither, except Opus 4.5.
fn claude_effort(b: &mut Value, model: &str, effort: &str, longest: u64) {
    let v = claude_version(model);
    let thinks = v.is_some_and(|(_, a, b)| (a, b) >= (4, 6));
    if !effort.is_empty() && (thinks || v == Some(("opus", 4, 5))) {
        let old = v.is_some_and(|(_, a, b)| (a, b) <= (4, 6));
        b["output_config"] = json!({ "effort": match effort {
            "xhigh" if old => "high",
            "max" if v == Some(("opus", 4, 5)) => "high",
            e => e,
        } });
    }
    if thinks {
        b["thinking"] = json!({ "type": "adaptive", "display": "summarized" });
        // Thinking counts towards the limit, so it gets room of its own on top of the longest answer.
        let room = match effort {
            "low" => 8_000,
            "" | "medium" => 24_000,
            "high" => 40_000,
            _ => 64_000,
        };
        b["max_tokens"] = json!((longest + room)
            .min(if v.is_some_and(|(_, a, _)| a < 5) {
                64_000
            } else {
                128_000
            })
            .max(longest));
    }
}

/// Sends the request and calls `on` for every piece of the answer.
pub fn stream(
    p: &Provider,
    r: &Request,
    stop: &AtomicBool,
    on: &mut dyn FnMut(Delta),
) -> Res<Turn> {
    let claude = p.id == "anthropic";
    let (url, mut body) = if claude {
        let mut b = json!({ "model": r.model, "max_tokens": p.max_tokens, "stream": true, "system": [{ "type": "text", "text": r.system, "cache_control": { "type": "ephemeral" } }], "messages": to_anthropic(&r.messages) });
        if !r.tools.is_empty() {
            b["tools"] = json!(r.tools.iter().map(|t| json!({ "name": t["name"], "description": t["description"], "input_schema": t["schema"] })).collect::<Vec<_>>());
        }
        claude_effort(&mut b, &r.model, &r.effort, p.max_tokens);
        if r.fast {
            b["speed"] = json!("fast");
        }
        // The list of tools stays as it was: a changed one would make the thinking so far invalid.
        if r.last && !r.tools.is_empty() {
            b["tool_choice"] = json!({ "type": "none" });
        }
        (format!("{}/v1/messages", p.base), b)
    } else {
        let mut b = json!({ "model": r.model, "stream": true, "stream_options": { "include_usage": true }, "messages": to_openai(&r.system, &r.messages) });
        b[if p.id == "openai" {
            "max_completion_tokens"
        } else {
            "max_tokens"
        }] = json!(p.max_tokens);
        if !r.tools.is_empty() {
            b["tools"] = json!(r.tools.iter().map(|t| json!({ "type": "function", "function": { "name": t["name"], "description": t["description"], "parameters": t["schema"] } })).collect::<Vec<_>>());
        }
        if r.last && !r.tools.is_empty() {
            b["tool_choice"] = json!("none");
        }
        if !r.effort.is_empty() {
            b["reasoning_effort"] = json!(r.effort);
        }
        (format!("{}/chat/completions", p.base), b)
    };
    if p.params.is_object() {
        crate::config::merge(&mut body, &p.params);
    }
    // The connection is read on its own thread, so Stop works even while the provider is silent.
    let (tx, rx) = mpsc::channel::<Res<String>>();
    let req = auth(p, ureq::post(&url))
        .config()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(p.timeout)))
        .build()
        .header("content-type", "application/json");
    let text = body.to_string();
    let q = Provider {
        id: p.id.clone(),
        base: p.base.clone(),
        key: None,
        max_tokens: 0,
        timeout: 0,
        params: Value::Null,
    };
    std::thread::spawn(move || {
        let mut res = match req.send(text) {
            Ok(r) => r,
            Err(e) => return drop(tx.send(Err(net(&q, e)))),
        };
        let code = res.status().as_u16();
        if code >= 300 {
            let b = res.body_mut().read_to_string().unwrap_or_default();
            return drop(tx.send(Err(explain(&q, code, &b))));
        }
        for l in BufReader::new(res.body_mut().as_reader()).lines() {
            let bad = l.is_err();
            if tx
                .send(l.map_err(|e| format!("The connection to {} was interrupted: {e}", q.id)))
                .is_err()
                || bad
            {
                return;
            }
        }
    });
    let mut a = Assembler::default();
    let mut last = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            a.turn.stop = "stopped".into();
            return Ok(a.finish());
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(l)) => {
                last = Instant::now();
                let Some(d) = l.strip_prefix("data:").map(str::trim) else {
                    continue;
                };
                if d == "[DONE]" {
                    break;
                }
                let v: Value = serde_json::from_str(d).map_err(|_| {
                    format!(
                        "{} sent something that is not valid: {}",
                        p.id,
                        clip(d, 120)
                    )
                })?;
                if let Some(e) = v.get("error").filter(|e| !e.is_null()) {
                    return Err(format!(
                        "{} reported: {}",
                        p.id,
                        e["message"].as_str().unwrap_or(&e.to_string())
                    ));
                }
                if claude {
                    a.anthropic(&v, on)
                } else {
                    a.openai(&v, on)
                }
            }
            Ok(Err(e)) => return Err(e),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) if last.elapsed() > Duration::from_secs(p.timeout) => {
                return Err(format!(
                    "{} stopped sending for {} seconds",
                    p.id, p.timeout
                ))
            }
            Err(_) => {}
        }
    }
    if a.turn.stop.is_empty() && a.turn.blocks.is_empty() && a.args.is_empty() {
        return Err(format!("{} closed the connection without an answer", p.id));
    }
    Ok(a.finish())
}

#[derive(Default)]
struct Assembler {
    turn: Turn,
    args: std::collections::BTreeMap<usize, String>,
    slot: std::collections::BTreeMap<usize, usize>, // provider index -> block
}
impl Assembler {
    fn push(&mut self, k: &str, s: &str) {
        match self.turn.blocks.last_mut().filter(|b| b["type"] == k) {
            Some(b) => {
                if let Value::String(t) = &mut b["text"] {
                    t.push_str(s);
                }
            }
            None => self.turn.blocks.push(json!({ "type": k, "text": s })),
        }
    }
    fn anthropic(&mut self, v: &Value, on: &mut dyn FnMut(Delta)) {
        let i = v["index"].as_u64().unwrap_or(0) as usize;
        match v["type"].as_str().unwrap_or("") {
            "message_start" => {
                let u = &v["message"]["usage"];
                self.turn.model = v["message"]["model"].as_str().unwrap_or("").into();
                self.turn.input = [
                    "input_tokens",
                    "cache_creation_input_tokens",
                    "cache_read_input_tokens",
                ]
                .iter()
                .filter_map(|k| u[k].as_u64())
                .sum();
            }
            "content_block_start" => {
                let b = &v["content_block"];
                match b["type"].as_str() {
                    Some("tool_use") => {
                        self.slot.insert(i, self.turn.blocks.len());
                        self.turn.blocks.push(json!({ "type": "tool_use", "id": b["id"], "name": b["name"], "input": {} }));
                        self.args.insert(i, String::new());
                        on(Delta::Tool(b["name"].as_str().unwrap_or("")));
                    }
                    Some(k @ ("text" | "thinking")) => {
                        self.turn.blocks.push(json!({ "type": k, "text": "" }))
                    }
                    _ => {}
                }
            }
            "content_block_delta" => {
                let d = &v["delta"];
                match d["type"].as_str() {
                    Some("text_delta") => {
                        let s = d["text"].as_str().unwrap_or("");
                        self.push("text", s);
                        on(Delta::Text(s));
                    }
                    Some("thinking_delta") => {
                        let s = d["thinking"].as_str().unwrap_or("");
                        self.push("thinking", s);
                        on(Delta::Thinking(s));
                    }
                    Some("signature_delta") => {
                        if let Some(b) = self.turn.blocks.last_mut() {
                            b["signature"] = d["signature"].clone();
                        }
                    }
                    Some("input_json_delta") => self
                        .args
                        .entry(i)
                        .or_default()
                        .push_str(d["partial_json"].as_str().unwrap_or("")),
                    _ => {}
                }
            }
            "message_delta" => {
                self.turn.output = v["usage"]["output_tokens"]
                    .as_u64()
                    .unwrap_or(self.turn.output);
                self.turn.stop = v["delta"]["stop_reason"]
                    .as_str()
                    .unwrap_or("end_turn")
                    .into();
            }
            _ => {}
        }
    }
    fn openai(&mut self, v: &Value, on: &mut dyn FnMut(Delta)) {
        if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
            self.turn.input = u["prompt_tokens"].as_u64().unwrap_or(0);
            self.turn.output = u["completion_tokens"].as_u64().unwrap_or(0);
        }
        if let Some(m) = v["model"].as_str().filter(|m| !m.is_empty()) {
            self.turn.model = m.into();
        }
        let c = &v["choices"][0];
        let d = &c["delta"];
        if let Some(s) = d["reasoning_content"]
            .as_str()
            .or(d["reasoning"].as_str())
            .filter(|s| !s.is_empty())
        {
            self.push("thinking", s);
            on(Delta::Thinking(s));
        }
        if let Some(s) = d["content"].as_str().filter(|s| !s.is_empty()) {
            self.push("text", s);
            on(Delta::Text(s));
        }
        for t in d["tool_calls"].as_array().into_iter().flatten() {
            let i = t["index"].as_u64().unwrap_or(0) as usize;
            if !self.slot.contains_key(&i) {
                self.slot.insert(i, self.turn.blocks.len());
                let id = t["id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| format!("call_{}", rand_id(6)));
                self.turn.blocks.push(json!({ "type": "tool_use", "id": id, "name": t["function"]["name"], "input": {} }));
                on(Delta::Tool(t["function"]["name"].as_str().unwrap_or("")));
            }
            self.args
                .entry(i)
                .or_default()
                .push_str(t["function"]["arguments"].as_str().unwrap_or(""));
        }
        if let Some(r) = c["finish_reason"].as_str() {
            self.turn.stop = r.into();
        }
    }
    fn finish(mut self) -> Turn {
        for (i, s) in &self.args {
            if let Some(b) = self.slot.get(i).and_then(|b| self.turn.blocks.get_mut(*b)) {
                b["input"] = if s.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(s).unwrap_or_else(|_| json!({ "_invalid": s }))
                };
            }
        }
        // A stopped or cut answer can end in a tool call that never completed; providers reject those later.
        if matches!(self.turn.stop.as_str(), "stopped" | "max_tokens" | "length") {
            self.turn.blocks.retain(|b| b["type"] != "tool_use");
        }
        self.turn.blocks.retain(|b| {
            b["type"] == "tool_use" || b["text"].as_str().is_some_and(|t| !t.is_empty())
        });
        self.turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effort_fits_the_model() {
        let ask = |m: &str, e: &str| {
            let mut b = json!({ "max_tokens": 8192 });
            claude_effort(&mut b, m, e, 8192);
            (
                b["output_config"]["effort"].as_str().map(String::from),
                b["thinking"]["type"].is_string(),
                b["max_tokens"].as_u64().unwrap(),
            )
        };
        let s = |x: &str| Some(x.to_string());
        assert_eq!(ask("claude-opus-5-6", "xhigh"), (s("xhigh"), true, 72_192));
        assert_eq!(ask("claude-opus-5-5", ""), (None, true, 32_192));
        assert_eq!(ask("claude-fable-5", "max"), (s("max"), true, 72_192));
        assert_eq!(ask("claude-opus-4-6", "xhigh"), (s("high"), true, 64_000));
        assert_eq!(
            ask("claude-opus-4-5-20251101", "max"),
            (s("high"), false, 8192)
        );
        assert_eq!(ask("claude-haiku-4-5", "high"), (None, false, 8192));
        assert_eq!(ask("claude-opus-4-20250514", "high"), (None, false, 8192));
        assert_eq!(ask("something-else", "high"), (None, false, 8192));
    }
    #[test]
    fn assembles_both_formats() {
        let mut a = Assembler::default();
        let mut seen = String::new();
        let mut on = |d: Delta| {
            if let Delta::Text(t) = d {
                seen.push_str(t)
            }
        };
        for v in [
            json!({"type":"message_start","message":{"usage":{"input_tokens":10,"cache_read_input_tokens":5}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"lo"}}),
            json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"t1","name":"read_note"}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"note\":"}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"\"a.md\"}"}}),
            json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":7}}),
        ] {
            a.anthropic(&v, &mut on);
        }
        let t = a.finish();
        assert_eq!((t.input, t.output, t.stop.as_str()), (15, 7, "tool_use"));
        assert_eq!(t.blocks[0]["text"], "Hello");
        assert_eq!(t.blocks[1]["input"]["note"], "a.md");
        let mut a = Assembler::default();
        for v in [
            json!({"choices":[{"delta":{"content":"Hi"}}]}),
            json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c","function":{"name":"x","arguments":"{\"a\""}}]}}]}),
            json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":":1}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":3,"completion_tokens":4}}),
        ] {
            a.openai(&v, &mut on);
        }
        let t = a.finish();
        assert_eq!(t.blocks[1]["input"]["a"], 1);
        assert_eq!((t.input, t.output), (3, 4));
        assert_eq!(seen, "HelloHi");
    }
    #[test]
    fn history_converts() {
        let m = vec![
            json!({"role":"user","blocks":[{"type":"text","text":"q"}]}),
            json!({"role":"assistant","blocks":[{"type":"tool_use","id":"1","name":"f","input":{}}]}),
            json!({"role":"user","blocks":[{"type":"tool_result","tool_use_id":"1","content":"r"}]}),
            json!({"role":"user","blocks":[{"type":"text","text":"more"}]}),
        ];
        let a = to_anthropic(&m);
        assert_eq!(a.len(), 3); // consecutive user turns merge
        let o = to_openai("s", &m);
        assert_eq!(o[3]["role"], "tool");
        assert_eq!(o[4]["content"], "more");
    }
}
