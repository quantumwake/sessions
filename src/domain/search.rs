//! Full-text search over sessions: every term must appear somewhere in a
//! session (title, directory, files, or its corpus).

use regex::{Regex, RegexBuilder};
use serde::Serialize;

use super::agent::SessionKey;
use super::session::Session;

#[derive(Clone, Debug)]
pub struct Query {
    terms: Vec<Regex>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub key: SessionKey,
    pub score: u32,
    pub snippets: Vec<String>,
}

const SNIPPETS: usize = 3;
const CONTEXT: usize = 70;
const COUNT_CAP: usize = 50;

impl Query {
    /// Splits `q` into terms; `"quoted phrases"` stay one term. None when
    /// there is nothing to search for.
    pub fn parse(q: &str) -> Option<Query> {
        let mut terms = Vec::new();
        for (i, part) in q.split('"').enumerate() {
            if i % 2 == 1 {
                terms.push(part.trim().to_string());
            } else {
                terms.extend(part.split_whitespace().map(str::to_string));
            }
        }
        let terms: Vec<Regex> = terms
            .into_iter()
            .filter(|t| !t.is_empty())
            .map(|t| RegexBuilder::new(&regex::escape(&t)).case_insensitive(true).build().expect("escaped literal"))
            .collect();
        (!terms.is_empty()).then_some(Query { terms })
    }

    /// Scores `s` with its `corpus`; None unless every term matches.
    pub fn score(&self, s: &Session, corpus: &str) -> Option<Hit> {
        let head = head_text(s);
        let mut score = 0u32;
        let mut snippets = Vec::new();
        for re in &self.terms {
            let in_head = re.find_iter(&head).take(COUNT_CAP).count();
            let mut in_body = 0;
            for m in re.find_iter(corpus).take(COUNT_CAP) {
                in_body += 1;
                if snippets.len() < SNIPPETS && !snippets.iter().any(|x: &String| x.contains(m.as_str())) {
                    snippets.push(snippet(corpus, m.start(), m.end()));
                }
            }
            if in_head + in_body == 0 {
                return None;
            }
            score += 10 * in_head as u32 + in_body as u32;
        }
        Some(Hit { key: s.key.clone(), score, snippets })
    }
}

fn head_text(s: &Session) -> String {
    let mut h = format!("{}\n{}\n", s.title, s.key.id);
    if let Some(cwd) = &s.cwd {
        h.push_str(&cwd.to_string_lossy());
        h.push('\n');
    }
    for f in s.assets.files.iter().take(60) {
        h.push_str(&f.path);
        h.push('\n');
    }
    h
}

fn snippet(text: &str, start: usize, end: usize) -> String {
    let from = floor_char(text, start.saturating_sub(CONTEXT));
    let to = ceil_char(text, (end + CONTEXT).min(text.len()));
    let body: String = text[from..to].split_whitespace().collect::<Vec<_>>().join(" ");
    let lead = if from > 0 { "…" } else { "" };
    let tail = if to < text.len() { "…" } else { "" };
    format!("{lead}{body}{tail}")
}

fn floor_char(s: &str, mut i: usize) -> usize {
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn ceil_char(s: &str, mut i: usize) -> usize {
    while !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::agent::Agent;
    use crate::domain::session::digest;
    use crate::domain::transcript::{Message, Meta, Transcript};
    use chrono::Utc;

    fn session(title: &str) -> Session {
        let t = Transcript {
            meta: Meta { title: Some(title.into()), ..Meta::default() },
            messages: vec![Message::user("hello", None)],
        };
        digest(crate::domain::agent::SessionKey::new(Agent::Claude, "abc"), &t, "/f".into(), 0, Utc::now())
    }

    #[test]
    fn all_terms_must_match() {
        let s = session("Payment rate card");
        let q = Query::parse("rate \"credit card\"").unwrap();
        assert!(q.score(&s, "we need a credit card form").is_some());
        assert!(q.score(&s, "nothing here").is_none());
        assert!(Query::parse("   ").is_none());
    }

    #[test]
    fn snippets_are_char_safe() {
        let s = session("x");
        let body = format!("{}needle{}", "é".repeat(100), "ö".repeat(100));
        let hit = Query::parse("needle").unwrap().score(&s, &body).unwrap();
        assert!(hit.snippets[0].contains("needle"));
    }
}
