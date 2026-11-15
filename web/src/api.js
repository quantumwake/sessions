// The server's JSON API. Actions carry x-sessions: 1; the server refuses
// any POST without it, so a page on another site cannot drive it.

async function call(path, init) {
  const res = await fetch(path, init)
  const body = await res.json().catch(() => ({}))
  if (!res.ok) throw new Error(body.error || `${res.status} ${res.statusText}`)
  return body
}

const act = (path) => call(path, { method: 'POST', headers: { 'x-sessions': '1' } })
const k = encodeURIComponent

export const api = {
  sessions: () => call('/api/sessions'),
  session: (key) => call(`/api/sessions/${k(key)}`),
  transcript: (key) => call(`/api/sessions/${k(key)}/transcript`),
  search: (q) => call(`/api/search?q=${k(q)}`),
  resume: (key) => act(`/api/sessions/${k(key)}/resume`),
  summarize: (key) => act(`/api/sessions/${k(key)}/summary`),
}
