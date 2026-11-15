//! A summarizer that asks Claude Code in print mode. The run is not saved
//! as a session and fires no hooks, so summarizing never adds a session
//! of its own. `SESSIONS_SUMMARY_MODEL` picks the model (default haiku).

use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};

use crate::domain::text::clip;
use crate::domain::{Role, Session, Transcript};
use crate::ports::Summarizer;

pub struct ClaudeCli;

const BUDGET: usize = 60_000;

const INSTRUCTIONS: &str = "You summarize a coding-agent session for the person who ran it, \
so they can pick it back up. Write markdown, at most 180 words: one line on what the session \
was for; then 'Done:' bullets for what was actually accomplished (name files, PRs, decisions); \
then 'Open:' bullets for what was left unfinished or undecided. Only state what the record \
shows. No preamble.";

/// The session as plain text for the model: the digest, then the
/// conversation, its middle cut when it is long.
fn brief(s: &Session, t: &Transcript) -> String {
    let mut head = format!("Agent: {}\nTitle: {}\n", s.key.agent, s.title);
    if let Some(cwd) = &s.cwd {
        head += &format!("Directory: {}\n", cwd.display());
    }
    let edited: Vec<&str> = s.assets.files.iter().filter(|f| f.edits > 0).take(20).map(|f| f.path.as_str()).collect();
    if !edited.is_empty() {
        head += &format!("Files edited: {}\n", edited.join(", "));
    }
    if !s.assets.links.is_empty() {
        head += &format!("Links: {}\n", s.assets.links.join(", "));
    }
    if let Some(r) = &s.recap {
        head += &format!("Host recap: {r}\n");
    }

    let mut body = String::new();
    for m in &t.messages {
        let (who, max) = match m.role {
            Role::User => ("USER", 800),
            Role::Assistant => ("AGENT", 500),
        };
        if !m.text.trim().is_empty() {
            body += &format!("{who}: {}\n", clip(&m.text, max));
        }
        if !m.tools.is_empty() {
            let names: Vec<&str> = m.tools.iter().map(|c| c.name.as_str()).collect();
            body += &format!("  [tools: {}]\n", clip(&names.join(", "), 160));
        }
    }
    if body.len() > BUDGET {
        let cut = |i: usize| (i..body.len()).find(|&j| body.is_char_boundary(j)).unwrap_or(body.len());
        let (a, b) = (cut(BUDGET / 3), cut(body.len() - BUDGET * 2 / 3));
        body = format!("{}\n[… middle of the session omitted …]\n{}", &body[..a], &body[b..]);
    }
    format!("{INSTRUCTIONS}\n\n<session>\n{head}\n{body}</session>")
}

impl Summarizer for ClaudeCli {
    fn summarize(&self, s: &Session, t: &Transcript) -> Result<String> {
        let model = std::env::var("SESSIONS_SUMMARY_MODEL").unwrap_or_else(|_| "haiku".into());
        let mut child = Command::new("claude")
            .args(["-p", "--no-session-persistence", "--disable-slash-commands", "--model", &model])
            .args(["--settings", r#"{"disableAllHooks":true}"#])
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("could not run claude for the summary")?;
        child.stdin.take().context("no stdin")?.write_all(brief(s, t).as_bytes())?;
        let out = child.wait_with_output()?;
        if !out.status.success() {
            bail!("claude -p failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if text.is_empty() {
            bail!("claude -p returned nothing");
        }
        Ok(text)
    }
}
