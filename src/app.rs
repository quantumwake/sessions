//! The use cases: list, find, read, search, summarize and resume sessions.
//! Talks to the world only through [`crate::ports`].

use std::collections::HashMap;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{TimeZone, Utc};
use rayon::prelude::*;

use crate::domain::{corpus, digest, Agent, Hit, Query, Session, SessionKey, Transcript};
use crate::ports::{Index, Located, ResumePlan, SessionSource, StoredSummary, Summarizer};

pub struct Catalog {
    sources: Vec<Box<dyn SessionSource>>,
    index: Box<dyn Index>,
    summarizer: Option<Box<dyn Summarizer>>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub at: Located,
    pub session: Session,
}

/// Every session found, newest first, and what could not be read.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub entries: Vec<Entry>,
    pub unreadable: Vec<String>,
}

impl Snapshot {
    /// The shortest prefix of each id that names one session, at least 8
    /// characters. Time-ordered ids (Codex, Grok) share long prefixes.
    pub fn short_ids(&self) -> HashMap<SessionKey, String> {
        let mut ids: Vec<&SessionKey> = self.entries.iter().map(|e| &e.at.key).collect();
        ids.sort_by(|a, b| a.id.cmp(&b.id));
        let common = |a: &str, b: &str| a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
        (0..ids.len())
            .map(|i| {
                let id = &ids[i].id;
                let prev = i.checked_sub(1).map_or(0, |j| common(id, &ids[j].id));
                let next = ids.get(i + 1).map_or(0, |n| common(id, &n.id));
                let len = (prev.max(next) + 1).max(8).min(id.len());
                (ids[i].clone(), id.get(..len).unwrap_or(id).to_string())
            })
            .collect()
    }

    /// The session `needle` names: `agent:id`, an id, or a unique id prefix.
    pub fn resolve(&self, needle: &str) -> Result<&Entry> {
        if let Ok(key) = needle.parse::<SessionKey>() {
            return self.entries.iter().find(|e| e.at.key == key).ok_or_else(|| anyhow!("no session {key}"));
        }
        if let Some(e) = self.entries.iter().find(|e| e.at.key.id == needle) {
            return Ok(e);
        }
        let found: Vec<&Entry> = self.entries.iter().filter(|e| e.at.key.id.starts_with(needle)).collect();
        match found.as_slice() {
            [one] => Ok(one),
            [] => bail!("no session matches {needle:?}"),
            many => bail!(
                "{needle:?} matches {} sessions: {}",
                many.len(),
                many.iter().take(5).map(|e| e.at.key.to_string()).collect::<Vec<_>>().join(", ")
            ),
        }
    }
}

impl Catalog {
    pub fn new(sources: Vec<Box<dyn SessionSource>>, index: Box<dyn Index>, summarizer: Option<Box<dyn Summarizer>>) -> Self {
        Self { sources, index, summarizer }
    }

    /// The agents this catalog reads.
    pub fn agents(&self) -> Vec<Agent> {
        self.sources.iter().map(|s| s.agent()).collect()
    }

    /// Finds every session. Digests in `prev` and in the index are reused
    /// while their files are unchanged; the rest are read and indexed.
    pub fn scan(&self, prev: Option<&Snapshot>) -> Snapshot {
        let known: HashMap<&SessionKey, &Entry> =
            prev.map(|p| p.entries.iter().map(|e| (&e.at.key, e)).collect()).unwrap_or_default();
        let found: Vec<(&dyn SessionSource, Located)> = self
            .sources
            .par_iter()
            .flat_map_iter(|s| s.discover().into_iter().map(move |at| (s.as_ref(), at)))
            .collect();
        let results: Vec<Result<Entry, String>> = found
            .into_par_iter()
            .map(|(source, at)| {
                if let Some(e) = known.get(&at.key).filter(|e| e.at.stamp == at.stamp) {
                    return Ok((*e).clone());
                }
                if let Some(session) = self.index.session(&at) {
                    return Ok(Entry { at, session });
                }
                match self.build(source, &at) {
                    Ok((session, _)) => Ok(Entry { at, session }),
                    Err(e) => Err(format!("{}: {e:#}", at.key)),
                }
            })
            .collect();

        let mut snap = Snapshot::default();
        for r in results {
            match r {
                Ok(e) => snap.entries.push(e),
                Err(msg) => snap.unreadable.push(msg),
            }
        }
        snap.entries.sort_by(|a, b| b.session.updated.cmp(&a.session.updated));
        snap
    }

    /// Reads, digests and indexes one session.
    fn build(&self, source: &dyn SessionSource, at: &Located) -> Result<(Session, String)> {
        let t = source.load(at)?.compact();
        let modified = Utc.timestamp_millis_opt(at.stamp.modified_ms).single().unwrap_or_else(Utc::now);
        let session = digest(at.key.clone(), &t, at.path.clone(), at.stamp.bytes, modified);
        let text = corpus(&t);
        self.index.put(at, &session, &text);
        Ok((session, text))
    }

    fn source(&self, key: &SessionKey) -> Result<&dyn SessionSource> {
        self.sources.iter().find(|s| s.agent() == key.agent).map(|s| s.as_ref()).ok_or_else(|| anyhow!("{} is not enabled", key.agent))
    }

    /// The full conversation of `e`.
    pub fn transcript(&self, e: &Entry) -> Result<Transcript> {
        Ok(self.source(&e.at.key)?.load(&e.at)?.compact())
    }

    /// Sessions matching `q`, best first.
    pub fn search(&self, snap: &Snapshot, q: &Query, limit: usize) -> Vec<Hit> {
        let mut hits: Vec<(Hit, &Entry)> = snap
            .entries
            .par_iter()
            .filter_map(|e| {
                let text = self.index.corpus(&e.at).or_else(|| {
                    let source = self.source(&e.at.key).ok()?;
                    self.build(source, &e.at).ok().map(|(_, t)| t)
                })?;
                q.score(&e.session, &text).map(|h| (h, e))
            })
            .collect();
        hits.sort_by(|(a, ea), (b, eb)| b.score.cmp(&a.score).then(eb.session.updated.cmp(&ea.session.updated)));
        hits.into_iter().take(limit).map(|(h, _)| h).collect()
    }

    /// How to resume `s`: its own agent, from its own directory.
    pub fn resume_plan(&self, s: &Session) -> Result<ResumePlan> {
        let cwd = s.cwd.clone().ok_or_else(|| anyhow!("{} recorded no working directory", s.key))?;
        if !cwd.is_dir() {
            bail!("{}'s directory {} no longer exists", s.key, cwd.display());
        }
        Ok(ResumePlan { cwd, argv: s.key.agent.resume_argv(&s.key.id) })
    }

    /// The stored prose summary of `e`, and whether the session changed since.
    pub fn summary(&self, e: &Entry) -> Option<(String, bool)> {
        self.index.summary(&e.at.key).map(|s| (s.text, s.stamp != e.at.stamp))
    }

    /// Writes (and stores) a prose summary of `e`.
    pub fn summarize(&self, e: &Entry) -> Result<String> {
        let summarizer = self.summarizer.as_ref().context("no summarizer configured")?;
        let t = self.transcript(e)?;
        let text = summarizer.summarize(&e.session, &t)?;
        self.index.put_summary(&e.at.key, &StoredSummary { stamp: e.at.stamp, text: text.clone() });
        Ok(text)
    }
}
