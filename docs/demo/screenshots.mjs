// Takes the README screenshots from a running `sessions serve`, in
// headless Chrome at 2x, through the DevTools protocol. No dependencies.
//
//   node docs/demo/screenshots.mjs http://127.0.0.1:7799 docs/screenshots

import { spawn } from 'node:child_process'
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const [url = 'http://127.0.0.1:7744', out = 'docs/screenshots'] = process.argv.slice(2)
const CHROME = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
const PORT = 9333
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

const profile = mkdtempSync(join(tmpdir(), 'sessions-shots-'))
const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${PORT}`, `--user-data-dir=${profile}`, '--hide-scrollbars', 'about:blank'], { stdio: 'ignore' })

try {
  let target
  for (let i = 0; i < 50 && !target; i++) {
    await sleep(100)
    target = await fetch(`http://127.0.0.1:${PORT}/json/list`).then((r) => r.json()).then((ts) => ts.find((t) => t.type === 'page')).catch(() => null)
  }
  const ws = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((r) => ws.addEventListener('open', r))
  let seq = 0
  const pending = new Map()
  ws.addEventListener('message', (e) => {
    const m = JSON.parse(e.data)
    if (pending.has(m.id)) pending.get(m.id)(m)
  })
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = ++seq
      pending.set(id, (m) => (m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)))
      ws.send(JSON.stringify({ id, method, params }))
    })
  const js = async (expr) => (await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true })).result.value

  // Clicks the innermost element whose text is exactly `text`.
  const click = async (text, scope = 'document') => {
    const ok = await js(`(() => {
      const els = [...${scope}.querySelectorAll('*')].filter((e) => e.textContent.trim() === ${JSON.stringify(text)})
      const el = els.find((e) => ![...e.children].some((c) => c.textContent.trim() === ${JSON.stringify(text)}))
      el?.click()
      return !!el
    })()`)
    if (!ok) throw new Error(`nothing to click: ${text}`)
    await sleep(400)
  }
  const type = async (text) => {
    await js(`(() => {
      const el = document.querySelector('input')
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(el, ${JSON.stringify(text)})
      el.dispatchEvent(new Event('input', { bubbles: true }))
    })()`)
    await sleep(900)
  }
  const shoot = async (name) => {
    // Clicking a row scrolls it into view; every pane starts at the top.
    await js(`document.activeElement?.blur(); document.querySelectorAll('*').forEach((e) => (e.scrollTop = 0))`)
    await sleep(300)
    const { data } = await send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(join(out, name), Buffer.from(data, 'base64'))
    console.log(join(out, name))
  }

  await send('Emulation.setDeviceMetricsOverride', { width: 1440, height: 900, deviceScaleFactor: 2, mobile: false })
  await send('Page.navigate', { url })
  await sleep(2000)

  await click('Tidewater')
  await click('90 days')
  await click('Add OFX import for bank statements')
  await shoot('overview.png')

  await click('Lichen')
  await click('Assets')
  await shoot('assets.png')

  await click('Dusk')
  await type('token')
  await click('Add rate limiting middleware')
  await click('Conversation')
  await shoot('search.png')

  await click('Tidewater')
  ws.close()
} finally {
  chrome.kill()
  await sleep(300)
  rmSync(profile, { recursive: true, force: true })
}
