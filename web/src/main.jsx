import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { ThemeProvider } from '@quantumwake/terminal-ux-components'
import { App } from './App.jsx'
import { tuxTheme } from './themes.js'
import './index.css'

createRoot(document.getElementById('root')).render(
  <StrictMode>
    <ThemeProvider theme={tuxTheme}>
      <App />
    </ThemeProvider>
  </StrictMode>,
)
