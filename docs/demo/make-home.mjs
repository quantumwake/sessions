// Writes a made-up home directory of agent sessions, in each agent's own
// on-disk format, for screenshots and demos. Nothing in it is real.
//
//   node docs/demo/make-home.mjs <home> <projects>
//   HOME=<home> XDG_CACHE_HOME=<home>/.cache sessions serve
//
// <projects> gets one empty directory per fictional project, so the
// sessions' working directories exist and can be resumed.

import { mkdirSync, writeFileSync, utimesSync, statSync, readFileSync, rmSync } from 'node:fs'
import { join, dirname } from 'node:path'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'

const [home, root] = process.argv.slice(2)
if (!home || !root) {
  console.error('usage: node make-home.mjs <home> <projects>')
  process.exit(2)
}

const NOW = Date.now()
const HOUR = 3600e3
const iso = (ms) => new Date(ms).toISOString()

// Deterministic: the same demo every run, shifted to end now.
let seed = 7
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) / 2 ** 31)
const pick = (xs) => xs[Math.floor(rand() * xs.length)]
let said
const say = () => {
  let t
  do t = pick(SAYS)
  while (t === said)
  return (said = t)
}
const uuid = (s) => {
  const h = createHash('sha1').update(s).digest('hex')
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-4${h.slice(13, 16)}-a${h.slice(17, 20)}-${h.slice(20, 32)}`
}

const PROJECTS = {
  ledger: {
    files: ['src/main.rs', 'src/journal.rs', 'src/posting.rs', 'src/report/balance.rs', 'src/import/ofx.rs', 'tests/journal.rs', 'Cargo.toml'],
    cmds: ['cargo test', 'cargo clippy --all-targets', 'cargo run -- balance --period 2026-10', 'git diff --stat'],
    web: ['https://docs.rs/quick-xml/latest/quick_xml/', 'https://www.ofx.net/downloads.html'],
  },
  harbor: {
    files: ['src/routes/slips.tsx', 'src/components/BookingForm.tsx', 'src/lib/availability.ts', 'src/lib/availability.test.ts', 'prisma/schema.prisma', 'package.json'],
    cmds: ['pnpm test', 'pnpm lint', 'pnpm prisma migrate dev', 'pnpm build'],
    web: ['https://react.dev/reference/react/useOptimistic', 'https://www.prisma.io/docs/orm/prisma-client/queries/transactions'],
  },
  tidepool: {
    files: ['pipeline/ingest.py', 'pipeline/clean.py', 'pipeline/features.py', 'tests/test_clean.py', 'pyproject.toml'],
    cmds: ['uv run pytest', 'uv run ruff check .', 'uv run python -m pipeline.ingest --since 2026-11-01'],
    web: ['https://docs.pola.rs/api/python/stable/reference/', 'https://docs.astral.sh/uv/'],
  },
  'pocket-api': {
    files: ['cmd/server/main.go', 'internal/auth/token.go', 'internal/auth/token_test.go', 'internal/store/sqlite.go', 'internal/http/routes.go', 'go.mod'],
    cmds: ['go test ./...', 'go vet ./...', 'golangci-lint run'],
    web: ['https://go.dev/doc/effective_go', 'https://www.rfc-editor.org/rfc/rfc7517'],
  },
  atlas: {
    files: ['src/content/docs/getting-started.md', 'src/content/docs/guides/webhooks.md', 'src/content/docs/api/auth.md', 'astro.config.mjs'],
    cmds: ['npm run build', 'npx linkinator dist'],
    web: ['https://starlight.astro.build/reference/configuration/'],
  },
  dotfiles: {
    files: ['install.sh', 'zsh/.zshrc', 'git/.gitconfig', 'nvim/init.lua'],
    cmds: ['./install.sh --dry-run', 'shellcheck install.sh'],
    web: ['https://www.shellcheck.net/wiki/SC2086'],
  },
}

// What each kind of session spends its calls on.
const KINDS = {
  build: { read: 5, edit: 5, run: 3, web: 0.4, task: 0.3 },
  debug: { read: 6, edit: 2, run: 5, web: 0.3, task: 0.2 },
  research: { read: 7, edit: 0.5, run: 1, web: 3, task: 0.8 },
  review: { read: 8, edit: 0.3, run: 1.5, web: 0.5, task: 0.3 },
}

const SESSIONS = [
  {
    agent: 'claude', project: 'ledger', ago: 2.5, hours: 2.45, kind: 'build', branch: 'feat/ofx-import', pr: 42, cost: 4.82,
    title: 'Add OFX import for bank statements',
    prompts: [
      'Add an `import ofx <file>` command that turns a bank statement into journal entries. Match payees against existing accounts and leave anything unmatched in Expenses:Unsorted.',
      'Some banks send SGML-style OFX 1.x without closing tags. Handle both.',
      'The duplicate check should use FITID, not amount and date.',
      'Run clippy and open a PR.',
    ],
    end: 'Opened #42. `ledger import ofx` now parses OFX 1.x (SGML) and 2.x (XML), matches payees against the existing accounts, and skips transactions whose FITID is already in the journal. 14 new tests, clippy clean.\n\nNot done: currency conversion for multi-currency statements. Those are rejected with a clear error for now.',
    summary: 'Added an `import ofx` command to ledger that turns bank statements into balanced journal entries. Payees are matched against existing accounts, and unmatched ones land in Expenses:Unsorted. The parser handles both SGML-style OFX 1.x and XML OFX 2.x, and duplicates are detected by FITID rather than amount and date.\n\n**Done**\n- OFX 1.x and 2.x parsing in `src/import/ofx.rs`, with 14 tests\n- Payee matching and the Unsorted fallback\n- PR #42 opened, clippy clean\n\n**Open**\n- Multi-currency statements are rejected, not converted',
  },
  {
    agent: 'codex', project: 'ledger', ago: 2.1, hours: 1.5, kind: 'debug', branch: 'perf/balance',
    title: 'Speed up balance report on large journals',
    prompts: [
      'balance takes 9s on the 40k-entry sample journal. Profile it and fix the hot path.',
      'Keep the output byte-for-byte identical, the snapshot tests depend on it.',
    ],
    end: 'Balance on the 40k-entry journal is down from 9.1s to 0.4s. Account lookups were a linear scan per posting; they now go through a HashMap built once per report. Snapshot tests pass unchanged.',
  },
  {
    agent: 'grok', project: 'pocket-api', ago: 30, hours: 6, kind: 'build', branch: 'auth/key-rotation',
    title: 'Rotate signing keys without logging users out',
    prompts: [
      'We need to rotate the JWT signing key monthly without invalidating live sessions. Design and implement it.',
      'Publish the public keys at /.well-known/jwks.json.',
      'Old keys should stay valid for verification for 48 hours after rotation.',
      'Add a test that a token signed with the previous key still verifies.',
      'Make the rotation a CLI subcommand, not a cron inside the server.',
    ],
    recap: 'Key rotation works with a 48h overlap window. `server rotate-keys` writes a new key, the JWKS endpoint serves both, and tokens carry a kid. Remaining: document the runbook.',
    end: 'Rotation is in: tokens carry a `kid`, `/.well-known/jwks.json` serves every key still in its 48h verification window, and `server rotate-keys` adds a new signing key. The previous-key test passes.',
  },
  {
    agent: 'claude', project: 'harbor', ago: 27, hours: 3, kind: 'build', branch: 'feat/booking-form', cost: 3.1,
    title: 'Booking form with optimistic updates',
    prompts: [
      'Rebuild the slip booking form so the calendar updates optimistically and rolls back if the server rejects the booking.',
      'Show the conflict reason from the server inline, not as a toast.',
      'Add tests for the rollback path.',
    ],
    end: 'The booking form now uses useOptimistic: the slip shows as booked immediately and reverts with the server\'s reason inline if the booking is rejected. Added tests for accept, reject and network failure.',
  },
  {
    agent: 'cursor', project: 'harbor', ago: 26, hours: 1.4, kind: 'debug',
    title: 'Fix double-booking race in slip availability',
    prompts: [
      'Two people booked the same slip for the same night in production. Find the race.',
      'Fix it in the database, not in application code.',
    ],
    end: 'The availability check and the insert ran in separate transactions. Added an exclusion constraint on (slip_id, daterange) and a migration; the second concurrent booking now fails with a conflict that the form already handles.',
  },
  {
    agent: 'agy', project: 'tidepool', ago: 52, hours: 2, kind: 'build',
    prompts: [
      'Dedupe sensor readings before the feature build\n\nSome stations resend the last hour after a reconnect.',
      'Keep the first reading when timestamps and values match, and log how many were dropped per station.',
    ],
    end: 'Readings are now deduplicated on (station, timestamp, value) in `clean.py`, keeping the first. The run log reports drops per station; yesterday\'s data had 3.2% duplicates, all from four stations.',
  },
  {
    agent: 'claude', project: 'tidepool', ago: 75, hours: 1.4, kind: 'research', cost: 1.2,
    title: 'Investigate drift in weekly feature means',
    prompts: [
      'Weekly means for water_temp drifted up 0.8 degrees in October. Is it real or a pipeline artifact?',
      'Compare against the raw station data, not the cleaned table.',
    ],
    end: 'It is a pipeline artifact. Two stations switched from Fahrenheit to Celsius on 3 Oct and the unit column was ignored. Raw data shows no drift. I have not changed anything yet; the fix belongs in ingest.',
  },
  {
    agent: 'codex', project: 'pocket-api', ago: 80, hours: 2, kind: 'build', branch: 'feat/rate-limit', pr: 77,
    title: 'Add rate limiting middleware',
    prompts: [
      'Add per-token rate limiting: 60 requests a minute, burst of 20, 429 with Retry-After.',
      'Use a token bucket in memory, we only run one instance.',
      'Open a PR when tests pass.',
    ],
    end: 'Opened #77. Token-bucket limiter keyed by token id, 60/min with a burst of 20, returning 429 with Retry-After. Tests cover burst, refill and the header.',
  },
  {
    agent: 'grok', project: 'harbor', ago: 100, hours: 0.8, kind: 'review',
    title: 'Review PR #118: availability cache',
    prompts: ['Review PR #118. I care most about cache invalidation when a booking is cancelled.'],
    recap: 'Reviewed #118. Cancellation does not invalidate the cached night, so a freed slip stays unavailable for up to 5 minutes. Suggested invalidating on both create and cancel.',
    end: 'Main issue: cancelling a booking does not invalidate the cached availability, so a freed slip looks taken for up to the 5-minute TTL. Everything else looks right. Left two comments on the PR.',
  },
  {
    agent: 'claude', project: 'atlas', ago: 104, hours: 1.2, kind: 'build', cost: 0.9,
    title: 'Write the webhooks guide',
    prompts: [
      'Write a guide for webhooks: setup, signature verification, retries. Use the Go and TypeScript examples from the API repo.',
      'Shorter. Cut the history section.',
    ],
    end: 'Added `guides/webhooks.md`: endpoint setup, verifying the signature header with examples in Go and TypeScript, and the retry schedule. Linked it from getting started.',
  },
  {
    agent: 'claude', project: 'pocket-api', ago: 128, hours: 4, kind: 'build', branch: 'store/sqlite', pr: 71, cost: 6.4,
    title: 'Migrate store from BoltDB to SQLite',
    prompts: [
      'Move the store from BoltDB to SQLite. Same interface, plus a one-shot migration for existing data.',
      'Use explicit transactions, no ORM.',
      'Run the migration against the fixture database and compare counts.',
      'Open the PR.',
    ],
    end: 'Opened #71. `internal/store/sqlite.go` implements the same Store interface, and `server migrate-store` copies BoltDB data across in one transaction. On the fixture database all 12,408 records match.',
  },
  {
    agent: 'cursor', project: 'ledger', ago: 140, hours: 0.4, kind: 'research',
    title: 'Explain how postings balance',
    prompts: ['How does a transaction get balanced when one posting has no amount?'],
    end: 'The posting without an amount gets the negated sum of the others, per commodity. That happens in `Transaction::balance` before validation, so a transaction with two empty postings is rejected.',
  },
  {
    agent: 'agy', project: 'atlas', ago: 150, hours: 1, kind: 'build',
    prompts: ['Group the API reference sidebar by resource\n\nIt is grouped by HTTP method today, which nobody wants.'],
    end: 'The API reference sidebar is grouped by resource (Accounts, Tokens, Webhooks) with methods underneath. Old URLs redirect.',
  },
  {
    agent: 'codex', project: 'tidepool', ago: 160, hours: 2.5, kind: 'debug',
    title: 'Make ingest resumable after failures',
    prompts: [
      'Ingest dies halfway through when a station times out and starts over. Make it resumable.',
      'Checkpoint per station, not per file.',
    ],
    end: 'Ingest now checkpoints per station in `.ingest-state.json` and skips completed stations on restart. A timeout retries that station three times, then moves on and reports it.',
  },
  {
    agent: 'claude', project: 'dotfiles', ago: 145, hours: 0.6, kind: 'build', cost: 0.4,
    title: 'Make install.sh idempotent',
    prompts: ['Running install.sh twice duplicates lines in .zshrc. Make it idempotent and shellcheck clean.'],
    end: 'install.sh now symlinks instead of appending and checks before each step, so a second run changes nothing. shellcheck is clean.',
  },
  // Older work, for the 30-day view.
  {
    agent: 'claude', project: 'ledger', ago: 210, hours: 3, kind: 'build', pr: 38, cost: 3.9,
    title: 'Budget envelopes report', prompts: ['Add a budget report: monthly envelopes per expense account, with carry-over.'],
    end: 'Added `ledger budget` with monthly envelopes and carry-over. Opened #38.',
  },
  {
    agent: 'grok', project: 'tidepool', ago: 270, hours: 2, kind: 'research',
    title: 'Choose a dataframe library for features',
    prompts: ['Compare polars and pandas for the feature build on our largest station file.'],
    recap: 'Polars was 6x faster and used a third of the memory on the largest file. Recommended switching the feature build only.',
    end: 'Polars is about 6x faster and uses a third of the memory on the 2 GB station file. I would switch the feature build and leave ingest alone.',
  },
  {
    agent: 'codex', project: 'harbor', ago: 340, hours: 1.5, kind: 'build', title: 'Seed script for local development',
    prompts: ['Write a seed script with three marinas, forty slips and a month of bookings.'],
    end: 'Added `prisma/seed.ts`: three marinas, forty slips, and randomized bookings for the next 30 days.',
  },
  {
    agent: 'claude', project: 'harbor', ago: 430, hours: 2.2, kind: 'debug', cost: 2.2,
    title: 'Timezone bug in nightly availability',
    prompts: ['Slips show as free on the wrong night for marinas west of UTC.'],
    end: 'Nights were computed in UTC. They now use the marina\'s timezone from the database. Added tests for UTC-8 and UTC+10.',
  },
  {
    agent: 'cursor', project: 'dotfiles', ago: 520, hours: 0.5, kind: 'build', title: 'Neovim LSP setup for Go and Rust',
    prompts: ['Set up LSP in nvim for Go and Rust with format on save.'],
    end: 'Configured gopls and rust-analyzer in init.lua with format on save.',
  },
]

// Background work for the last 90 days: one to four sessions on a
// weekday, the odd one at the weekend.
const TOPICS = {
  ledger: ['multi-currency postings', 'tax lot tracking', 'recurring entries', 'CSV export', 'account aliases', 'the price database', 'periodic reports', 'the journal parser'],
  harbor: ['the waitlist', 'slip pricing rules', 'the marina dashboard', 'email receipts', 'the admin calendar', 'invoicing', 'search filters', 'the mobile layout'],
  tidepool: ['the station registry', 'outlier detection', 'the backfill job', 'feature versioning', 'the nightly export', 'unit normalization', 'the QA report'],
  'pocket-api': ['pagination', 'the audit log', 'webhook delivery', 'API key scopes', 'request tracing', 'the health check', 'error envelopes'],
  atlas: ['the quickstart', 'the changelog page', 'code sample tabs', 'the search index', 'the error reference'],
  dotfiles: ['the tmux config', 'git aliases', 'the prompt', 'macOS defaults'],
}
const VERBS = [
  ['Add', 'build'], ['Fix a bug in', 'debug'], ['Refactor', 'build'], ['Write tests for', 'build'],
  ['Speed up', 'debug'], ['Investigate', 'research'], ['Review changes to', 'review'], ['Document', 'build'],
]
const AGENT_MIX = ['claude', 'claude', 'claude', 'codex', 'codex', 'grok', 'agy', 'cursor']
const PROJECT_MIX = ['ledger', 'ledger', 'harbor', 'harbor', 'tidepool', 'pocket-api', 'pocket-api', 'atlas', 'dotfiles']

for (let day = 7; day < 90; day++) {
  const weekday = new Date(NOW - day * 24 * HOUR).getDay() % 6 !== 0
  const count = weekday ? 1 + Math.floor(rand() * 4) : Math.floor(rand() * 1.6)
  for (let i = 0; i < count; i++) {
    const project = pick(PROJECT_MIX)
    const topic = pick(TOPICS[project])
    const [verb, kind] = pick(VERBS)
    const title = `${verb} ${topic}`
    SESSIONS.push({
      agent: pick(AGENT_MIX), project, kind, title,
      ago: day * 24 + 9 - i * 2.5 - rand() * 3,
      hours: 0.3 + rand() * 2.6,
      cost: rand() * 4,
      prompts: [
        `${title}\n\nKeep the change small and add tests where it makes sense.`,
        ...(rand() < 0.6 ? ['Handle the empty case too.'] : []),
        ...(rand() < 0.4 ? ['Looks good, run the full test suite.'] : []),
      ],
      end: `${title}: done. Tests pass, and the change is limited to the files listed.`,
    })
  }
}

const SAYS = [
  'Reading how this is wired before changing anything.',
  'The failing test reproduces it. Fixing now.',
  'Tests pass locally.',
  'There is one more caller to update.',
  'Checking the callers before changing the signature.',
  'That approach breaks the snapshot tests, so trying the narrower fix.',
  'Lint is clean.',
  'The fixture data covers this case already.',
  'Adding a regression test first.',
  'This was simpler than it looked: one missing check.',
]

// A session as a list of agent-neutral events with times.
function script(spec) {
  const p = PROJECTS[spec.project]
  const weights = Object.entries(KINDS[spec.kind])
  const total = weights.reduce((a, [, w]) => a + w, 0)
  const beat = () => {
    let r = rand() * total
    for (const [k, w] of weights) if ((r -= w) < 0) return k
    return 'read'
  }
  const start = NOW - spec.ago * HOUR
  const end = start + spec.hours * HOUR
  const events = []
  spec.prompts.forEach((text, i) => {
    events.push({ t: 'user', text })
    const n = 6 + Math.floor(rand() * 16)
    for (let j = 0; j < n; j++) {
      const b = beat()
      if (b === 'read') events.push(rand() < 0.25 ? { t: 'grep', pattern: pick(['fn balance', 'TODO', 'availability', 'kid', 'station_id']) } : { t: 'read', file: pick(p.files) })
      else if (b === 'edit') events.push({ t: 'edit', file: pick(p.files) })
      else if (b === 'run') events.push({ t: 'run', cmd: pick(p.cmds) })
      else if (b === 'web') events.push({ t: 'web', url: pick(p.web) })
      else events.push({ t: 'task', desc: 'Find every caller of the changed function' })
      if (rand() < 0.1) events.push({ t: 'say', text: say() })
    }
    if (i < spec.prompts.length - 1) events.push({ t: 'say', text: say() })
  })
  events.push({ t: 'say', text: spec.end })
  const step = (end - start) / events.length
  events.forEach((e, i) => (e.at = Math.round(start + i * step + rand() * step * 0.5)))
  return { start, end, events, cwd: join(root, spec.project) }
}

const abs = (s, f) => join(s.cwd, f)
const lines = (rows) => rows.map((r) => JSON.stringify(r)).join('\n') + '\n'
function put(path, body, mtime) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, body)
  if (mtime) utimesSync(path, mtime / 1000, mtime / 1000)
  return path
}
const pr = (spec) => spec.pr && `https://github.com/example/${spec.project}/pull/${spec.pr}`

const writers = {
  claude(spec, s, id) {
    const rows = [{ type: 'ai-title', aiTitle: spec.title, sessionId: id }]
    const base = { cwd: s.cwd, gitBranch: spec.branch ?? 'main', sessionId: id }
    let n = 0
    const tool = (name, input) => ({ type: 'tool_use', id: `toolu_${n}`, name, input })
    for (const e of s.events) {
      const at = iso(e.at)
      if (e.t === 'user') {
        rows.push({ ...base, type: 'user', timestamp: at, message: { role: 'user', content: e.text } })
        continue
      }
      const block =
        e.t === 'say' ? { type: 'text', text: e.text }
        : e.t === 'read' ? tool('Read', { file_path: abs(s, e.file) })
        : e.t === 'grep' ? tool('Grep', { pattern: e.pattern, path: s.cwd })
        : e.t === 'edit' ? tool('Edit', { file_path: abs(s, e.file), old_string: '…', new_string: '…' })
        : e.t === 'run' ? tool('Bash', { command: e.cmd })
        : e.t === 'web' ? tool('WebFetch', { url: e.url, prompt: 'Summarize the relevant section' })
        : tool('Task', { description: e.desc, prompt: e.desc })
      rows.push({
        ...base, type: 'assistant', timestamp: at,
        message: { id: `msg_${id.slice(0, 8)}_${n++}`, model: 'claude-opus-5-5', role: 'assistant', content: [block], usage: { input_tokens: 40, cache_read_input_tokens: 18000 + n * 300, output_tokens: 180 } },
      })
    }
    if (pr(spec)) rows.push({ type: 'pr-link', prUrl: pr(spec), sessionId: id })
    if (spec.cost) rows.push({ type: 'cost-state', totalCostUSD: spec.cost })
    const slug = s.cwd.replace(/[/.]/g, '-')
    return put(join(home, '.claude/projects', slug, `${id}.jsonl`), lines(rows), s.end)
  },

  codex(spec, s, id) {
    const rows = [
      { timestamp: iso(s.start), type: 'session_meta', payload: { id, timestamp: iso(s.start), cwd: s.cwd, git: { branch: spec.branch ?? 'main' } } },
      { timestamp: iso(s.start), type: 'turn_context', payload: { model: 'gpt-5-codex', cwd: s.cwd } },
    ]
    const call = (at, name, args) => rows.push({ timestamp: at, type: 'response_item', payload: { type: 'function_call', name, arguments: JSON.stringify(args) } })
    let tokens = 0
    for (const e of s.events) {
      const at = iso(e.at)
      if (e.t === 'user') rows.push({ timestamp: at, type: 'event_msg', payload: { type: 'user_message', message: e.text } })
      else if (e.t === 'say') rows.push({ timestamp: at, type: 'event_msg', payload: { type: 'agent_message', message: e.text } })
      else if (e.t === 'edit') rows.push({ timestamp: at, type: 'response_item', payload: { type: 'custom_tool_call', name: 'apply_patch', input: `*** Begin Patch\n*** Update File: ${e.file}\n@@\n-old\n+new\n*** End Patch` } })
      else if (e.t === 'read') call(at, 'shell', { command: ['bash', '-lc', `sed -n '1,160p' ${e.file}`], workdir: s.cwd })
      else if (e.t === 'grep') call(at, 'shell', { command: ['bash', '-lc', `rg -n '${e.pattern}'`], workdir: s.cwd })
      else if (e.t === 'run') call(at, 'shell', { command: ['bash', '-lc', e.cmd], workdir: s.cwd })
      else if (e.t === 'web') call(at, 'web_search', { query: e.url })
      else call(at, 'update_plan', { plan: [{ step: e.desc, status: 'in_progress' }] })
      tokens += 2400
      rows.push({ timestamp: at, type: 'event_msg', payload: { type: 'token_count', info: { total_token_usage: { input_tokens: tokens * 9, output_tokens: tokens / 6 } } } })
    }
    const d = new Date(s.start)
    const dir = join(home, '.codex/sessions', String(d.getUTCFullYear()), String(d.getUTCMonth() + 1).padStart(2, '0'), String(d.getUTCDate()).padStart(2, '0'))
    const stamp = iso(s.start).slice(0, 19).replace(/:/g, '-')
    appendLine(join(home, '.codex/session_index.jsonl'), { id, thread_name: spec.title })
    return put(join(dir, `rollout-${stamp}-${id}.jsonl`), lines(rows), s.end)
  },

  grok(spec, s, id) {
    const workspace = join(home, '.grok/sessions', encodeURIComponent(s.cwd))
    const dir = join(workspace, id)
    const rows = []
    let calls = []
    const flush = (text = '') => {
      if (text || calls.length) rows.push({ type: 'assistant', content: text, tool_calls: calls })
      calls = []
    }
    const call = (name, args) => calls.push({ id: `call_${rows.length}_${calls.length}`, name, arguments: JSON.stringify(args) })
    for (const e of s.events) {
      if (e.t === 'user') {
        flush()
        rows.push({ type: 'user', content: e.text })
        appendLine(join(workspace, 'prompt_history.jsonl'), { session_id: id, prompt: e.text, timestamp: iso(e.at) })
      } else if (e.t === 'say') flush(e.text)
      else if (e.t === 'read') call('read_file', { path: abs(s, e.file) })
      else if (e.t === 'grep') call('grep_search', { query: e.pattern })
      else if (e.t === 'edit') call('edit_file', { path: abs(s, e.file) })
      else if (e.t === 'run') call('run_terminal_command', { command: e.cmd })
      else if (e.t === 'web') call('web_search', { query: e.url })
      else call('spawn_subagent', { task: e.desc })
    }
    flush()
    put(join(dir, 'summary.json'), JSON.stringify({
      info: { cwd: s.cwd }, generated_title: spec.title, created_at: iso(s.start), last_active_at: iso(s.end),
      current_model_id: 'grok-code-fast-1', last_recap: spec.recap,
    }), s.end)
    put(join(dir, 'usage.json'), JSON.stringify({ session: { inputTokens: 1.8e6, outputTokens: 4.1e4, costUsdTicks: Math.round(spec.hours * 0.6 * 1e10) } }), s.end)
    return put(join(dir, 'chat_history.jsonl'), lines(rows), s.end)
  },

  agy(spec, s, id) {
    const rows = []
    let calls = []
    const flush = (at, text = '') => {
      if (text || calls.length) rows.push({ type: 'PLANNER_RESPONSE', content: text, tool_calls: calls, created_at: iso(at) })
      calls = []
    }
    const call = (name, args) => calls.push({ name, args: Object.fromEntries(Object.entries(args).map(([k, v]) => [k, JSON.stringify(v)])) })
    for (const e of s.events) {
      if (e.t === 'user') {
        flush(e.at)
        rows.push({ type: 'USER_INPUT', source: 'USER_EXPLICIT', content: `<USER_REQUEST>\n${e.text}\n</USER_REQUEST>`, created_at: iso(e.at) })
      } else if (e.t === 'say') flush(e.at, e.text)
      else if (e.t === 'read') call('view_file', { AbsolutePath: abs(s, e.file) })
      else if (e.t === 'grep') call('grep_search', { Query: e.pattern, SearchPath: s.cwd })
      else if (e.t === 'edit') call('replace_file_content', { TargetFile: abs(s, e.file) })
      else if (e.t === 'run') call('run_command', { CommandLine: e.cmd, Cwd: s.cwd })
      else if (e.t === 'web') call('read_url_content', { Url: e.url })
      else call('browser_subagent', { Task: e.desc })
      if (calls.length >= 3) flush(e.at)
    }
    flush(s.end)
    appendLine(join(home, '.gemini/antigravity-cli/history.jsonl'), { conversationId: id, workspace: s.cwd })
    return put(join(home, '.gemini/antigravity-cli/brain', id, '.system_generated/logs/transcript.jsonl'), lines(rows), s.end)
  },

  cursor(spec, s, id) {
    const rows = []
    let blocks = []
    const flush = () => {
      if (blocks.length) rows.push({ role: 'assistant', message: { content: blocks } })
      blocks = []
    }
    const tool = (name, input) => blocks.push({ type: 'tool_use', name, input })
    for (const e of s.events) {
      if (e.t === 'user') {
        flush()
        rows.push({ role: 'user', message: { content: [{ type: 'text', text: `<user_query>\n${e.text}\n</user_query>` }] } })
      } else if (e.t === 'say') blocks.push({ type: 'text', text: e.text })
      else if (e.t === 'read') tool('Read', { path: abs(s, e.file) })
      else if (e.t === 'grep') tool('Grep', { pattern: e.pattern })
      else if (e.t === 'edit') tool('StrReplace', { path: abs(s, e.file) })
      else if (e.t === 'run') tool('Shell', { command: e.cmd })
      else if (e.t === 'web') tool('WebFetch', { url: e.url })
      else tool('Task', { description: e.desc })
    }
    flush()
    const hash = createHash('md5').update(s.cwd).digest('hex')
    put(join(home, '.cursor/chats', hash, id, 'meta.json'), JSON.stringify({ title: spec.title, cwd: s.cwd, createdAtMs: s.start, updatedAtMs: s.end }), s.end)
    return put(join(home, '.cursor/projects', s.cwd.replace(/[/.]/g, '-'), 'agent-transcripts', id, `${id}.jsonl`), lines(rows), s.end)
  },
}

function appendLine(path, row) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, JSON.stringify(row) + '\n', { flag: 'a' })
}

// The index layout and version live in src/adapters/index.rs.
const here = dirname(fileURLToPath(import.meta.url))
const version = readFileSync(join(here, '../../src/adapters/index.rs'), 'utf8').match(/VERSION: &str = "([^"]+)"/)[1]

for (const d of ['.claude', '.codex', '.grok', '.gemini', '.cursor', '.cache/sessions']) rmSync(join(home, d), { recursive: true, force: true })
for (const p of Object.keys(PROJECTS)) mkdirSync(join(root, p), { recursive: true })

for (const spec of SESSIONS) {
  const id = uuid(spec.agent + spec.title + spec.ago)
  const s = script(spec)
  const path = writers[spec.agent](spec, s, id)
  if (spec.summary) {
    const st = statSync(path)
    put(
      join(home, '.cache/sessions', version, spec.agent, `${id}.summary.json`),
      JSON.stringify({ stamp: { bytes: st.size, modified_ms: Math.floor(st.mtimeMs) }, text: spec.summary }),
    )
  }
}
console.log(`${SESSIONS.length} sessions under ${home}, projects under ${root}`)
