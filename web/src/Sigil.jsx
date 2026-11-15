// Each agent's mark: a geometric glyph in the agent's hue. The shape
// carries identity on its own, so nothing depends on colour alone.

const SHAPES = {
  // a spark: four strokes through the centre
  claude: (
    <g strokeWidth="1.7" strokeLinecap="round">
      <path d="M8 2.2v11.6M2.2 8h11.6M3.9 3.9l8.2 8.2M12.1 3.9l-8.2 8.2" />
    </g>
  ),
  // a hexagonal cell
  codex: <path d="M8 1.8l5.4 3.1v6.2L8 14.2l-5.4-3.1V4.9z" fill="none" strokeWidth="1.7" strokeLinejoin="round" />,
  // two cuts
  grok: (
    <g strokeWidth="1.9" strokeLinecap="round">
      <path d="M5.2 13.4L9.6 2.6M9.4 13.4l4.4-10.8" />
    </g>
  ),
  // lift: a rising wedge over a floor line
  agy: (
    <g>
      <path d="M8 2.4l5.2 8.4H2.8z" stroke="none" />
      <path d="M3 13.6h10" strokeWidth="1.6" strokeLinecap="round" />
    </g>
  ),
  // a pointer
  cursor: <path d="M3.4 2.2l9.4 5.6-4.1 1.1-1.9 4.6z" stroke="none" />,
}

export function Sigil({ agent, size = 14, title }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      style={{ color: `var(--a-${agent})`, fill: 'currentColor', stroke: 'currentColor', flex: 'none', display: 'block' }}
    >
      {SHAPES[agent] ?? <circle cx="8" cy="8" r="4" />}
    </svg>
  )
}
