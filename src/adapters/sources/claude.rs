//! Claude Code: `~/.claude/projects/<slug>/<session>.jsonl`, one line per
//! event; subagents under `<session>/subagents/`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::Value;

use super::{clean_prompt, content_text, dirs, each_json_line_matching, stamp_of, str_at, ts, u64_at};
use crate::domain::{Agent, Message, SessionKey, ToolCall, Transcript};
use crate::ports::{Located, SessionSource};

pub struct Claude {
    root: PathBuf,
}

impl Claude {
    pub fn new(home: &Path) -> Self {
        Self { root: home.join(".claude/projects") }
    }
}

/// Lines the reader uses; the rest (attachments, API request records,
/// file snapshots) are most of the bytes and are skipped unparsed.
const WANTED: [&[u8]; 6] =
    [b"\"type\":\"user\"", b"\"type\":\"assistant\"", b"\"type\":\"ai-title\"", b"\"type\":\"summary\"", b"\"type\":\"pr-link\"", b"\"type\":\"cost-state\""];

impl SessionSource for Claude {
    fn agent(&self) -> Agent {
        Agent::Claude
    }

    fn discover(&self) -> Vec<Located> {
        dirs(&self.root)
            .flat_map(|project| std::fs::read_dir(project).into_iter().flatten().flatten())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .filter_map(|path| {
                let id = path.file_stem()?.to_str()?.to_string();
                let stamp = stamp_of(&[&path])?;
                Some(Located { key: SessionKey::new(Agent::Claude, id), path, stamp })
            })
            .collect()
    }

    fn load(&self, at: &Located) -> Result<Transcript> {
        let mut t = Transcript::default();
        let mut usage: HashMap<String, (u64, u64)> = HashMap::new();
        let mut summary = None;

        each_json_line_matching(&at.path, &WANTED, |v| {
            let at_ts = ts(str_at(&v, "/timestamp"));
            if let Some(cwd) = str_at(&v, "/cwd") {
                t.meta.cwd = Some(cwd.into());
            }
            if let Some(b) = str_at(&v, "/gitBranch").filter(|b| *b != "HEAD") {
                t.meta.branch = Some(b.into());
            }
            let sidechain = v.get("isSidechain").and_then(Value::as_bool).unwrap_or(false);
            match str_at(&v, "/type").unwrap_or("") {
                "ai-title" => t.meta.title = str_at(&v, "/aiTitle").map(str::to_string),
                "summary" => summary = str_at(&v, "/summary").map(str::to_string),
                "pr-link" => {
                    if let Some(u) = str_at(&v, "/prUrl").filter(|u| !t.meta.links.iter().any(|l| l == u)) {
                        t.meta.links.push(u.to_string());
                    }
                }
                "cost-state" => t.meta.cost_usd = v.get("totalCostUSD").and_then(Value::as_f64),
                "user" if !sidechain && v.get("isMeta").and_then(Value::as_bool) != Some(true) => {
                    let content = v.pointer("/message/content").unwrap_or(&Value::Null);
                    let is_result = content
                        .as_array()
                        .is_some_and(|b| b.iter().any(|b| str_at(b, "/type") == Some("tool_result")));
                    if !is_result {
                        if let Some(text) = clean_prompt(&content_text(content)) {
                            t.messages.push(Message::user(text, at_ts));
                        }
                    }
                }
                "assistant" if !sidechain => {
                    let msg = v.get("message").unwrap_or(&Value::Null);
                    if let Some(m) = str_at(msg, "/model").filter(|m| !m.starts_with('<')) {
                        t.meta.model = Some(m.to_string());
                    }
                    if let Some(id) = str_at(msg, "/id") {
                        let input = ["/usage/input_tokens", "/usage/cache_read_input_tokens", "/usage/cache_creation_input_tokens"]
                            .iter()
                            .filter_map(|p| u64_at(msg, p))
                            .sum();
                        usage.insert(id.to_string(), (input, u64_at(msg, "/usage/output_tokens").unwrap_or(0)));
                    }
                    for block in msg.get("content").and_then(Value::as_array).into_iter().flatten() {
                        match str_at(block, "/type") {
                            Some("text") => {
                                if let Some(text) = str_at(block, "/text") {
                                    t.messages.push(Message::assistant(text, at_ts));
                                }
                            }
                            Some("tool_use") => {
                                let name = str_at(block, "/name").unwrap_or("tool").to_string();
                                let input = block.get("input").cloned().unwrap_or(Value::Null);
                                t.messages.push(Message::tool(ToolCall { name, input }, at_ts));
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        })?;

        t.meta.title = t.meta.title.or(summary);
        if !usage.is_empty() {
            t.meta.tokens_in = Some(usage.values().map(|u| u.0).sum());
            t.meta.tokens_out = Some(usage.values().map(|u| u.1).sum());
        }
        let sub = at.path.with_extension("").join("subagents");
        t.meta.subagents = std::fs::read_dir(sub).map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "jsonl")).count()).unwrap_or(0);
        Ok(t)
    }
}
