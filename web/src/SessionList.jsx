import { useEffect, useRef } from 'react'
import { Sigil } from './Sigil.jsx'
import { Strata } from './Strata.jsx'
import { agentName, ago, plural, projectName } from './model.js'

export function SessionList({ sessions, selected, onSelect, hits, empty }) {
  const list = useRef(null)
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' })
  }, [selected])

  if (!sessions.length) return <p style={{ padding: '20px 16px', color: 'var(--muted)', margin: 0 }}>{empty}</p>

  return (
    <ul ref={list} role="listbox" aria-label="Sessions" style={{ listStyle: 'none', margin: 0, padding: 0 }}>
      {sessions.map((s) => {
        const on = s.key === selected
        const hit = hits?.get(s.key)
        return (
          <li
            key={s.key}
            role="option"
            aria-selected={on}
            tabIndex={-1}
            onClick={() => onSelect(s.key)}
            style={{
              display: 'grid', gridTemplateColumns: '18px minmax(0,1fr) 128px 64px', gap: '0 12px', alignItems: 'center',
              padding: '9px 14px 9px 12px', cursor: 'pointer', borderTop: '1px solid var(--line-soft)',
              background: on ? 'var(--raised)' : 'transparent', boxShadow: on ? 'inset 3px 0 0 var(--ink)' : 'none',
            }}
          >
            <Sigil agent={s.agent} size={14} title={agentName(s.agent)} />
            <div style={{ minWidth: 0 }}>
              <div style={{ color: 'var(--ink)', fontWeight: 500, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                {s.title}
              </div>
              <div style={{ display: 'flex', gap: 10, color: 'var(--faint)', fontSize: 12, whiteSpace: 'nowrap', overflow: 'hidden' }}>
                <span className="mono" style={{ overflow: 'hidden', textOverflow: 'ellipsis' }}>{projectName(s.cwd)}</span>
                <span>{plural(s.stats.prompts, 'prompt', 'prompts')}</span>
                {s.edited > 0 && <span>{s.edited} edited</span>}
              </div>
              {hit?.snippets?.[0] && (
                <div style={{ marginTop: 3, fontSize: 12, color: 'var(--muted)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {hit.snippets[0]}
                </div>
              )}
            </div>
            <div className="plate" style={{ padding: '2px 3px' }}>
              <Strata rhythm={s.rhythm} agent={s.agent} height={16} />
            </div>
            <div style={{ fontSize: 12, color: 'var(--muted)', textAlign: 'right', whiteSpace: 'nowrap' }}>{ago(s.updated)}</div>
          </li>
        )
      })}
    </ul>
  )
}
