use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// An agent CLI that leaves sessions on this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    Claude,
    Codex,
    Grok,
    Agy,
    Cursor,
}

impl Agent {
    pub const ALL: [Agent; 5] = [Agent::Claude, Agent::Codex, Agent::Grok, Agent::Agy, Agent::Cursor];

    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Grok => "grok",
            Agent::Agy => "agy",
            Agent::Cursor => "cursor",
        }
    }

    /// The argv that resumes session `id`, run from the session's directory.
    pub fn resume_argv(self, id: &str) -> Vec<String> {
        let argv: [&str; 3] = match self {
            Agent::Claude => ["claude", "--resume", id],
            Agent::Codex => ["codex", "resume", id],
            Agent::Grok => ["grok", "--resume", id],
            Agent::Agy => ["agy", "--conversation", id],
            Agent::Cursor => ["cursor-agent", "--resume", id],
        };
        argv.iter().map(|s| s.to_string()).collect()
    }
}

impl fmt::Display for Agent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Agent {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "claude" | "claude-code" => Ok(Agent::Claude),
            "codex" => Ok(Agent::Codex),
            "grok" => Ok(Agent::Grok),
            "agy" | "antigravity" => Ok(Agent::Agy),
            "cursor" | "cursor-agent" | "oc" => Ok(Agent::Cursor),
            other => Err(format!("unknown agent {other:?} (claude, codex, grok, agy, cursor)")),
        }
    }
}

/// A session's identity across agents: `claude:3f2a…`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionKey {
    pub agent: Agent,
    pub id: String,
}

impl SessionKey {
    pub fn new(agent: Agent, id: impl Into<String>) -> Self {
        Self { agent, id: id.into() }
    }
}

impl fmt::Display for SessionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.agent, self.id)
    }
}

impl FromStr for SessionKey {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (agent, id) = s.split_once(':').ok_or_else(|| format!("{s:?} is not agent:id"))?;
        if id.is_empty() {
            return Err(format!("{s:?} has no id"));
        }
        Ok(Self::new(agent.parse()?, id))
    }
}

impl Serialize for SessionKey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for SessionKey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_round_trips() {
        let k: SessionKey = "grok:01a0-bf".parse().unwrap();
        assert_eq!(k, SessionKey::new(Agent::Grok, "01a0-bf"));
        assert_eq!(k.to_string(), "grok:01a0-bf");
        assert!("nope:1".parse::<SessionKey>().is_err());
        assert!("claude:".parse::<SessionKey>().is_err());
    }
}
