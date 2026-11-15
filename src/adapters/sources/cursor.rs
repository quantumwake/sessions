//! Cursor's agent CLI: `~/.cursor/chats/<hash>/<chat>/meta.json` names the
//! chat and its directory; the conversation is in
//! `~/.cursor/projects/<slug>/agent-transcripts/<chat>/<chat>.jsonl`, and
//! the prompts alone in the chat's `prompt_history.json`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::Value;

use super::{clean_prompt, content_text, dirs, each_json_line, stamp_of, str_at, ts_ms};
use crate::domain::{Agent, Message, Role, SessionKey, ToolCall, Transcript};
use crate::ports::{Located, SessionSource};

pub struct Cursor {
    chats: PathBuf,
    projects: PathBuf,
}

impl Cursor {
    pub fn new(home: &Path) -> Self {
        Self { chats: home.join(".cursor/chats"), projects: home.join(".cursor/projects") }
    }

    fn chat_dirs(&self) -> impl Iterator<Item = PathBuf> + '_ {
        dirs(&self.chats).flat_map(|h| dirs(&h).collect::<Vec<_>>()).filter(|d| d.join("meta.json").is_file())
    }

    fn transcripts(&self) -> HashMap<String, PathBuf> {
        dirs(&self.projects)
            .flat_map(|p| dirs(&p.join("agent-transcripts")).collect::<Vec<_>>())
            .filter_map(|d| {
                let id = d.file_name()?.to_str()?.to_string();
                let f = d.join(format!("{id}.jsonl"));
                f.is_file().then_some((id, f))
            })
            .collect()
    }
}

impl SessionSource for Cursor {
    fn agent(&self) -> Agent {
        Agent::Cursor
    }

    fn discover(&self) -> Vec<Located> {
        let transcripts = self.transcripts();
        self.chat_dirs()
            .filter_map(|dir| {
                let id = dir.file_name()?.to_str()?.to_string();
                let meta = dir.join("meta.json");
                let path = transcripts.get(&id).cloned().unwrap_or_else(|| meta.clone());
                let stamp = stamp_of(&[&meta, &path, &dir.join("prompt_history.json")])?;
                Some(Located { key: SessionKey::new(Agent::Cursor, id), path, stamp })
            })
            .collect()
    }

    fn load(&self, at: &Located) -> Result<Transcript> {
        let id = &at.key.id;
        let dir = self.chat_dirs().find(|d| d.file_name().and_then(|n| n.to_str()) == Some(id.as_str()));
        let read = |name: &str| -> Value {
            dir.as_ref().and_then(|d| std::fs::read(d.join(name)).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
        };

        let mut t = Transcript::default();
        let meta = read("meta.json");
        t.meta.title = str_at(&meta, "/title").map(str::to_string);
        t.meta.cwd = str_at(&meta, "/cwd").map(Into::into);
        t.meta.started = ts_ms(meta.get("createdAtMs").and_then(Value::as_i64));
        t.meta.updated = ts_ms(meta.get("updatedAtMs").and_then(Value::as_i64));

        if at.path.extension().is_some_and(|x| x == "jsonl") {
            each_json_line(&at.path, |v| {
                let blocks = v.pointer("/message/content").unwrap_or(&Value::Null);
                match str_at(&v, "/role") {
                    Some("user") => {
                        if let Some(text) = clean_prompt(&content_text(blocks)) {
                            t.messages.push(Message::user(text, None));
                        }
                    }
                    Some("assistant") => {
                        for b in blocks.as_array().into_iter().flatten() {
                            match str_at(b, "/type") {
                                Some("text") => t.messages.push(Message::assistant(str_at(b, "/text").unwrap_or(""), None)),
                                Some("tool_use") => {
                                    let name = str_at(b, "/name").unwrap_or("tool").to_string();
                                    let input = b.get("input").cloned().unwrap_or(Value::Null);
                                    t.messages.push(Message::tool(ToolCall { name, input }, None));
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            })?;
        }

        // A chat whose transcript is gone still has what was asked.
        if !t.messages.iter().any(|m| m.role == Role::User) {
            if let Value::Array(prompts) = read("prompt_history.json") {
                t.messages = prompts.iter().filter_map(Value::as_str).filter_map(clean_prompt).map(|p| Message::user(p, None)).collect();
            }
        }
        Ok(t)
    }
}
