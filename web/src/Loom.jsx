import { useEffect, useMemo, useRef, useState } from 'react'
import { Sigil } from './Sigil.jsx'
import { agentName, plural, span, stamp, ticks, weave } from './model.js'

// The loom: time runs left to right, one lane per project. Each session
// is a thread from its first to its last activity, in its agent's hue;
// the marks along a thread are the moments a prompt was sent. Sessions
// that ran at the same time in one project sit on separate rows.

const GUTTER = 156
const ROW = 16
const LANE_GAP = 7
const AXIS = 22

function useWidth(ref) {
  const [w, setW] = useState(800)
  useEffect(() => {
    if (!ref.current) return
    const ro = new ResizeObserver(([e]) => setW(e.contentRect.width))
    ro.observe(ref.current)
    return () => ro.disconnect()
  }, [ref])
  return w
}

export function Loom({ sessions, from, to, selected, onSelect, lit, project, onProject }) {
  const box = useRef(null)
  const width = useWidth(box)
  const [tip, setTip] = useState(null)
  const plot = Math.max(120, width - GUTTER - 12)
  const lanes = useMemo(() => weave(sessions, from, to, (to - from) / plot * 6), [sessions, from, to, plot])
  const x = (t) => GUTTER + ((t - from) / (to - from)) * plot

  let y = AXIS
  const placed = lanes.map((lane) => {
    const top = y
    y += lane.rows.length * ROW + LANE_GAP
    return { lane, top }
  })
  const height = Math.max(y + 4, AXIS + 40)
  const now = Date.now()

  if (!lanes.length) {
    return (
      <div ref={box} style={{ padding: '28px 16px', color: 'var(--muted)' }}>
        No sessions in this window. Widen the range to see older work.
      </div>
    )
  }

  return (
    <div ref={box} style={{ position: 'relative' }} onMouseLeave={() => setTip(null)}>
      <svg width={width} height={height} style={{ display: 'block' }} role="img" aria-label="Sessions over time, one lane per project">
        {ticks(from, to, Math.max(3, Math.floor(plot / 90))).filter((t) => now > to || Math.abs(x(t) - x(now)) > 70).map((t) => (
          <g key={t}>
            <line x1={x(t)} x2={x(t)} y1={AXIS - 6} y2={height} stroke="var(--line-soft)" strokeDasharray="2 3" />
            <text x={x(t) + 3} y={12} fontSize="11" fill="var(--faint)">
              {new Date(t).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}
            </text>
          </g>
        ))}
        {now <= to && (
          <g>
            <line x1={x(now)} x2={x(now)} y1={AXIS - 6} y2={height} stroke="var(--ink)" strokeWidth="1" />
            <text x={x(now) - 4} y={12} fontSize="11" fill="var(--ink)" textAnchor="end">now</text>
          </g>
        )}
        {placed.map(({ lane, top }) => {
          const on = project === (lane.cwd ?? '')
          return (
            <g key={lane.cwd ?? ''}>
              <rect
                x={0} y={top - 3} width={width} height={lane.rows.length * ROW + 5}
                fill={on ? 'color-mix(in oklab, var(--ink) 7%, transparent)' : 'transparent'}
              />
              <text
                x={8} y={top + ROW / 2 + 1} dominantBaseline="middle" fontSize="12"
                fill={on ? 'var(--ink)' : 'var(--muted)'} fontWeight={on ? 600 : 400}
                style={{ cursor: 'pointer' }} onClick={() => onProject(on ? null : lane.cwd ?? '')}
              >
                <title>{lane.cwd ?? 'no directory'}</title>
                {lane.name.length > 20 ? lane.name.slice(0, 19) + '…' : lane.name}
              </text>
              {lane.rows.map((row, r) =>
                row.map((s) => (
                  <Thread
                    key={s.key} s={s} y={top + r * ROW} x={x} from={from} to={to}
                    selected={selected === s.key} dim={lit && !lit.has(s.key)}
                    onSelect={onSelect} onTip={setTip}
                  />
                )),
              )}
            </g>
          )
        })}
      </svg>
      {tip && <ThreadTip {...tip} width={width} />}
    </div>
  )
}

function Thread({ s, y, x, from, to, selected, dim, onSelect, onTip }) {
  const [a, b] = span(s)
  const x1 = x(Math.max(a, from))
  const x2 = Math.max(x(Math.min(b, to)), x1 + 10)
  const mid = y + ROW / 2
  const color = `var(--a-${s.agent})`
  const show = (e) => onTip({ s, px: e.nativeEvent.offsetX, py: y + ROW })
  return (
    <g
      opacity={dim ? 0.22 : 1}
      style={{ cursor: 'pointer' }}
      onClick={() => onSelect(s.key)}
      onMouseMove={show}
      tabIndex={0}
      role="button"
      aria-label={`${agentName(s.agent)}: ${s.title}`}
      onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && onSelect(s.key)}
    >
      <rect x={x1} y={y + 1} width={x2 - x1} height={ROW - 2} fill="transparent" />
      <rect
        x={x1} y={mid - 3.5} width={x2 - x1} height={7} rx={3.5}
        fill={`color-mix(in oklab, ${color} 30%, var(--plate))`}
        stroke={selected ? 'var(--ink)' : color} strokeWidth={selected ? 2 : 1}
      />
      {s.moments.map((m, i) =>
        m >= from && m <= to ? <rect key={i} x={x(m) - 0.5} y={mid - 3.5} width={1.4} height={7} fill={color} /> : null,
      )}
      <g transform={`translate(${x1 - 13} ${mid - 6})`}>
        <Sigil agent={s.agent} size={12} />
      </g>
    </g>
  )
}

function ThreadTip({ s, px, py, width }) {
  const left = Math.min(Math.max(px - 140, 8), width - 296)
  return (
    <div
      role="tooltip"
      style={{
        position: 'absolute', left, top: py + 4, width: 288, zIndex: 6, pointerEvents: 'none',
        background: 'var(--raised)', border: '1px solid var(--line)', padding: '9px 11px', fontSize: 12, color: 'var(--body)',
      }}
    >
      <div style={{ display: 'flex', gap: 7, alignItems: 'center', color: 'var(--ink)', fontWeight: 500, fontSize: 13 }}>
        <Sigil agent={s.agent} size={13} /> {s.title}
      </div>
      <div style={{ marginTop: 4, color: 'var(--muted)' }}>
        {agentName(s.agent)}, {s.started ? `${stamp(s.started)} to ` : ''}{stamp(s.updated)}
      </div>
      <div style={{ marginTop: 2, color: 'var(--muted)' }}>
        {plural(s.stats.prompts, 'prompt', 'prompts')}, {plural(s.stats.tool_calls, 'tool call', 'tool calls')}{s.edited ? `, ${plural(s.edited, 'file', 'files')} edited` : ''}
      </div>
    </div>
  )
}
