//! The edges of the core. Adapters implement these; the app depends only
//! on them.

use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::domain::{Agent, Session, SessionKey, Transcript};

/// When a session's files last changed. A digest built at one stamp is
/// good until the stamp moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub bytes: u64,
    pub modified_ms: i64,
}

/// A session found on disk, not yet read.
#[derive(Clone, Debug)]
pub struct Located {
    pub key: SessionKey,
    /// The file a reader would open to see the conversation.
    pub path: PathBuf,
    pub stamp: Stamp,
}

/// One agent's sessions on this machine.
pub trait SessionSource: Send + Sync {
    fn agent(&self) -> Agent;
    /// Every session this agent left, cheaply (directory walks and stats).
    fn discover(&self) -> Vec<Located>;
    /// The whole session.
    fn load(&self, at: &Located) -> Result<Transcript>;
}

/// Digests and corpora kept between runs, keyed by stamp.
pub trait Index: Send + Sync {
    fn session(&self, at: &Located) -> Option<Session>;
    fn corpus(&self, at: &Located) -> Option<String>;
    fn put(&self, at: &Located, session: &Session, corpus: &str);
    fn summary(&self, key: &SessionKey) -> Option<StoredSummary>;
    fn put_summary(&self, key: &SessionKey, summary: &StoredSummary);
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoredSummary {
    pub stamp: Stamp,
    pub text: String,
}

/// What resuming a session runs, and where.
#[derive(Clone, Debug, Serialize)]
pub struct ResumePlan {
    pub cwd: PathBuf,
    pub argv: Vec<String>,
}

impl ResumePlan {
    /// The plan as one line a person can paste into a shell.
    pub fn shell_line(&self) -> String {
        let argv: Vec<String> = self.argv.iter().map(|a| shell_quote(a)).collect();
        format!("cd {} && {}", shell_quote(&self.cwd.to_string_lossy()), argv.join(" "))
    }
}

pub fn shell_quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:@%+=".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

/// Starts a resume somewhere a person can drive it.
pub trait Launcher: Send + Sync {
    fn launch(&self, plan: &ResumePlan) -> Result<()>;
}

/// Writes a prose summary of a session.
pub trait Summarizer: Send + Sync {
    fn summarize(&self, session: &Session, transcript: &Transcript) -> Result<String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_line_quotes_only_when_needed() {
        let p = ResumePlan { cwd: "/a b/it's".into(), argv: vec!["claude".into(), "--resume".into(), "x-1".into()] };
        assert_eq!(p.shell_line(), r"cd '/a b/it'\''s' && claude --resume x-1");
    }
}
