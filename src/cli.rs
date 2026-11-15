//! The command line: the terminal face of the catalog.

use std::collections::HashMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use chrono::{DateTime, Local, Utc};
use clap::{Parser, Subcommand};

use crate::app::{Catalog, Entry, Snapshot};
use crate::domain::session::{Beat, CHANNELS};
use crate::domain::text::{clip, headline};
use crate::domain::{Agent, Query, Role, Session, SessionKey};
use crate::ports::Launcher;

#[derive(Parser)]
#[command(name = "sessions", version, about = "See, search, summarize and resume the agent sessions on this machine")]
pub struct Cli {
    /// Only these agents (comma-separated): claude, codex, grok, agy, cursor
    #[arg(long, global = true, value_delimiter = ',')]
    pub agents: Vec<Agent>,
    #[command(subcommand)]
    pub command: Option<Cmd>,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// List sessions, newest first
    #[command(alias = "ls")]
    List {
        /// Only sessions run in the current directory (or below it)
        #[arg(long)]
        here: bool,
        /// Only sessions run in this directory (or below it)
        #[arg(long, conflicts_with = "here")]
        cwd: Option<PathBuf>,
        #[arg(short = 'n', long, default_value_t = 25)]
        limit: usize,
        #[arg(long)]
        json: bool,
    },
    /// What a session was for, what it touched, how it went
    Show {
        /// agent:id, an id, or a unique id prefix
        session: String,
        #[arg(long)]
        json: bool,
    },
    /// Print a session's conversation
    Read {
        session: String,
        /// Include tool calls
        #[arg(short, long)]
        tools: bool,
    },
    /// Search every session's prompts, replies and commands
    #[command(alias = "s")]
    Search {
        #[arg(required = true)]
        terms: Vec<String>,
        #[arg(short = 'n', long, default_value_t = 15)]
        limit: usize,
    },
    /// Resume a session with its own agent, in its own directory
    #[command(alias = "r")]
    Resume {
        session: String,
        /// Print the command instead of running it
        #[arg(long)]
        print: bool,
    },
    /// Write a prose summary of a session with claude -p (stored)
    Summarize { session: String },
    /// Serve the web UI on localhost
    Serve {
        #[arg(short, long, default_value_t = 7744)]
        port: u16,
        /// Do not open a browser
        #[arg(long)]
        no_open: bool,
    },
}

pub struct Out {
    color: bool,
}

impl Out {
    pub fn new() -> Self {
        Self { color: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() }
    }

    fn paint(&self, code: &str, s: &str) -> String {
        if self.color { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
    }

    fn dim(&self, s: &str) -> String {
        self.paint("2", s)
    }

    fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }

    fn agent(&self, a: Agent) -> String {
        self.paint(agent_color(a), &format!("{:<6}", a.name()))
    }
}

fn agent_color(a: Agent) -> &'static str {
    match a {
        Agent::Claude => "38;5;209",
        Agent::Codex => "38;5;114",
        Agent::Grok => "38;5;189",
        Agent::Agy => "38;5;75",
        Agent::Cursor => "38;5;183",
    }
}

fn beat_color(b: usize) -> &'static str {
    ["38;5;223", "38;5;250", "38;5;110", "38;5;215", "38;5;150", "38;5;176", "38;5;81", "38;5;244"][b]
}

pub fn tilde(p: &Path) -> String {
    let s = p.to_string_lossy();
    match std::env::var("HOME") {
        Ok(h) if s.starts_with(&h) => format!("~{}", &s[h.len()..]),
        _ => s.into_owned(),
    }
}

fn ago(t: DateTime<Utc>) -> String {
    let secs = (Utc::now() - t).num_seconds().max(0);
    match secs {
        0..=59 => "now".into(),
        60..=3599 => format!("{}m ago", secs / 60),
        3600..=86_399 => format!("{}h ago", secs / 3600),
        86_400..=604_799 => format!("{}d ago", secs / 86_400),
        _ => t.with_timezone(&Local).format("%b %d").to_string(),
    }
}

