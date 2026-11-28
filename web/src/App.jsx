import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Search } from 'lucide-react'
import { SegmentedNav, TerminalInput, TerminalSplit } from '@quantumwake/terminal-ux-components'
import { api } from './api.js'
import { Inspector } from './Inspector.jsx'
import { Loom } from './Loom.jsx'
import { SessionList } from './SessionList.jsx'
import { Sigil } from './Sigil.jsx'
import { AGENTS, guessHome, plural, projectName, span } from './model.js'
import { THEMES, readTheme, writeTheme } from './themes.js'

const DAY = 86400000
const RANGES = [
  { id: '7', label: '7 days' },
  { id: '30', label: '30 days' },
  { id: '90', label: '90 days' },
  { id: 'all', label: 'All' },
]

function useNarrow() {
  const q = '(max-width: 900px)'
  const [narrow, setNarrow] = useState(() => window.matchMedia(q).matches)
  useEffect(() => {
    const m = window.matchMedia(q)
    const on = () => setNarrow(m.matches)
    m.addEventListener('change', on)
    return () => m.removeEventListener('change', on)
  }, [])
  return narrow
}

function useSessions() {
  const [state, setState] = useState({ sessions: null, unreadable: [], error: null })
  const load = useCallback(() => {
    api.sessions().then(
      (d) => setState({ sessions: d.sessions, unreadable: d.unreadable, error: null }),
      (e) => setState((s) => ({ ...s, error: e.message })),
    )
  }, [])
  useEffect(() => {
    load()
    const t = setInterval(() => document.visibilityState === 'visible' && load(), 15000)
    return () => clearInterval(t)
  }, [load])
  return state
}

function useSearch(query) {
  const [hits, setHits] = useState(null)
  useEffect(() => {
    const q = query.trim()
    if (!q) return setHits(null)
    let live = true
    const t = setTimeout(() => {
      api.search(q).then((d) => live && setHits(new Map(d.hits.map((h) => [h.key, h]))), () => live && setHits(new Map()))
    }, 220)
    return () => { live = false; clearTimeout(t) }
  }, [query])
  return hits
}

