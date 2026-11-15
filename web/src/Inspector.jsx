import { useEffect, useMemo, useState } from 'react'
import { marked } from 'marked'
import DOMPurify from 'dompurify'
import { KeyValueList, SegmentedNav, TerminalButton } from '@quantumwake/terminal-ux-components'
import { api } from './api.js'
import { Sigil } from './Sigil.jsx'
import { Strata, StrataLegend, Swatch } from './Strata.jsx'
import { BEAT_CHANNEL, agentName, compact, duration, plural, shortPath, stamp, tilde } from './model.js'

const TABS = [
  { id: 'brief', label: 'Brief' },
  { id: 'assets', label: 'Assets' },
  { id: 'talk', label: 'Conversation' },
]

function Prose({ text }) {
  const html = useMemo(() => DOMPurify.sanitize(marked.parse(text ?? '', { async: false, breaks: true })), [text])
  return <div className="prose" dangerouslySetInnerHTML={{ __html: html }} />
}

function Section({ title, note, children }) {
  return (
    <section style={{ marginTop: 22 }}>
      <h3 style={{ margin: '0 0 8px', fontSize: 13, fontWeight: 600, color: 'var(--ink)' }}>
        {title}
        {note && <span style={{ marginLeft: 8, fontWeight: 400, color: 'var(--faint)' }}>{note}</span>}
      </h3>
      {children}
    </section>
  )
}

export function Inspector({ sessionKey, home }) {
  const [data, setData] = useState(null)
  const [error, setError] = useState(null)
  const [tab, setTab] = useState('brief')
  const [notice, setNotice] = useState(null)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    if (!sessionKey) return
    let live = true
    setData(null)
    setError(null)
    setNotice(null)
    api.session(sessionKey).then((d) => live && setData(d), (e) => live && setError(e.message))
    return () => { live = false }
  }, [sessionKey])

  if (!sessionKey) return <Empty />
  if (error) return <p style={{ padding: 24, color: 'var(--err)' }}>{error}</p>
  if (!data) return <p style={{ padding: 24, color: 'var(--muted)' }}>Reading the session…</p>

  const s = data.session
  const agent = s.key.split(':')[0]

  const resume = async () => {
    setNotice(null)
    try {
      await api.resume(s.key)
      setNotice({ ok: true, text: 'Opened in a new terminal window.' })
    } catch (e) {
      setNotice({ ok: false, text: e.message })
    }
  }
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(data.resume.line)
      setNotice({ ok: true, text: 'Command copied.' })
    } catch {
      setNotice({ ok: false, text: 'The browser blocked the clipboard. Select the command below instead.' })
    }
  }
  const summarize = async () => {
    setBusy(true)
    setNotice(null)
    try {
      const sum = await api.summarize(s.key)
      setData((d) => ({ ...d, summary: sum }))
      setTab('brief')
    } catch (e) {
      setNotice({ ok: false, text: e.message })
    } finally {
      setBusy(false)
    }
  }

  return (
    <article style={{ padding: '20px 22px 40px', maxWidth: 880 }}>
      <header>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, color: 'var(--muted)', fontSize: 13 }}>
          <Sigil agent={agent} size={15} />
          {agentName(agent)}
          {s.model && <span style={{ color: 'var(--faint)' }}>{s.model}</span>}
        </div>
        <h2 style={{ margin: '6px 0 4px', fontSize: 21, lineHeight: 1.25, fontWeight: 600, color: 'var(--ink)', letterSpacing: '-0.01em' }}>{s.title}</h2>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '2px 14px', fontSize: 12.5, color: 'var(--muted)' }}>
          <span className="mono" title={s.cwd ?? ''}>{tilde(s.cwd, home) || 'no directory recorded'}</span>
          {s.branch && <span className="mono">{s.branch}</span>}
          <span>
            {s.started ? `${stamp(s.started)} to ${stamp(s.updated)}, ${duration(s.started, s.updated)}` : stamp(s.updated)}
          </span>
        </div>
      </header>

      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, marginTop: 16 }}>
        <TerminalButton size="small" onClick={resume} disabled={!data.resume.ok} title={data.resume.error}>
          Resume in terminal
        </TerminalButton>
        <TerminalButton size="small" variant="secondary" onClick={copy}>Copy command</TerminalButton>
        <TerminalButton size="small" variant="secondary" onClick={summarize} disabled={busy}>
          {busy ? 'Summarizing…' : data.summary ? 'Summarize again' : 'Summarize'}
        </TerminalButton>
      </div>
      <div className="mono" style={{ marginTop: 8, color: 'var(--faint)', userSelect: 'all', overflowWrap: 'anywhere' }}>{data.resume.line}</div>
      {!data.resume.ok && <div style={{ marginTop: 4, fontSize: 12.5, color: 'var(--err)' }}>{data.resume.error}</div>}
      {notice && <div role="status" style={{ marginTop: 6, fontSize: 12.5, color: notice.ok ? 'var(--ok)' : 'var(--err)' }}>{notice.text}</div>}

      <div className="plate" style={{ marginTop: 18, padding: '10px 12px 12px' }}>
        <Strata rhythm={s.rhythm} agent={agent} height={64} interactive />
        <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11, color: 'var(--faint)', margin: '4px 0 8px' }}>
          <span>start</span>
          <span>end</span>
        </div>
        <StrataLegend agent={agent} />
      </div>

      <div style={{ marginTop: 18 }}>
        <SegmentedNav items={TABS} value={tab} onChange={setTab} size="small" label="Session views" />
      </div>
      {tab === 'brief' && <Brief s={s} summary={data.summary} agent={agent} />}
      {tab === 'assets' && <Assets s={s} agent={agent} home={home} />}
      {tab === 'talk' && <Conversation sessionKey={s.key} agent={agent} home={home} cwd={s.cwd} />}
    </article>
  )
}