/// The session's rhythm as one line, in order: each column is coloured by
/// what dominated that stretch of the work.
fn strip(out: &Out, rhythm: &[[u16; CHANNELS]]) -> String {
    rhythm
        .iter()
        .map(|col| {
            let lead = (0..CHANNELS).max_by_key(|&i| col[i]).unwrap_or(0);
            out.paint(beat_color(lead), "█")
        })
        .collect()
}

fn row(out: &Out, s: &Session, short: &HashMap<SessionKey, String>) {
    let cwd = s.cwd.as_deref().map(tilde).unwrap_or_default();
    let id = short.get(&s.key).map_or(s.key.id.as_str(), String::as_str);
    println!(
        "{:>8}  {}  {:<58}  {}  {}",
        out.dim(&ago(s.updated)),
        out.agent(s.key.agent),
        clip(&s.title, 56),
        out.dim(&clip(&cwd, 44)),
        out.dim(&id),
    );
}

fn under(s: &Session, root: &Path) -> bool {
    s.cwd.as_deref().is_some_and(|c| c.starts_with(root))
}

pub fn run(cli: Cli, catalog: Catalog, exec: &dyn Launcher, window: Box<dyn Launcher>) -> Result<()> {
    let out = Out::new();
    let cmd = cli.command.unwrap_or(Cmd::List { here: false, cwd: None, limit: 25, json: false });
    if let Cmd::Serve { port, no_open } = cmd {
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
        return rt.block_on(crate::adapters::http::serve(catalog, window, port, !no_open));
    }

    let snap = catalog.scan(None);
    match cmd {
        Cmd::List { here, cwd, limit, json } => {
            let root = if here { Some(std::env::current_dir()?) } else { cwd.map(|c| c.canonicalize().unwrap_or(c)) };
            let shown: Vec<&Session> =
                snap.entries.iter().map(|e| &e.session).filter(|s| root.as_deref().is_none_or(|r| under(s, r))).take(limit).collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&shown)?);
                return Ok(());
            }
            if shown.is_empty() {
                let names: Vec<&str> = catalog.agents().iter().map(|a| a.name()).collect();
                let place = if root.is_some() { " under this directory" } else { "" };
                eprintln!("No sessions found{place}. Looked for: {}.", names.join(", "));
            }
            let short = snap.short_ids();
            shown.iter().for_each(|s| row(&out, s, &short));
            let hidden = snap.entries.len().saturating_sub(shown.len());
            if hidden > 0 && root.is_none() {
                eprintln!("{}", out.dim(&format!("… {hidden} more (-n to show more, --here for this directory)")));
            }
            report_unreadable(&out, &snap);
        }
        Cmd::Show { session, json } => {
            let e = snap.resolve(&session)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&e.session)?);
            } else {
                show(&out, &catalog, e);
            }
        }
        Cmd::Read { session, tools } => {
            let e = snap.resolve(&session)?;
            for m in catalog.transcript(e)?.messages {
                let text = m.text.trim();
                match m.role {
                    Role::User => println!("\n{} {}", out.paint("38;5;223;1", "›"), out.bold(text)),
                    Role::Assistant if !text.is_empty() => println!("\n{} {text}", out.dim("‹")),
                    Role::Assistant => {}
                }
                if tools {
                    for c in &m.tools {
                        let detail = crate::domain::session::command(&c.input).unwrap_or_default();
                        println!("  {} {} {}", out.paint(beat_color(Beat::of(c) as usize), "·"), out.dim(&c.name), out.dim(&headline(&detail, 100)));
                    }
                }
            }
        }
        Cmd::Search { terms, limit } => {
            let Some(q) = Query::parse(&terms.join(" ")) else { bail!("nothing to search for") };
            let hits = catalog.search(&snap, &q, limit);
            let short = snap.short_ids();
            if hits.is_empty() {
                eprintln!("no session matches");
            }
            for h in hits {
                let Ok(e) = snap.resolve(&h.key.to_string()) else { continue };
                row(&out, &e.session, &short);
                for s in h.snippets.iter().take(2) {
                    println!("          {}", out.dim(&clip(s, 150)));
                }
            }
        }
        Cmd::Resume { session, print } => {
            let e = snap.resolve(&session)?;
            let plan = catalog.resume_plan(&e.session)?;
            if print {
                println!("{}", plan.shell_line());
                return Ok(());
            }
            eprintln!("{}", out.dim(&plan.shell_line()));
            exec.launch(&plan)?;
        }
        Cmd::Summarize { session } => {
            let e = snap.resolve(&session)?;
            eprintln!("{}", out.dim(&format!("summarizing {} …", e.session.key)));
            println!("{}", catalog.summarize(e)?);
        }
        Cmd::Serve { .. } => unreachable!(),
    }
    Ok(())
}

