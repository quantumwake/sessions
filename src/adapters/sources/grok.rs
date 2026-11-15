//! Grok: `~/.grok/sessions/<url-encoded cwd>/<session>/`, with the
//! conversation in `chat_history.jsonl`, the host's own title and recap in
//! `summary.json`, and spend in `usage.json`.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::Value;

use super::{clean_prompt, content_text, dirs, each_json_line, stamp_of, str_at, tool_input, ts, u64_at};
use crate::domain::{Agent, Message, Role, SessionKey, ToolCall, Transcript};
use crate::ports::{Located, SessionSource};

pub struct Grok {
    root: PathBuf,
}

impl Grok {
    pub fn new(home: &Path) -> Self {
        Self { root: home.join(".grok/sessions") }
    }
}

/// usage.json counts cost in ticks of 1e-10 USD.
const TICKS_PER_USD: f64 = 1e10;

fn read_json(path: &Path) -> Value {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The session's prompts from the workspace's `prompt_history.jsonl`,
/// oldest first, with when each was sent.
fn prompt_history(dir: &Path, id: &str) -> Vec<Message> {
    let mut out = Vec::new();
    let Some(workspace) = dir.parent() else { return out };
    let _ = each_json_line(&workspace.join("prompt_history.jsonl"), |v| {
        if str_at(&v, "/session_id") == Some(id) && v.get("is_bash").and_then(Value::as_bool) != Some(true) {
            if let Some(text) = str_at(&v, "/prompt").and_then(clean_prompt) {
                out.push(Message::user(text, ts(str_at(&v, "/timestamp"))));
            }
        }
    });
    out
}

/// Grok compacts `chat_history.jsonl`: what it keeps starts mid-session.
/// The prompts sent before the first one it kept are put back in front,
/// and every kept prompt gets its time from the history.
fn with_history(chat: Vec<Message>, history: &[Message]) -> Vec<Message> {
    let same = |a: &Message, b: &Message| a.text.trim() == b.text.trim();
    let first_kept = chat.iter().filter(|m| m.role == Role::User).find_map(|c| history.iter().position(|h| same(h, c)));
    let mut out: Vec<Message> = history[..first_kept.unwrap_or(history.len())].to_vec();
    let mut from = first_kept.unwrap_or(history.len());
    for mut m in chat {
        if m.role == Role::User {
            if let Some(i) = history[from..].iter().position(|h| same(h, &m)) {
                m.at = history[from + i].at;
                from += i + 1;
            }
        }
        out.push(m);
    }
    out
}

impl SessionSource for Grok {
    fn agent(&self) -> Agent {
        Agent::Grok
    }

    fn discover(&self) -> Vec<Located> {
        dirs(&self.root)
            .flat_map(|workspace| dirs(&workspace).collect::<Vec<_>>())
            .filter_map(|dir| {
                let path = dir.join("chat_history.jsonl");
                let stamp = stamp_of(&[&path, &dir.join("summary.json")])?;
                let id = dir.file_name()?.to_str()?.to_string();
                Some(Located { key: SessionKey::new(Agent::Grok, id), path, stamp })
            })
            .collect()
    }

    fn load(&self, at: &Located) -> Result<Transcript> {
        let dir = at.path.parent().unwrap_or(Path::new("."));
        let mut t = Transcript::default();

        let s = read_json(&dir.join("summary.json"));
        let m = &mut t.meta;
        m.cwd = str_at(&s, "/info/cwd").map(Into::into);
        m.title = str_at(&s, "/generated_title").or_else(|| str_at(&s, "/session_summary")).map(str::to_string);
        m.started = ts(str_at(&s, "/created_at"));
        m.updated = ts(str_at(&s, "/last_active_at").or_else(|| str_at(&s, "/updated_at")));
        m.model = str_at(&s, "/current_model_id").map(str::to_string);
        m.recap = str_at(&s, "/last_recap").or_else(|| str_at(&s, "/last_turn_summary")).map(str::to_string);

        let u = read_json(&dir.join("usage.json"));
        m.tokens_in = u64_at(&u, "/session/inputTokens");
        m.tokens_out = u64_at(&u, "/session/outputTokens");
        m.cost_usd = u64_at(&u, "/session/costUsdTicks").map(|t| t as f64 / TICKS_PER_USD);
        m.subagents = dirs(&dir.join("subagents")).count();

        let mut chat = Vec::new();
        each_json_line(&at.path, |v| match str_at(&v, "/type") {
            Some("user") if v.get("synthetic_reason").is_none() => {
                if let Some(text) = clean_prompt(&content_text(v.get("content").unwrap_or(&Value::Null))) {
                    chat.push(Message::user(text, None));
                }
            }
            Some("assistant") => {
                let text = content_text(v.get("content").unwrap_or(&Value::Null));
                if !text.trim().is_empty() {
                    chat.push(Message::assistant(text, None));
                }
                for call in v.get("tool_calls").and_then(Value::as_array).into_iter().flatten() {
                    let name = str_at(call, "/name").unwrap_or("tool").to_string();
                    chat.push(Message::tool(ToolCall { name, input: tool_input(call.get("arguments")) }, None));
                }
            }
            _ => {}
        })?;
        t.messages = with_history(chat, &prompt_history(dir, &at.key.id));
        Ok(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compacted_prompts_come_back_with_times() {
        let at = ts(Some("2026-09-20T14:51:00Z"));
        let history = vec![Message::user("first", at), Message::user("second", at), Message::user("third", at)];
        let chat = vec![Message::user("second", None), Message::assistant("ok", None), Message::user("third", None)];
        let out = with_history(chat, &history);
        let texts: Vec<&str> = out.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, ["first", "second", "ok", "third"]);
        assert!(out[1].at.is_some() && out[3].at.is_some());
    }
}