function Brief({ s, summary, agent }) {
  const st = s.stats
  const items = [
    { label: 'Prompts', value: st.prompts },
    { label: 'Replies', value: st.replies },
    { label: 'Tool calls', value: st.tool_calls },
    st.subagents ? { label: 'Subagents', value: st.subagents } : null,
    st.tokens_in != null ? { label: 'Tokens in / out', value: `${compact(st.tokens_in)} / ${compact(st.tokens_out)}` } : null,
    st.cost_usd != null ? { label: 'Cost', value: `$${st.cost_usd.toFixed(2)}` } : null,
    { label: 'Transcript', value: `${(s.bytes / 1e6).toFixed(1)} MB`, mono: true },
  ].filter(Boolean)
  return (
    <>
      {s.goal && (
        <Section title="What it set out to do">
          <Prose text={s.goal} />
        </Section>
      )}
      {summary ? (
        <Section title="Summary" note={summary.stale ? 'written before the session last changed' : 'written by claude -p'}>
          <Prose text={summary.text} />
        </Section>
      ) : (
        s.recap && (
          <Section title="Recap" note={`kept by ${agentName(agent)}`}>
            <Prose text={s.recap} />
          </Section>
        )
      )}
      {s.outcome && (
        <Section title="Where it ended">
          <Prose text={s.outcome} />
        </Section>
      )}
      <Section title="Numbers">
        <KeyValueList items={items} />
      </Section>
    </>
  )
}

function Bar({ value, max, fill }) {
  return <span style={{ display: 'inline-block', height: 6, width: `${Math.max(4, (value / max) * 100)}%`, background: fill }} />
}

