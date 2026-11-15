//! Antigravity: `~/.gemini/antigravity-cli/brain/<conversation>/.system_generated/logs/transcript.jsonl`,
//! one step per line; the workspace of each conversation is in `history.jsonl`.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::{Map, Value};

use super::{clean_prompt, dirs, each_json_line, stamp_of, str_at, ts};
use crate::domain::{Agent, Message, SessionKey, ToolCall, Transcript};
use crate::ports::{Located, SessionSource};

pub struct Agy {
    brain: PathBuf,
    history: PathBuf,
}

impl Agy {
    pub fn new(home: &Path) -> Self {
        let root = home.join(".gemini/antigravity-cli");
        Self { brain: root.join("brain"), history: root.join("history.jsonl") }
    }

    fn workspace(&self, id: &str) -> Option<PathBuf> {
        let mut ws = None;
        let _ = each_json_line(&self.history, |v| {
            if str_at(&v, "/conversationId") == Some(id) {
                ws = str_at(&v, "/workspace").map(PathBuf::from);
            }
        });
        ws
    }
}

/// Tool arguments arrive with every value JSON-encoded a second time.
fn decode_args(args: Option<&Value>) -> Value {
    let Some(Value::Object(m)) = args else { return Value::Null };
    let out: Map<String, Value> = m
        .iter()
        .map(|(k, v)| {
            let v = match v {
                Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| v.clone()),
                _ => v.clone(),
            };
            (k.clone(), v)
        })
        .collect();
    Value::Object(out)
}

impl SessionSource for Agy {
    fn agent(&self) -> Agent {
        Agent::Agy
    }

    fn discover(&self) -> Vec<Located> {
        dirs(&self.brain)
            .filter_map(|dir| {
                let path = dir.join(".system_generated/logs/transcript.jsonl");
                let stamp = stamp_of(&[&path])?;
                let id = dir.file_name()?.to_str()?.to_string();
                Some(Located { key: SessionKey::new(Agent::Agy, id), path, stamp })
            })
            .collect()
    }

    fn load(&self, at: &Located) -> Result<Transcript> {
        let mut t = Transcript::default();
        t.meta.cwd = self.workspace(&at.key.id);
        each_json_line(&at.path, |v| {
            let when = ts(str_at(&v, "/created_at"));
            match (str_at(&v, "/type").unwrap_or(""), str_at(&v, "/source").unwrap_or("")) {
                ("USER_INPUT", "USER_EXPLICIT" | "") => {
                    if let Some(text) = str_at(&v, "/content").and_then(clean_prompt) {
                        t.messages.push(Message::user(text, when));
                    }
                }
                ("PLANNER_RESPONSE", _) => {
                    if let Some(text) = str_at(&v, "/content") {
                        t.messages.push(Message::assistant(text, when));
                    }
                    for call in v.get("tool_calls").and_then(Value::as_array).into_iter().flatten() {
                        let name = str_at(call, "/name").unwrap_or("tool").to_string();
                        t.messages.push(Message::tool(ToolCall { name, input: decode_args(call.get("args")) }, when));
                    }
                }
                _ => {}
            }
        })?;
        Ok(t)
    }
}
