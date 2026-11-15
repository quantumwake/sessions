use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;

/// What a host recorded about a session, normalized. Every field is
/// optional: hosts record different things.
#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub title: Option<String>,
    pub cwd: Option<PathBuf>,
    pub branch: Option<String>,
    pub model: Option<String>,
    pub started: Option<DateTime<Utc>>,
    pub updated: Option<DateTime<Utc>>,
    /// The host's own recap of the session, when it writes one.
    pub recap: Option<String>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub cost_usd: Option<f64>,
    pub links: Vec<String>,
    pub subagents: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, Serialize)]
pub struct ToolCall {
    pub name: String,
    pub input: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct Message {
    pub role: Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<DateTime<Utc>>,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolCall>,
}

impl Message {
    pub fn user(text: impl Into<String>, at: Option<DateTime<Utc>>) -> Self {
        Self { role: Role::User, at, text: text.into(), tools: vec![] }
    }

    pub fn assistant(text: impl Into<String>, at: Option<DateTime<Utc>>) -> Self {
        Self { role: Role::Assistant, at, text: text.into(), tools: vec![] }
    }

    pub fn tool(call: ToolCall, at: Option<DateTime<Utc>>) -> Self {
        Self { role: Role::Assistant, at, text: String::new(), tools: vec![call] }
    }
}

/// One session as an adapter read it: what the host says about it, then
/// the conversation in order.
#[derive(Clone, Debug, Default)]
pub struct Transcript {
    pub meta: Meta,
    pub messages: Vec<Message>,
}

impl Transcript {
    /// Merges runs of assistant messages (hosts write one reply as many
    /// lines: a block, a tool call, another block) into one turn each.
    pub fn compact(mut self) -> Self {
        let mut out: Vec<Message> = Vec::with_capacity(self.messages.len());
        for m in self.messages.drain(..) {
            match out.last_mut() {
                Some(prev) if prev.role == Role::Assistant && m.role == Role::Assistant => {
                    if !m.text.is_empty() {
                        if !prev.text.is_empty() {
                            prev.text.push_str("\n\n");
                        }
                        prev.text.push_str(&m.text);
                    }
                    prev.tools.extend(m.tools);
                    prev.at = prev.at.or(m.at);
                }
                _ => out.push(m),
            }
        }
        self.messages = out;
        self
    }

    pub fn first_at(&self) -> Option<DateTime<Utc>> {
        self.messages.iter().find_map(|m| m.at)
    }

    pub fn last_at(&self) -> Option<DateTime<Utc>> {
        self.messages.iter().rev().find_map(|m| m.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_merges_assistant_runs_only() {
        let call = ToolCall { name: "Read".into(), input: Value::Null };
        let t = Transcript {
            meta: Meta::default(),
            messages: vec![
                Message::user("hi", None),
                Message::assistant("one", None),
                Message::tool(call, None),
                Message::assistant("two", None),
                Message::user("again", None),
            ],
        }
        .compact();
        assert_eq!(t.messages.len(), 3);
        assert_eq!(t.messages[1].text, "one\n\ntwo");
        assert_eq!(t.messages[1].tools.len(), 1);
    }
}
