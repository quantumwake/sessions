// The palettes live in index.css; this is the list, the choice, and the
// terminal-ux theme object pointed at the same variables.

export const THEMES = [
  { id: 'tidewater', label: 'Tidewater' },
  { id: 'lichen', label: 'Lichen' },
  { id: 'adobe', label: 'Adobe' },
  { id: 'dusk', label: 'Dusk' },
]

const KEY = 'sessions.theme'

export function readTheme() {
  try {
    return localStorage.getItem(KEY) || 'tidewater'
  } catch {
    return 'tidewater'
  }
}

export function writeTheme(id) {
  document.documentElement.dataset.theme = id
  try {
    localStorage.setItem(KEY, id)
  } catch {
    /* private window: the choice lasts for this page only */
  }
}

const field = 'border transition-colors duration-150 focus:outline-none'
export const tuxTheme = {
  font: 'font-sans',
  button: {
    primary: `bg-[var(--accent)] text-[var(--accent-ink)] border-[var(--accent)] hover:bg-[var(--ink)] ${field}`,
    secondary: `bg-[var(--plate)] text-[var(--ink)] border-[var(--line)] hover:border-[var(--ink)] ${field}`,
    ghost: `bg-transparent text-[var(--body)] border-[var(--line)] hover:text-[var(--ink)] hover:border-[var(--ink)] ${field}`,
    danger: `bg-[var(--err)] text-white border-[var(--err)] ${field}`,
    disabled: 'bg-[var(--well)] text-[var(--faint)] border border-[var(--line-soft)] cursor-not-allowed',
  },
  input: {
    primary: `bg-[var(--well)] border-[var(--line)] text-[var(--ink)] placeholder-[var(--faint)] focus:border-[var(--ink)] ${field}`,
    secondary: `bg-[var(--plate)] border-[var(--line)] text-[var(--ink)] placeholder-[var(--faint)] focus:border-[var(--ink)] ${field}`,
    disabled: 'bg-[var(--well)] border-[var(--line-soft)] text-[var(--faint)] cursor-not-allowed',
  },
}
