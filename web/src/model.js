// Pure view-model helpers: no DOM, no fetch. Tested in model.test.js.

export const AGENTS = [
  { id: 'claude', name: 'Claude' },
  { id: 'codex', name: 'Codex' },
  { id: 'grok', name: 'Grok' },
  { id: 'agy', name: 'Antigravity' },
  { id: 'cursor', name: 'Cursor' },
]
export const agentName = (id) => AGENTS.find((a) => a.id === id)?.name ?? id

// The backend's eight beat channels (domain::session::Beat), folded into
// what the strata draw: talk, read, run, reach (web, delegation, other),
// edit — and prompts, drawn as notches rather than fill.
export const CHANNELS = [
  { id: 'edit', name: 'Edits' },
  { id: 'run', name: 'Commands' },
  { id: 'read', name: 'Reading' },
  { id: 'reach', name: 'Web & agents' },
  { id: 'talk', name: 'Replies' },
]

export function fold(column) {
  const [prompt, reply, read, edit, run, web, delegate, other] = column
  return { prompt, talk: reply, read, edit, run, reach: web + delegate + other }
}

export const BEAT_CHANNEL = { prompt: 'talk', reply: 'talk', read: 'read', edit: 'edit', run: 'run', web: 'reach', delegate: 'reach', other: 'reach' }

export function tilde(path, home) {
  if (!path) return ''
  return home && path.startsWith(home) ? '~' + path.slice(home.length) : path
}

/** `path` cut in the middle, keeping its head and its last segments. */
export function shortPath(path, max = 64) {
  if (!path || path.length <= max) return path
  const parts = path.split('/')
  let tail = parts.pop()
  while (parts.length > 1 && tail.length + parts[parts.length - 1].length + 1 < max - 12) tail = parts.pop() + '/' + tail
  const head = parts.slice(0, 2).join('/')
  return `${head.slice(0, Math.max(4, max - tail.length - 2))}/…/${tail}`
}

export const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`

export const projectName = (cwd) => (cwd ? cwd.replace(/\/+$/, '').split('/').pop() : 'no directory')

/** The home directory, guessed from the paths the sessions ran in. */
export function guessHome(cwds) {
  const m = cwds.map((c) => c && c.match(/^(\/Users\/[^/]+|\/home\/[^/]+)/)).find(Boolean)
  return m ? m[1] : ''
}

export function ago(iso, now = Date.now()) {
  const s = Math.max(0, (now - Date.parse(iso)) / 1000)
  if (s < 60) return 'just now'
  if (s < 3600) return `${Math.floor(s / 60)}m ago`
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`
  if (s < 86400 * 7) return `${Math.floor(s / 86400)}d ago`
  return new Date(iso).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
}

export function stamp(iso) {
  if (!iso) return ''
  return new Date(iso).toLocaleString(undefined, { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' })
}

export function duration(fromIso, toIso) {
  const m = (Date.parse(toIso) - Date.parse(fromIso)) / 60000
  if (!(m >= 0)) return ''
  if (m < 1) return 'under a minute'
  if (m < 90) return `${Math.round(m)} min`
  if (m < 60 * 36) return `${Math.round(m / 60)} h`
  return `${Math.round(m / 1440)} days`
}

export const compact = (n) =>
  n == null ? '—' : n >= 1e9 ? `${(n / 1e9).toFixed(1)}B` : n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e4 ? `${Math.round(n / 1e3)}k` : String(n)

/** A session's span in ms; a session with no start is a moment at its update. */
export function span(s) {
  const end = Date.parse(s.updated)
  const start = s.started ? Math.min(Date.parse(s.started), end) : end
  return [start, end]
}

/**
 * The loom: one lane per project, newest activity first. Inside a lane,
 * sessions that overlap in time go to separate rows (first-fit), so
 * parallel agents read as parallel threads.
 */
export function weave(sessions, from, to, gapMs = 0) {
  const lanes = new Map()
  for (const s of sessions) {
    const [a, b] = span(s)
    if (b < from || a > to) continue
    const key = s.cwd ?? ''
    if (!lanes.has(key)) lanes.set(key, { cwd: s.cwd, name: projectName(s.cwd), sessions: [], last: 0 })
    const lane = lanes.get(key)
    lane.sessions.push(s)
    lane.last = Math.max(lane.last, b)
  }
  const out = [...lanes.values()].sort((x, y) => y.last - x.last)
  // Two projects with one name are told apart by their parent directory.
  for (const lane of out) {
    if (out.some((o) => o !== lane && o.name === lane.name) && lane.cwd) lane.name = lane.cwd.split('/').slice(-2).join('/')
  }
  for (const lane of out) {
    const rows = []
    for (const s of [...lane.sessions].sort((x, y) => span(x)[0] - span(y)[0])) {
      const [a, b] = span(s)
      const row = rows.find((r) => r.end + gapMs < a)
      if (row) {
        row.items.push(s)
        row.end = Math.max(row.end, b)
      } else rows.push({ end: b, items: [s] })
    }
    lane.rows = rows.map((r) => r.items)
  }
  return out
}

/** Day boundaries between `from` and `to`, at most `max` of them. */
export function ticks(from, to, max = 12) {
  const day = 86400000
  const days = Math.ceil((to - from) / day)
  const step = Math.max(1, Math.ceil(days / max))
  const first = new Date(from)
  first.setHours(0, 0, 0, 0)
  const out = []
  for (let t = first.getTime() + day; t < to; t += day * step) out.push(t)
  return out
}