fn report_unreadable(out: &Out, snap: &Snapshot) {
    if !snap.unreadable.is_empty() {
        eprintln!("{}", out.dim(&format!("{} session(s) could not be read", snap.unreadable.len())));
    }
}

fn show(out: &Out, catalog: &Catalog, e: &Entry) {
    let s = &e.session;
    println!("{}  {}", out.agent(s.key.agent), out.bold(&s.title));
    println!("{}", out.dim(&s.key.to_string()));
    println!();
    let field = |k: &str, v: String| println!("  {:<9}{v}", out.dim(k));
    if let Some(c) = &s.cwd {
        field("dir", tilde(c));
    }
    if let Some(b) = &s.branch {
        field("branch", b.clone());
    }
    if let Some(m) = &s.model {
        field("model", m.clone());
    }
    let local = |t: DateTime<Utc>| t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string();
    field("when", format!("{} → {}  ({})", s.started.map(local).unwrap_or_else(|| "?".into()), local(s.updated), ago(s.updated)));
    let st = &s.stats;
    let mut work = format!("{} prompts · {} replies · {} tool calls", st.prompts, st.replies, st.tool_calls);
    if st.subagents > 0 {
        work += &format!(" · {} subagents", st.subagents);
    }
    if let Some(c) = st.cost_usd {
        work += &format!(" · ${c:.2}");
    }
    field("work", work);
    if !s.rhythm.is_empty() {
        field("rhythm", strip(out, &s.rhythm));
    }

    let block = |label: &str, text: &str| {
        println!("\n{}", out.dim(label));
        for line in text.lines() {
            println!("  {line}");
        }
    };
    if let Some(g) = &s.goal {
        block("goal", g);
    }
    if let Some((text, stale)) = catalog.summary(e) {
        block(if stale { "summary (the session has moved on since)" } else { "summary" }, &text);
    } else if let Some(r) = &s.recap {
        block("recap", r);
    }
    if let Some(o) = &s.outcome {
        block("last word", o);
    }

    let edited: Vec<_> = s.assets.files.iter().filter(|f| f.edits > 0).take(12).collect();
    if !edited.is_empty() {
        println!("\n{}", out.dim(&format!("edited ({})", s.assets.files.iter().filter(|f| f.edits > 0).count())));
        for f in edited {
            println!("  {} {}", out.paint(beat_color(Beat::Edit as usize), &format!("{:>3}", f.edits)), tilde(Path::new(&f.path)));
        }
    }
    if !s.assets.links.is_empty() {
        println!("\n{}", out.dim("links"));
        s.assets.links.iter().for_each(|l| println!("  {l}"));
    }
    if !s.assets.commands.is_empty() {
        println!("\n{}", out.dim(&format!("last commands (of {})", s.assets.commands.len())));
        for c in s.assets.commands.iter().rev().take(6).rev() {
            println!("  {} {}", out.dim("$"), headline(c, 110));
        }
    }
    println!();
    match catalog.resume_plan(s) {
        Ok(plan) => println!("{} {}", out.dim("resume"), plan.shell_line()),
        Err(err) => println!("{} {}", out.dim("resume"), out.paint("38;5;203", &err.to_string())),
    }
}