function Assets({ s, agent, home }) {
  const [allCmds, setAllCmds] = useState(false)
  const { files, commands, links, tools } = s.assets
  const rel = (p) => (s.cwd && p.startsWith(s.cwd + '/') ? p.slice(s.cwd.length + 1) : tilde(p, home))
  const maxTouch = Math.max(1, ...files.map((f) => f.reads + f.edits))
  const maxTool = Math.max(1, ...tools.map((t) => t.count))
  const cmds = allCmds ? commands : commands.slice(-12)
  const edited = files.filter((f) => f.edits).length

  return (
    <>
      <Section title="Files" note={files.length ? `${edited} edited, ${files.length - edited} only read` : null}>
        {!files.length && <p style={{ margin: 0, color: 'var(--muted)' }}>No file was read or edited through a tool.</p>}
        <div style={{ display: 'grid', gridTemplateColumns: 'minmax(0,1fr) 110px', gap: '5px 14px', alignItems: 'center' }}>
          {files.slice(0, 80).map((f) => (
            <FileRow key={f.path} f={f} rel={rel(f.path)} agent={agent} max={maxTouch} />
          ))}
        </div>
      </Section>
      {links.length > 0 && (
        <Section title="Pull requests and issues">
          <ul style={{ margin: 0, paddingLeft: 0, listStyle: 'none' }}>
            {links.map((l) => (
              <li key={l} className="mono" style={{ padding: '2px 0' }}>
                <a href={l} target="_blank" rel="noreferrer" style={{ color: 'var(--ink)' }}>{l.replace('https://github.com/', '')}</a>
              </li>
            ))}
          </ul>
        </Section>
      )}
      {commands.length > 0 && (
        <Section title="Commands" note={commands.length > 12 && !allCmds ? `last 12 of ${commands.length}` : null}>
          <div className="plate mono" style={{ padding: '8px 10px', maxHeight: 360, overflow: 'auto' }}>
            {cmds.map((c, i) => (
              <div key={i} style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere', padding: '2px 0', color: 'var(--body)' }}>
                <span style={{ color: 'var(--faint)' }}>$ </span>{c.split('\n')[0]}
              </div>
            ))}
          </div>
          {commands.length > 12 && (
            <button onClick={() => setAllCmds(!allCmds)} style={linkButton}>{allCmds ? 'Show the last 12' : `Show all ${commands.length}`}</button>
          )}
        </Section>
      )}
      {tools.length > 0 && (
        <Section title="Tools used">
          <div style={{ display: 'grid', gridTemplateColumns: 'minmax(0,180px) minmax(0,1fr) 40px', gap: '4px 12px', alignItems: 'center', fontSize: 12.5 }}>
            {tools.slice(0, 18).map((t) => (
              <ToolRow key={t.name} t={t} max={maxTool} agent={agent} />
            ))}
          </div>
        </Section>
      )}
    </>
  )
}

const linkButton = { marginTop: 6, background: 'none', border: 0, padding: 0, color: 'var(--ink)', textDecoration: 'underline', cursor: 'pointer', font: 'inherit', fontSize: 12.5 }

function FileRow({ f, rel, agent, max }) {
  return (
    <>
      <span className="mono" title={f.path} style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', color: f.edits ? 'var(--ink)' : 'var(--muted)' }}>
        {shortPath(rel)}
      </span>
      <span title={`${f.edits} edits, ${f.reads} reads`} style={{ display: 'flex', gap: 2, alignItems: 'center' }}>
        {f.edits > 0 && <Bar value={f.edits} max={max} fill={`var(--a-${agent})`} />}
        {f.reads > 0 && <Bar value={f.reads} max={max} fill="var(--ch-read)" />}
      </span>
    </>
  )
}

function ToolRow({ t, max, agent }) {
  return (
    <>
      <span className="mono" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{t.name}</span>
      <span><Bar value={t.count} max={max} fill="var(--ch-run)" /></span>
      <span style={{ textAlign: 'right', color: 'var(--ink)', fontVariantNumeric: 'tabular-nums' }}>{t.count}</span>
    </>
  )
}

