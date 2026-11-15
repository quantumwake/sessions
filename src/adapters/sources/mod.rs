//! One [`SessionSource`](crate::ports::SessionSource) per agent CLI. Each
//! file is the only place that knows its host's on-disk format; none of
//! these formats is a public contract.

mod agy;
mod claude;
mod codex;
mod cursor;
mod grok;

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::Result;
use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;

use crate::domain::text::{between, strip_tag};
use crate::domain::Agent;
use crate::ports::{SessionSource, Stamp};

pub use agy::Agy;
pub use claude::Claude;
pub use codex::Codex;
pub use cursor::Cursor;
pub use grok::Grok;

/// The sources for `agents`, reading under `home`.
pub fn sources(home: &Path, agents: &[Agent]) -> Vec<Box<dyn SessionSource>> {
    agents
        .iter()
        .map(|a| -> Box<dyn SessionSource> {
            match a {
                Agent::Claude => Box::new(Claude::new(home)),
                Agent::Codex => Box::new(Codex::new(home)),
                Agent::Grok => Box::new(Grok::new(home)),
                Agent::Agy => Box::new(Agy::new(home)),
                Agent::Cursor => Box::new(Cursor::new(home)),
            }
        })
        .collect()
}

/// The combined stamp of a session's files; None if the first is missing.
fn stamp_of(paths: &[&Path]) -> Option<Stamp> {
    let mut stamp = Stamp::default();
    for (i, p) in paths.iter().enumerate() {
        let Ok(md) = std::fs::metadata(p) else {
            if i == 0 {
                return None;
            }
            continue;
        };
        stamp.bytes += md.len();
        let ms = md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
        stamp.modified_ms = stamp.modified_ms.max(ms);
    }
    Some(stamp)
}

/// Calls `f` with each line of a JSON-lines file. A torn last line (the
/// host is still writing) is skipped, as is any line that is not JSON.
fn each_json_line(path: &Path, f: impl FnMut(Value)) -> Result<()> {
    each_json_line_matching(path, &[], f)
}

/// [`each_json_line`] for lines holding one of `needles` (all lines when
/// empty); the others are skipped without being parsed.
fn each_json_line_matching(path: &Path, needles: &[&[u8]], mut f: impl FnMut(Value)) -> Result<()> {
    let finders: Vec<memchr::memmem::Finder> = needles.iter().map(|n| memchr::memmem::Finder::new(n)).collect();
    let mut r = BufReader::with_capacity(1 << 20, File::open(path)?);
    let mut line = Vec::new();
    loop {
        line.clear();
        if r.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if !finders.is_empty() && !finders.iter().any(|m| m.find(&line).is_some()) {
            continue;
        }
        if let Ok(v) = serde_json::from_slice::<Value>(&line) {
            f(v);
        }
    }
}

fn dirs(path: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir())
}

fn str_at<'a>(v: &'a Value, ptr: &str) -> Option<&'a str> {
    v.pointer(ptr).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn u64_at(v: &Value, ptr: &str) -> Option<u64> {
    v.pointer(ptr).and_then(Value::as_u64)
}

fn ts(s: Option<&str>) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s?).ok().map(|t| t.with_timezone(&Utc))
}

fn ts_ms(ms: Option<i64>) -> Option<DateTime<Utc>> {
    Utc.timestamp_millis_opt(ms?).single()
}

/// The text of a message's content: a string, or the text blocks of an array.
fn content_text(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str).is_none_or(|t| t == "text" || t == "input_text"))
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// A tool input as JSON: hosts that pass arguments as a JSON string get
/// them parsed.
fn tool_input(v: Option<&Value>) -> Value {
    match v {
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.clone())),
        Some(v) => v.clone(),
        None => Value::Null,
    }
}

/// What a person typed, without the scaffolding hosts wrap around it.
/// None when the message is host noise (command output, reminders).
fn clean_prompt(raw: &str) -> Option<String> {
    let t = raw.trim_start();
    const NOISE: [&str; 6] = [
        "<local-command-stdout>",
        "<local-command-stderr>",
        "<local-command-caveat>",
        "<task-notification>",
        "Caveat:",
        "[Request interrupted",
    ];
    if NOISE.iter().any(|n| t.starts_with(n)) {
        return None;
    }
    if let Some(name) = between(t, "command-name") {
        let args = between(t, "command-args").unwrap_or("");
        return Some(format!("{name} {args}").trim().to_string());
    }
    let s = between(t, "user_query").or_else(|| between(t, "USER_REQUEST")).map(str::to_string).unwrap_or_else(|| t.to_string());
    let s = ["system-reminder", "timestamp", "user_info", "ADDITIONAL_METADATA", "attached_files"]
        .iter()
        .fold(s, |s, tag| strip_tag(&s, tag));
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_lose_host_scaffolding() {
        assert_eq!(clean_prompt("<command-name>/arm</command-name><command-args></command-args>").as_deref(), Some("/arm"));
        assert_eq!(clean_prompt("<local-command-stdout>x</local-command-stdout>"), None);
        assert_eq!(clean_prompt("<timestamp>Mon</timestamp>\n<user_query>\nread it\n</user_query>").as_deref(), Some("read it"));
        assert_eq!(clean_prompt("<system-reminder>r</system-reminder>"), None);
        assert_eq!(clean_prompt("<system-reminder>r</system-reminder>do it").as_deref(), Some("do it"));
        assert_eq!(clean_prompt("<USER_REQUEST>\nhi\n</USER_REQUEST>\n<ADDITIONAL_METADATA>t</ADDITIONAL_METADATA>").as_deref(), Some("hi"));
    }
}