export function App() {
  const { sessions, unreadable, error } = useSessions()
  const [theme, setTheme] = useState(readTheme)
  const [agents, setAgents] = useState(() => new Set())
  const [range, setRange] = useState('30')
  const [project, setProject] = useState(null)
  const [query, setQuery] = useState('')
  const [selected, setSelected] = useState(null)
  const hits = useSearch(query)
  const narrow = useNarrow()
  const searchBox = useRef(null)

  const all = sessions ?? []
  const home = useMemo(() => guessHome(all.map((s) => s.cwd)), [all])
  const byAgent = useMemo(() => all.filter((s) => !agents.size || agents.has(s.agent)), [all, agents])
  const [from, to] = useMemo(() => {
    const now = Date.now()
    if (range !== 'all') return [now - Number(range) * DAY, now + DAY / 12]
    const first = Math.min(now - DAY, ...byAgent.map((s) => span(s)[0]))
    return [first - DAY / 2, now + DAY / 12]
  }, [range, byAgent])

  const visible = useMemo(() => {
    let v = byAgent.filter((s) => project == null || (s.cwd ?? '') === project)
    if (hits) v = v.filter((s) => hits.has(s.key)).sort((a, b) => hits.get(b.key).score - hits.get(a.key).score)
    return v
  }, [byAgent, project, hits])
  const lit = useMemo(() => (hits ? new Set(hits.keys()) : null), [hits])

  useEffect(() => {
    const onKey = (e) => {
      const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)
      if (e.key === '/' && !typing) {
        e.preventDefault()
        searchBox.current?.querySelector('input')?.focus()
      } else if (e.key === 'Escape' && typing) {
        setQuery('')
        e.target.blur()
      } else if ((e.key === 'j' || e.key === 'k') && !typing && visible.length) {
        const i = visible.findIndex((s) => s.key === selected)
        const next = e.key === 'j' ? Math.min(visible.length - 1, i + 1) : Math.max(0, i - 1)
        setSelected(visible[next].key)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [visible, selected])

  const toggleAgent = (id) =>
    setAgents((cur) => {
      const next = new Set(cur)
      next.has(id) ? next.delete(id) : next.add(id)
      return next
    })
  const pickTheme = (id) => {
    setTheme(id)
    writeTheme(id)
  }

  const projects = new Set(all.map((s) => s.cwd ?? '')).size
  const counts = Object.fromEntries(AGENTS.map((a) => [a.id, all.filter((s) => s.agent === a.id).length]))

  const left = (
    <div style={{ flex: 1, minWidth: 0, height: '100%', overflow: 'auto' }}>
      <div style={{ padding: '14px 16px 10px', display: 'flex', flexWrap: 'wrap', gap: 10, alignItems: 'center' }}>
        <div ref={searchBox} style={{ flex: '1 1 260px', minWidth: 0 }}>
          <TerminalInput
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search prompts, replies and commands"
            icon={<Search size={14} />}
            size="small"
          />
        </div>
        <SegmentedNav items={RANGES} value={range} onChange={setRange} size="small" label="Time window" />
      </div>
      <div role="group" aria-label="Agents" style={{ padding: '0 16px 12px', display: 'flex', flexWrap: 'wrap', gap: 6 }}>
        {AGENTS.filter((a) => counts[a.id]).map((a) => {
          const on = agents.has(a.id)
          return (
            <button
              key={a.id}
              aria-pressed={on}
              onClick={() => toggleAgent(a.id)}
              style={{
                display: 'inline-flex', alignItems: 'center', gap: 7, padding: '4px 10px 4px 8px', font: 'inherit', fontSize: 12.5,
                cursor: 'pointer', color: on ? 'var(--ink)' : 'var(--body)',
                background: on ? 'var(--plate)' : 'transparent', border: `1px solid ${on ? 'var(--ink)' : 'var(--line)'}`,
              }}
            >
              <Sigil agent={a.id} size={13} />
              {a.name}
              <span style={{ color: 'var(--faint)', fontVariantNumeric: 'tabular-nums' }}>{counts[a.id]}</span>
            </button>
          )
        })}
        {(agents.size > 0 || project != null) && (
          <button onClick={() => { setAgents(new Set()); setProject(null) }} style={{ ...plainButton, marginLeft: 4 }}>
            Clear filters
          </button>
        )}
      </div>

      <div className="plate" style={{ margin: '0 16px', padding: '8px 0 6px' }}>
        <Loom sessions={byAgent} from={from} to={to} selected={selected} onSelect={setSelected} lit={lit} project={project} onProject={setProject} />
      </div>

      <div style={{ padding: '18px 16px 8px', display: 'flex', alignItems: 'baseline', gap: 10 }}>
        <h2 style={{ margin: 0, fontSize: 14, fontWeight: 600, color: 'var(--ink)' }}>
          {hits ? 'Matches' : project != null ? projectName(project) : 'Sessions'}
        </h2>
        <span style={{ color: 'var(--faint)', fontSize: 12.5 }}>{visible.length}</span>
      </div>
      <SessionList
        sessions={visible}
        selected={selected}
        onSelect={setSelected}
        hits={hits}
        empty={hits ? 'No session mentions that. Try fewer words, or "a quoted phrase".' : 'No sessions match these filters.'}
      />
      {unreadable.length > 0 && (
        <p style={{ padding: '10px 16px', margin: 0, fontSize: 12, color: 'var(--faint)' }} title={unreadable.join('\n')}>
          {unreadable.length} session(s) could not be read.
        </p>
      )}
    </div>
  )
  const right = (
    <div style={{ flex: 1, minWidth: 0, height: '100%', overflow: 'auto', background: 'var(--panel)' }}>
      <Inspector sessionKey={selected} home={home} />
    </div>
  )

  return (
    <div style={{ height: '100%', display: 'flex', flexDirection: 'column' }}>
      <header style={{ display: 'flex', alignItems: 'center', gap: 16, padding: '10px 16px', borderBottom: '1px solid var(--line)', background: 'var(--panel)', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 9 }}>
          <Mark />
          <h1 style={{ margin: 0, fontSize: 16, fontWeight: 600, color: 'var(--ink)', letterSpacing: '-0.01em' }}>Sessions</h1>
        </div>
        <span style={{ color: 'var(--muted)', fontSize: 13 }}>
          {sessions ? `${plural(all.length, 'session', 'sessions')} in ${plural(projects, 'project', 'projects')} on this machine` : error ? '' : 'Reading sessions…'}
        </span>
        {error && <span style={{ color: 'var(--err)', fontSize: 13 }}>{error}</span>}
        <div style={{ marginLeft: 'auto' }}>
          <SegmentedNav items={THEMES} value={theme} onChange={pickTheme} size="small" label="Theme" />
        </div>
      </header>
      <main style={{ flex: 1, minHeight: 0 }}>
        {narrow ? (
          <div style={{ height: '100%', overflow: 'auto' }}>
            {left}
            {selected && <div style={{ borderTop: '1px solid var(--line)' }}>{right}</div>}
          </div>
        ) : (
          <TerminalSplit className="h-full w-full" defaultSizes={[0.56, 0.44]} minSize={360} dividerSize={1} dividerClassName="bg-[var(--line)] hover:bg-[var(--ink)]">
            {left}
            {right}
          </TerminalSplit>
        )}
      </main>
    </div>
  )
}

const plainButton = { background: 'none', border: 0, padding: 0, color: 'var(--ink)', textDecoration: 'underline', cursor: 'pointer', font: 'inherit', fontSize: 12.5 }

/** The wordmark: three strata columns, the middle one an edit. */
function Mark() {
  return (
    <svg width="18" height="18" viewBox="0 0 16 16" aria-hidden style={{ display: 'block' }}>
      <rect x="1" y="9" width="3.4" height="6" fill="var(--ch-run)" />
      <rect x="6.3" y="3" width="3.4" height="12" fill="var(--a-claude)" />
      <rect x="11.6" y="6" width="3.4" height="9" fill="var(--ch-read)" />
      <rect x="6.3" y="0.4" width="3.4" height="1.4" fill="var(--ink)" />
    </svg>
  )
}
