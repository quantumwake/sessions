import { useId, useState } from 'react'
import { CHANNELS, fold } from './model.js'

// The strata band: a session's work in order, left to right. Each column
// is one stretch of the session, stacked by what filled it — edits in the
// agent's hue at the base, then commands, reading, reaching out, and
// talk in ink. A notch above a column marks where a person stepped in.

const FILL = { edit: null, run: 'var(--ch-run)', read: 'var(--ch-read)', reach: 'var(--ch-reach)', talk: 'var(--ch-talk)' }
const NOTCH = 4

export function Strata({ rhythm, agent, height = 18, interactive = false, label }) {
  const pattern = useId().replace(/:/g, '')
  const [hover, setHover] = useState(null)
  const cols = rhythm?.length ?? 0
  if (!cols) return <div style={{ height }} aria-hidden />

  const unit = 4
  const w = cols * unit
  const body = height - NOTCH - 1
  const gap = interactive ? 1 : 0.8
  const folded = rhythm.map(fold)

  const onMove = (e) => {
    const r = e.currentTarget.getBoundingClientRect()
    setHover(Math.min(cols - 1, Math.max(0, Math.floor(((e.clientX - r.left) / r.width) * cols))))
  }

  return (
    <div style={{ position: 'relative' }}>
      <svg
        viewBox={`0 0 ${w} ${height}`}
        preserveAspectRatio="none"
        width="100%"
        height={height}
        role="img"
        aria-label={label ?? 'how the session went, start to end'}
        onMouseMove={interactive ? onMove : undefined}
        onMouseLeave={interactive ? () => setHover(null) : undefined}
        style={{ display: 'block', shapeRendering: 'crispEdges', cursor: interactive ? 'crosshair' : undefined }}
      >
        <defs>
          <pattern id={pattern} width="3" height="3" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <rect width="3" height="3" fill="var(--ch-talk)" />
            <rect width="1.4" height="3" fill="var(--ch-reach)" />
          </pattern>
        </defs>
        {folded.map((c, i) => {
          const total = c.edit + c.run + c.read + c.reach + c.talk
          const x = i * unit
          const out = []
          if (c.prompt) out.push(<rect key="n" x={x} y={0} width={unit - gap} height={NOTCH - 1.5} fill="var(--ink)" />)
          if (!total) return <g key={i}>{out}</g>
          let y = height
          for (const ch of CHANNELS) {
            const v = c[ch.id]
            if (!v) continue
            const h = (v / total) * body
            y -= h
            const fill = ch.id === 'edit' ? `var(--a-${agent})` : ch.id === 'reach' ? `url(#${pattern})` : FILL[ch.id]
            out.push(<rect key={ch.id} x={x} y={y} width={unit - gap} height={h} fill={fill} />)
          }
          if (hover === i) out.push(<rect key="h" x={x - 0.5} y={NOTCH - 0.5} width={unit - gap + 1} height={body + 1} fill="none" stroke="var(--ink)" strokeWidth="1" vectorEffect="non-scaling-stroke" />)
          return <g key={i}>{out}</g>
        })}
      </svg>
      {interactive && hover != null && <StrataTip col={folded[hover]} i={hover} cols={cols} agent={agent} />}
    </div>
  )
}

function StrataTip({ col, i, cols, agent }) {
  const rows = CHANNELS.filter((c) => col[c.id])
  const left = `${((i + 0.5) / cols) * 100}%`
  return (
    <div
      role="tooltip"
      style={{
        position: 'absolute', top: '100%', left, transform: `translateX(${i > cols * 0.7 ? '-100%' : i < cols * 0.3 ? '0' : '-50%'})`,
        marginTop: 6, zIndex: 5, background: 'var(--raised)', border: '1px solid var(--line)', padding: '8px 10px',
        fontSize: 12, whiteSpace: 'nowrap', pointerEvents: 'none', color: 'var(--body)',
      }}
    >
      <div style={{ color: 'var(--ink)', marginBottom: 4 }}>
        {Math.round((i / cols) * 100)}–{Math.round(((i + 1) / cols) * 100)}% through{col.prompt ? ', you stepped in' : ''}
      </div>
      {rows.length === 0 && <div>no tool activity</div>}
      {rows.map((c) => (
        <div key={c.id} style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
          <Swatch channel={c.id} agent={agent} />
          <span style={{ flex: 1 }}>{c.name}</span>
          <span style={{ color: 'var(--ink)', fontVariantNumeric: 'tabular-nums' }}>{col[c.id]}</span>
        </div>
      ))}
    </div>
  )
}

export function Swatch({ channel, agent, size = 10 }) {
  const bg =
    channel === 'edit'
      ? `var(--a-${agent})`
      : channel === 'reach'
        ? 'repeating-linear-gradient(45deg, var(--ch-reach) 0 1.5px, var(--ch-talk) 1.5px 3px)'
        : FILL[channel]
  return <span aria-hidden style={{ width: size, height: size, background: bg, display: 'inline-block', flex: 'none', boxShadow: 'inset 0 0 0 1px var(--line-soft)' }} />
}

export function StrataLegend({ agent }) {
  return (
    <div style={{ display: 'flex', flexWrap: 'wrap', gap: '4px 14px', fontSize: 12, color: 'var(--muted)' }}>
      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
        <span aria-hidden style={{ width: 10, height: 3, background: 'var(--ink)', display: 'inline-block' }} />
        Your prompts
      </span>
      {CHANNELS.map((c) => (
        <span key={c.id} style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
          <Swatch channel={c.id} agent={agent} />
          {c.name}
        </span>
      ))}
    </div>
  )
}
