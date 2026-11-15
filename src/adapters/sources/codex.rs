//! Codex: `~/.codex/sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl`; thread
//! names in `~/.codex/session_index.jsonl`.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{clean_prompt, each_json_line, stamp_of, str_at, tool_input, ts, u64_at};
use crate::domain::{Agent, Message, SessionKey, ToolCall, Transcript};
use crate::ports::{Located, SessionSource};

pub struct Codex {
    root: PathBuf,
    index: PathBuf,
}

impl Codex {
    pub fn new(home: &Path) -> Self {
        Self { root: home.join(".codex/sessions"), index: home.join(".codex/session_index.jsonl") }
    }

    fn thread_name(&self, id: &str) -> Option<String> {
        let mut name = None;
        let _ = each_json_line(&self.index, |v| {
            if str_at(&v, "/id") == Some(id) {
                name = str_at(&v, "/thread_name").map(str::to_string);
            }
        });
        name
    }
}

fn rollouts(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            rollouts(&p, out);
        } else if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("rollout-") && n.ends_with(".jsonl")) {
            out.push(p);
        }
    }
}

impl SessionSource for Codex {
    fn agent(&self) -> Agent {
        Agent::Codex
    }

    fn discover(&self) -> Vec<Located> {
        let mut files = Vec::new();
        rollouts(&self.root, &mut files);
        files
            .into_iter()
            .filter_map(|path| {
                let stem = path.file_stem()?.to_str()?;
                let id = stem.get(stem.len().checked_sub(36)?..)?.to_string();
                let stamp = stamp_of(&[&path])?;
                Some(Located { key: SessionKey::new(Agent::Codex, id), path, stamp })
            })
            .collect()
    }

    fn load(&self, at: &Located) -> Result<Transcript> {
        let mut t = Transcript::default();
        each_json_line(&at.path, |v| {
            let when = ts(str_at(&v, "/timestamp"));
            let p = v.get("payload").cloned().unwrap_or_default();
            match (str_at(&v, "/type").unwrap_or(""), str_at(&p, "/type").unwrap_or("")) {
                ("session_meta", _) => {
                    t.meta.cwd = str_at(&p, "/cwd").map(Into::into);
                    t.meta.started = ts(str_at(&p, "/timestamp"));
                    t.meta.branch = str_at(&p, "/git/branch").map(str::to_string);
                }
                ("turn_context", _) => t.meta.model = str_at(&p, "/model").map(str::to_string).or(t.meta.model.take()),
                ("event_msg", "user_message") => {
                    if let Some(text) = str_at(&p, "/message").and_then(clean_prompt) {
                        t.messages.push(Message::user(text, when));
                    }
                }
                ("event_msg", "agent_message") => {
                    if let Some(text) = str_at(&p, "/message") {
                        t.messages.push(Message::assistant(text, when));
                    }
                }
                ("event_msg", "token_count") => {
                    t.meta.tokens_in = u64_at(&p, "/info/total_token_usage/input_tokens").or(t.meta.tokens_in);
                    t.meta.tokens_out = u64_at(&p, "/info/total_token_usage/output_tokens").or(t.meta.tokens_out);
                }
                ("response_item", "function_call") | ("response_item", "custom_tool_call") => {
                    let name = str_at(&p, "/name").unwrap_or("tool").to_string();
                    let input = tool_input(p.get("arguments").or_else(|| p.get("input")));
                    t.messages.push(Message::tool(ToolCall { name, input }, when));
                }
                _ => {}
            }
        })?;
        t.meta.title = self.thread_name(&at.key.id);
        Ok(t)
    }
}
