//! The digest of a session: what it was for, what it touched, how it went.
//! Built from a [`Transcript`] alone, so every agent is summarized the same
//! way.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::agent::SessionKey;
use super::text::{clip, headline};
use super::transcript::{Role, ToolCall, Transcript};

/// What a tool call did, coarsely. The rhythm is drawn in these channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Beat {
    Prompt = 0,
    Reply = 1,
    Read = 2,
    Edit = 3,
    Run = 4,
    Web = 5,
    Delegate = 6,
    Other = 7,
}

pub const CHANNELS: usize = 8;
/// Columns in a session's rhythm.
pub const RHYTHM_BINS: usize = 96;

impl Beat {
    /// Classifies by tool name across hosts. Order matters: bookkeeping
    /// (todos, plans, tool lookup) first, so `todo_write` is not an edit;
    /// shell control before edits, so `write_stdin` is a command.
    pub fn of(call: &ToolCall) -> Beat {
        let n = call.name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
        if n == "task" || n == "agent" {
            Beat::Delegate
        } else if has(&["todo", "plan", "task", "tool", "skill", "question", "schedule", "cron", "notification", "docs__"]) {
            Beat::Other
        } else if has(&["bash", "shell", "exec", "run_command", "terminal", "command", "stdin", "monitor"]) {
            Beat::Run
        } else if has(&["agent", "message", "conversation", "subscription", "parley", "delegate", "spawn"]) {
            Beat::Delegate
        } else if has(&["web", "fetch", "browser", "chrome", "url", "navigate"]) {
            Beat::Web
        } else if has(&["edit", "write", "patch", "replace", "create_file", "delete", "notebook"]) {
            Beat::Edit
        } else if has(&["read", "view", "grep", "glob", "search", "list", "find", "open", "cat", "ls"]) {
            Beat::Read
        } else {
            Beat::Other
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stats {
    pub prompts: usize,
    pub replies: usize,
    pub tool_calls: usize,
    pub subagents: usize,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub cost_usd: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileAsset {
    pub path: String,
    pub reads: u32,
    pub edits: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolCount {
    pub name: String,
    pub count: u32,
}

/// What a session touched.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Assets {
    /// Edited files first, then by how often they were touched.
    pub files: Vec<FileAsset>,
    /// Shell commands, oldest first, deduplicated.
    pub commands: Vec<String>,
    /// Pull requests, issues and links the host recorded.
    pub links: Vec<String>,
    pub tools: Vec<ToolCount>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub key: SessionKey,
    pub title: String,
    pub cwd: Option<PathBuf>,
    pub branch: Option<String>,
    pub model: Option<String>,
    pub started: Option<DateTime<Utc>>,
    pub updated: DateTime<Utc>,
    /// The first real prompt: what the session set out to do.
    pub goal: Option<String>,
    /// The last thing the agent said.
    pub outcome: Option<String>,
    /// The host's own recap, when it writes one.
    pub recap: Option<String>,
    pub stats: Stats,
    pub assets: Assets,
    /// [`RHYTHM_BINS`] columns over the session in order; each column counts
    /// beats per [`Beat`] channel.
    pub rhythm: Vec<[u16; CHANNELS]>,
    /// When prompts were sent (ms since the epoch), at most [`MAX_MOMENTS`].
    pub moments: Vec<i64>,
    pub source: PathBuf,
    pub bytes: u64,
}

const MAX_FILES: usize = 200;
const MAX_COMMANDS: usize = 120;
pub const MAX_MOMENTS: usize = 400;

/// The digest of `t`. `modified` stands in for the update time when the
/// host recorded none.
pub fn digest(key: SessionKey, t: &Transcript, source: PathBuf, bytes: u64, modified: DateTime<Utc>) -> Session {
    let meta = &t.meta;
    let cwd = meta.cwd.clone();
    let goal = t
        .messages
        .iter()
        .filter(|m| m.role == Role::User)
        .map(|m| m.text.trim())
        .find(|s| s.chars().count() >= 12 && !s.starts_with('/'))
        .or_else(|| t.messages.iter().find(|m| m.role == Role::User).map(|m| m.text.trim()))
        .filter(|s| !s.is_empty())
        .map(|s| clip(s, 900));
    let outcome = t
        .messages
        .iter()
        .rev()
        .find(|m| m.role == Role::Assistant && !m.text.trim().is_empty())
        .map(|m| tail(&m.text, 900));
    let title = meta
        .title
        .as_deref()
        .map(|s| headline(s, 90))
        .filter(|s| !s.is_empty())
        .or_else(|| goal.as_deref().map(|g| headline(g, 90)))
        .unwrap_or_else(|| "untitled session".into());

    let mut stats = Stats {
        subagents: meta.subagents,
        tokens_in: meta.tokens_in,
        tokens_out: meta.tokens_out,
        cost_usd: meta.cost_usd,
        ..Stats::default()
    };
    let mut beats = Vec::new();
    let mut files: BTreeMap<String, FileAsset> = BTreeMap::new();
    let mut tools: BTreeMap<String, u32> = BTreeMap::new();
    let mut commands: Vec<String> = Vec::new();
    let mut links: Vec<String> = meta.links.clone();

    for m in &t.messages {
        match m.role {
            Role::User => {
                stats.prompts += 1;
                beats.push(Beat::Prompt);
            }
            Role::Assistant if !m.text.trim().is_empty() => {
                stats.replies += 1;
                beats.push(Beat::Reply);
            }
            Role::Assistant => {}
        }
        collect_links(&m.text, &mut links);
        for call in &m.tools {
            stats.tool_calls += 1;
            let beat = Beat::of(call);
            beats.push(beat);
            *tools.entry(call.name.clone()).or_default() += 1;
            for (path, edit) in touched(call, beat, cwd.as_deref()) {
                let f = files.entry(path.clone()).or_insert(FileAsset { path, reads: 0, edits: 0 });
                if edit { f.edits += 1 } else { f.reads += 1 }
            }
            if beat == Beat::Run {
                if let Some(c) = command(&call.input) {
                    collect_links(&c, &mut links);
                    if !commands.contains(&c) {
                        commands.push(c);
                    }
                }
            }
        }
    }

    let mut files: Vec<FileAsset> = files.into_values().collect();
    files.sort_by(|a, b| (b.edits > 0).cmp(&(a.edits > 0)).then((b.edits + b.reads).cmp(&(a.edits + a.reads))));
    files.truncate(MAX_FILES);
    if commands.len() > MAX_COMMANDS {
        commands.drain(..commands.len() - MAX_COMMANDS);
    }
    let mut tools: Vec<ToolCount> = tools.into_iter().map(|(name, count)| ToolCount { name, count }).collect();
    tools.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
    links.dedup();

    Session {
        key,
        title,
        cwd,
        branch: meta.branch.clone(),
        model: meta.model.clone(),
        started: meta.started.or_else(|| t.first_at()),
        // Not the file's mtime when the host recorded times: hosts touch
        // their files long after a session ends.
        updated: meta.updated.or_else(|| t.last_at()).unwrap_or(modified),
        goal,
        outcome,
        recap: meta.recap.as_deref().map(|r| clip(r, 900)),
        stats,
        assets: Assets { files, commands: commands.into_iter().map(|c| clip(&c, 400)).collect(), links, tools },
        rhythm: rhythm(&beats),
        moments: moments(t),
        source,
        bytes,
    }
}

/// The end of `s`: at most `max` characters, starting at a paragraph
/// when one fits. A final turn narrates as it goes; its end is the result.
fn tail(s: &str, max: usize) -> String {
    let s = s.trim();
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let cut = s.char_indices().nth(n - max).map_or(0, |(i, _)| i);
    let rest = &s[cut..];
    match rest.find("\n\n") {
        Some(p) if p < rest.len() / 2 => format!("…\n\n{}", rest[p..].trim_start()),
        _ => format!("…{}", rest.trim_start()),
    }
}

/// The searchable text of `t`: every prompt, reply and command.
pub fn corpus(t: &Transcript) -> String {
    let mut out = String::new();
    for m in &t.messages {
        if !m.text.is_empty() {
            out.push_str(&m.text);
            out.push('\n');
        }
        for call in &m.tools {
            if let Some(c) = command(&call.input) {
                out.push_str("$ ");
                out.push_str(&c);
                out.push('\n');
            }
        }
    }
    out
}

fn moments(t: &Transcript) -> Vec<i64> {
    let all: Vec<i64> = t.messages.iter().filter(|m| m.role == Role::User).filter_map(|m| m.at).map(|a| a.timestamp_millis()).collect();
    if all.len() <= MAX_MOMENTS {
        return all;
    }
    (0..MAX_MOMENTS).map(|i| all[i * all.len() / MAX_MOMENTS]).collect()
}

fn rhythm(beats: &[Beat]) -> Vec<[u16; CHANNELS]> {
    let bins = beats.len().min(RHYTHM_BINS);
    let mut out = vec![[0u16; CHANNELS]; bins];
    for (i, b) in beats.iter().enumerate() {
        let col = &mut out[i * bins / beats.len()];
        col[*b as usize] = col[*b as usize].saturating_add(1);
    }
    out
}

const PATH_KEYS: [&str; 9] =
    ["file_path", "path", "target_file", "notebook_path", "filePath", "AbsolutePath", "TargetFile", "file", "filename"];

/// The files a call read or edited: (path, edited).
fn touched(call: &ToolCall, beat: Beat, cwd: Option<&Path>) -> Vec<(String, bool)> {
    let edit = beat == Beat::Edit;
    let mut out: Vec<(String, bool)> = patch_files(&call.input).into_iter().map(|p| (p, true)).collect();
    // A search's path is where it looked, not a file it read.
    let n = call.name.to_ascii_lowercase();
    let search = ["grep", "glob", "search", "find", "list"].iter().any(|s| n.contains(s));
    if let (Value::Object(map), false) = (&call.input, search) {
        for k in PATH_KEYS {
            if let Some(Value::String(p)) = map.get(k) {
                out.push((p.clone(), edit));
            }
        }
    }
    out.into_iter()
        .filter_map(|(p, e)| {
            let p = p.trim().trim_matches('"').trim_start_matches("file://");
            if p.is_empty() || p.len() > 400 || p.contains('\n') || p.contains('*') {
                return None;
            }
            let path = match cwd {
                Some(cwd) if !p.starts_with('/') && !p.starts_with('~') => cwd.join(p),
                _ => PathBuf::from(p),
            };
            Some((path.to_string_lossy().into_owned(), e))
        })
        .collect()
}

/// Files named in an apply_patch body (Codex and friends).
fn patch_files(input: &Value) -> Vec<String> {
    let body = match input {
        Value::String(s) => s.as_str(),
        Value::Object(m) => match m.get("input").or_else(|| m.get("patch")) {
            Some(Value::String(s)) => s.as_str(),
            _ => return vec![],
        },
        _ => return vec![],
    };
    body.lines()
        .filter_map(|l| {
            ["*** Update File: ", "*** Add File: ", "*** Delete File: "]
                .iter()
                .find_map(|tag| l.strip_prefix(tag))
                .map(|p| p.trim().to_string())
        })
        .collect()
}

/// The shell command a call ran, if it ran one.
pub fn command(input: &Value) -> Option<String> {
    let Value::Object(m) = input else { return None };
    let v = ["command", "cmd", "CommandLine"].iter().find_map(|k| m.get(*k))?;
    let s = match v {
        Value::String(s) => s.clone(),
        // ["bash", "-lc", "the command"] — the script is what was meant.
        Value::Array(parts) => {
            let parts: Vec<&str> = parts.iter().filter_map(Value::as_str).collect();
            match parts.as_slice() {
                [sh, flag, script] if sh.ends_with("sh") && flag.starts_with('-') => script.to_string(),
                _ => parts.join(" "),
            }
        }
        _ => return None,
    };
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn collect_links(text: &str, out: &mut Vec<String>) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"https://github\.com/[\w.-]+/[\w.-]+/(?:pull|issues)/\d+").unwrap());
    if !text.contains("github.com") {
        return;
    }
    for m in re.find_iter(text) {
        if !out.iter().any(|l| l == m.as_str()) {
            out.push(m.as_str().to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::agent::Agent;
    use crate::domain::transcript::{Message, Meta};
    use serde_json::json;

    fn call(name: &str, input: Value) -> ToolCall {
        ToolCall { name: name.into(), input }
    }

    #[test]
    fn beats_classify_across_hosts() {
        assert_eq!(Beat::of(&call("Read", Value::Null)), Beat::Read);
        assert_eq!(Beat::of(&call("Edit", Value::Null)), Beat::Edit);
        assert_eq!(Beat::of(&call("apply_patch", Value::Null)), Beat::Edit);
        assert_eq!(Beat::of(&call("Bash", Value::Null)), Beat::Run);
        assert_eq!(Beat::of(&call("run_command", Value::Null)), Beat::Run);
        assert_eq!(Beat::of(&call("WebFetch", Value::Null)), Beat::Web);
        assert_eq!(Beat::of(&call("Agent", Value::Null)), Beat::Delegate);
        assert_eq!(Beat::of(&call("view_file", Value::Null)), Beat::Read);
        assert_eq!(Beat::of(&call("TaskCreate", Value::Null)), Beat::Other);
        assert_eq!(Beat::of(&call("todo_write", Value::Null)), Beat::Other);
        assert_eq!(Beat::of(&call("write_stdin", Value::Null)), Beat::Run);
        assert_eq!(Beat::of(&call("AwaitShell", Value::Null)), Beat::Run);
        assert_eq!(Beat::of(&call("StrReplace", Value::Null)), Beat::Edit);
        assert_eq!(Beat::of(&call("search_replace", Value::Null)), Beat::Edit);
        assert_eq!(Beat::of(&call("mcp__plugin_parley_parley__post_message", Value::Null)), Beat::Delegate);
        assert_eq!(Beat::of(&call("mcp__claude-in-chrome__find", Value::Null)), Beat::Web);
        assert_eq!(Beat::of(&call("list_dir", Value::Null)), Beat::Read);
    }

    #[test]
    fn digest_collects_goal_assets_and_rhythm() {
        let t = Transcript {
            meta: Meta { cwd: Some("/repo".into()), ..Meta::default() },
            messages: vec![
                Message::user("/arm", None),
                Message::user("fix the login bug in auth.rs", None),
                Message::tool(call("Read", json!({"file_path": "src/auth.rs"})), None),
                Message::tool(call("Grep", json!({"pattern": "login", "path": "/repo"})), None),
                Message::tool(call("apply_patch", json!({"input": "*** Update File: src/auth.rs\n+x"})), None),
                Message::tool(call("shell", json!({"command": ["bash", "-lc", "cargo test"]})), None),
                Message::assistant("Fixed, see https://github.com/acme/app/pull/12", None),
            ],
        }
        .compact();
        let s = digest(SessionKey::new(Agent::Codex, "x"), &t, "/f".into(), 1, Utc::now());
        assert_eq!(s.goal.as_deref(), Some("fix the login bug in auth.rs"));
        assert_eq!(s.title, "fix the login bug in auth.rs");
        assert_eq!(s.assets.files.len(), 1, "a search's path is not a file");
        assert_eq!(s.assets.files[0].path, "/repo/src/auth.rs");
        assert_eq!((s.assets.files[0].reads, s.assets.files[0].edits), (1, 1));
        assert_eq!(s.assets.commands, vec!["cargo test"]);
        assert_eq!(s.assets.links, vec!["https://github.com/acme/app/pull/12"]);
        assert_eq!(s.stats.prompts, 2);
        assert_eq!(tail(&format!("{}\n\nthe end", "x".repeat(2000)), 16), "…\n\nthe end");
        assert_eq!(s.stats.tool_calls, 4);
        let total: u16 = s.rhythm.iter().flat_map(|c| c.iter()).sum();
        assert_eq!(total, 7);
    }
}
