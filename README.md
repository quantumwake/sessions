# sessions

See every agent session that ran on this machine: what it was for, what
it touched, and how it went. Search all of them, summarize any of them,
and resume one in its own directory with its own agent, from the terminal
or the browser.

Reads what the agent CLIs already leave on disk. Nothing is written outside
`~/.cache/sessions`, and nothing leaves the machine unless you ask for a
summary (see below).

| Agent | Reads | Resumes with |
|---|---|---|
| Claude Code | `~/.claude/projects/<slug>/<id>.jsonl` | `claude --resume <id>` |
| Codex | `~/.codex/sessions/**/rollout-*.jsonl`, `session_index.jsonl` | `codex resume <id>` |
| Grok | `~/.grok/sessions/<cwd>/<id>/` (`chat_history.jsonl`, `summary.json`, `usage.json`), `prompt_history.jsonl` | `grok --resume <id>` |
| Antigravity | `~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript.jsonl`, `history.jsonl` | `agy --conversation <id>` |
| Cursor | `~/.cursor/chats/*/<id>/meta.json`, `~/.cursor/projects/*/agent-transcripts/<id>/<id>.jsonl` | `cursor-agent --resume <id>` |

None of these formats is a public contract; each is read in exactly one
file under `src/adapters/sources/`.

## Install

Needs Rust 1.88 or later and Node 20 or later (Node is only used to build
the UI, which is then embedded in the binary).

```sh
git clone https://github.com/quantumwake/sessions && cd sessions
make install                 # builds the UI and the binary into ~/.local/bin
make install PREFIX=/usr/local
```

Make sure `~/.local/bin` (or `$PREFIX/bin`) is on your `PATH`. Only the
agents you actually have installed show up; the rest are skipped.

## Use

```sh
sessions                     # the 25 most recent sessions
sessions list --here         # sessions run in this directory or below
sessions show 7f3a9c21       # goal, recap, last word, files, commands, links, rhythm
sessions read 7f3a9c21 -t    # the conversation, with tool calls
sessions search auth "rate limit"
sessions resume 7f3a9c21     # cd to its directory and become the agent
sessions resume 7f3a9c21 --print
sessions summarize 7f3a9c21  # a prose summary via claude -p, stored
sessions serve               # http://127.0.0.1:7744
```

A session is named by `agent:id`, its id, or any unique id prefix (the
list shows the shortest unique one). `--agents grok,codex` limits any
command to those agents.

| Variable | Effect |
|---|---|
| `SESSIONS_SUMMARY_MODEL` | Model for `summarize` (default `haiku`) |
| `SESSIONS_TERMINAL=iterm` | Resume from the web UI in iTerm instead of Terminal |
| `XDG_CACHE_HOME` | Cache location (default `~/.cache/sessions`) |

`summarize` is the one command that sends anything off the machine: it
pipes the session's transcript to `claude -p`, so it goes to Anthropic
under your own Claude account, the same as any Claude Code prompt. It runs
with session saving and hooks off, so it never adds a session of its own.

## The web UI

- **The loom.** Time runs left to right, with one lane per project. Each
  session is a thread from its first to its last activity, in its agent's
  hue. Marks along a thread are prompts. Sessions that overlapped in one
  project sit on separate rows, so parallel agents read as parallel. Click
  a lane name to filter to that project.
- **The strata band.** A session's work in order: each column is one
  stretch, stacked by what filled it. Edits are in the agent's hue at the
  base, then commands, reading, web and agent calls, and replies in ink.
  A notch above a column is a prompt. It appears small in every row and
  large, with hover detail, in the inspector.
- **The inspector.** Brief (goal, summary or the host's recap, where it
  ended, numbers), Assets (files with edit and read counts, PRs, commands,
  tools), and Conversation. *Resume in terminal* opens a new Terminal
  window (`SESSIONS_TERMINAL=iterm` for iTerm).
- **Themes.** Tidewater, Lichen, Adobe and Dusk are mid-tone grounds, neither
  night nor paper. Agent hues were validated per theme against the plate
  they're drawn on (normal-vision ΔE ≥ 15, CVD ΔE ≥ 8.6 on the light themes
  and 6.7 on Dusk, contrast ≥ 3:1). Every agent also has a sigil, so
  identity never depends on color alone.
- Keys: `/` search, `j`/`k` move, `Esc` clear.

Built with `@quantumwake/terminal-ux-components`. The themes drive both of
its token layers (the midnight Tailwind contract and the `--studio-*`
palette) from one set of variables in `web/src/index.css`.

## Architecture

Hexagonal. The core does no I/O. Adapters implement its ports, and `main.rs`
wires them together.

```
src/
  domain/      pure: Agent, SessionKey, Transcript, digest() → Session, Query
  ports.rs     SessionSource, Index, Launcher, Summarizer, ResumePlan
  app.rs       Catalog: scan, resolve, search, transcript, resume_plan, summarize
  adapters/
    sources/   one reader per agent CLI
    index.rs   ~/.cache/sessions/vN: digest + corpus per session, keyed by size+mtime
    launch.rs  Exec (the CLI becomes the agent) and TerminalWindow (the web UI)
    summarize.rs  claude -p --no-session-persistence, hooks off: never adds a session
    http.rs    JSON API + embedded UI; loopback only, actions need x-sessions: 1
  cli.rs       the terminal face
web/           React + Vite UI, embedded into the binary at build time
```

A cold scan of about 2 GB of transcripts takes about 1.2 s; a warm one takes
about 10 ms. A file is reread only when its size or mtime changes.

## Develop

```sh
make test                      # builds the UI, then cargo test and the web tests
make serve                     # build and run the server
cd web && npm run dev          # UI on :5173 with hot reload, proxying /api to a running `sessions serve`
```

The binary embeds `web/dist`, so `cargo build` on its own needs `make web`
to have run once.

Resume from the terminal works anywhere Unix does. Resume from the web UI
opens a terminal window: Terminal or iTerm on macOS, `x-terminal-emulator`
elsewhere.

## License

MIT
