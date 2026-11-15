//! sessions — see what agents ran on this machine, what each session was
//! for and touched, search them, and resume them where they ran.
//!
//! Hexagonal: `domain` is pure; `ports` are the traits at its edge; `app`
//! holds the use cases; `adapters` implement the ports (agent stores,
//! index cache, launchers, summarizer, HTTP). This file wires them.

mod adapters;
mod app;
mod cli;
mod domain;
mod ports;

use std::path::PathBuf;

use clap::Parser;

use adapters::{index::DiskIndex, launch, sources, summarize::ClaudeCli};
use domain::Agent;

fn main() {
    let cli = cli::Cli::parse();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()));
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".cache")).join("sessions");

    let agents = if cli.agents.is_empty() { Agent::ALL.to_vec() } else { cli.agents.clone() };
    let catalog = app::Catalog::new(sources::sources(&home, &agents), Box::new(DiskIndex::new(&cache)), Some(Box::new(ClaudeCli)));

    if let Err(e) = cli::run(cli, catalog, &launch::Exec, Box::new(launch::TerminalWindow)) {
        eprintln!("sessions: {e:#}");
        std::process::exit(1);
    }
}
