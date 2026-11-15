/** @type {import('tailwindcss').Config} */
// The terminal-ux "midnight" token contract, pointed at this app's theme
// variables (src/index.css), so the library's components wear the theme.
const m = (name) => `var(--m-${name})`
export default {
  content: ['./index.html', './src/**/*.{js,jsx}', './node_modules/@quantumwake/terminal-ux-components/dist/**/*.js'],
  theme: {
    extend: {
      fontFamily: {
        'ibm-plex': ['IBM Plex Sans', 'sans-serif'],
        sans: ['IBM Plex Sans', 'sans-serif'],
        mono: ['IBM Plex Mono', 'monospace'],
      },
      colors: {
        midnight: {
          base: m('base'), surface: m('surface'), elevated: m('elevated'), raised: m('raised'), input: m('input'),
          border: m('border'), 'border-subtle': m('border-subtle'), 'border-glow': m('border-glow'),
          'text-primary': m('text-primary'), 'text-secondary': m('text-secondary'), 'text-body': m('text-body'),
          'text-muted': m('text-muted'), 'text-subdued': m('text-subdued'), 'text-disabled': m('text-disabled'),
          'text-hint': m('text-hint'), 'text-label': m('text-label'),
          accent: m('accent'), 'accent-bright': m('accent-bright'), 'accent-glow': m('accent-glow'), glow: m('accent'),
          danger: m('danger'), 'danger-bright': m('danger'), warning: m('warning'), 'warning-bright': m('warning'),
          success: m('success'), 'success-bright': m('success'), info: m('accent'), 'info-bright': m('accent-bright'),
        },
      },
      boxShadow: { 'midnight-glow': 'none', 'midnight-glow-sm': 'none', 'midnight-glow-lg': 'none' },
    },
  },
  plugins: [],
}