function Conversation({ sessionKey, agent, home, cwd }) {
  const [msgs, setMsgs] = useState(null)
  const [error, setError] = useState(null)
  const [showTools, setShowTools] = useState(false)
  useEffect(() => {
    let live = true
    api.transcript(sessionKey).then((d) => live && setMsgs(d.messages), (e) => live && setError(e.message))
    return () => { live = false }
  }, [sessionKey])

  if (error) return <p style={{ color: 'var(--err)' }}>{error}</p>
  if (!msgs) return <p style={{ color: 'var(--muted)' }}>Reading the conversation…</p>
  const rel = (p) => (cwd && p.startsWith(cwd + '/') ? p.slice(cwd.length + 1) : tilde(p, home))

  return (
    <div style={{ marginTop: 16 }}>
      <label style={{ display: 'inline-flex', gap: 8, alignItems: 'center', fontSize: 12.5, color: 'var(--muted)', cursor: 'pointer' }}>
        <input type="checkbox" checked={showTools} onChange={(e) => setShowTools(e.target.checked)} />
        Show tool calls
      </label>
      {msgs.map((m, i) => (
        <div key={i} className="turn" style={{ marginTop: 14 }}>
          {m.role === 'user' ? (
            <div style={{ borderLeft: '3px solid var(--ink)', padding: '2px 0 2px 12px' }}>
              <div style={{ fontSize: 12, color: 'var(--faint)', marginBottom: 2 }}>You{m.at ? `, ${stamp(m.at)}` : ''}</div>
              <div style={{ color: 'var(--ink)', whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{m.text}</div>
            </div>
          ) : (
            <div style={{ paddingLeft: 15 }}>
              {m.text && <Prose text={m.text} />}
              {m.tools.length > 0 &&
                (showTools ? (
                  <div style={{ marginTop: 6, display: 'grid', gap: 3 }}>
                    {m.tools.map((t, j) => (
                      <div key={j} className="mono" style={{ display: 'flex', gap: 8, alignItems: 'center', color: 'var(--muted)', minWidth: 0 }}>
                        <Swatch channel={BEAT_CHANNEL[t.beat]} agent={agent} size={8} />
                        <span style={{ color: 'var(--body)' }}>{t.name}</span>
                        <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{t.detail.startsWith('/') ? shortPath(rel(t.detail), 80) : t.detail}</span>
                      </div>
                    ))}
                  </div>
                ) : (
                  <ToolTally tools={m.tools} agent={agent} />
                ))}
            </div>
          )}
        </div>
      ))}
    </div>
  )
}

function ToolTally({ tools, agent }) {
  const by = {}
  for (const t of tools) by[BEAT_CHANNEL[t.beat]] = (by[BEAT_CHANNEL[t.beat]] ?? 0) + 1
  const words = { edit: ['edit', 'edits'], run: ['command', 'commands'], read: ['read', 'reads'], reach: ['web or agent call', 'web and agent calls'], talk: ['other call', 'other calls'] }
  return (
    <div style={{ marginTop: 6, display: 'flex', flexWrap: 'wrap', gap: '2px 12px', fontSize: 12, color: 'var(--faint)' }}>
      {Object.entries(by).map(([ch, n]) => (
        <span key={ch} style={{ display: 'inline-flex', gap: 5, alignItems: 'center' }}>
          <Swatch channel={ch} agent={agent} size={8} /> {plural(n, ...words[ch])}
        </span>
      ))}
    </div>
  )
}

function Empty() {
  return (
    <div style={{ padding: '48px 28px', color: 'var(--muted)', maxWidth: 420 }}>
      <p style={{ margin: 0, color: 'var(--ink)', fontWeight: 500 }}>Pick a session to see what it did.</p>
      <p style={{ marginTop: 8 }}>
        Click a thread on the loom or a row in the list. Use <kbd className="mono">j</kbd> and <kbd className="mono">k</kbd> to move through the list and <kbd className="mono">/</kbd> to search.
      </p>
    </div>
  )
}
