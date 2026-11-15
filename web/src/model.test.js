import { test } from 'node:test'
import assert from 'node:assert/strict'
import { fold, weave, projectName, tilde, guessHome, duration, shortPath } from './model.js'

test('fold groups beat channels', () => {
  assert.deepEqual(fold([1, 2, 3, 4, 5, 6, 7, 8]), { prompt: 1, talk: 2, read: 3, edit: 4, run: 5, reach: 21 })
})

test('weave puts overlapping sessions of a project on separate rows', () => {
  const s = (id, cwd, a, b) => ({ key: id, cwd, started: new Date(a).toISOString(), updated: new Date(b).toISOString() })
  const lanes = weave([s('a', '/p', 0, 10), s('b', '/p', 5, 15), s('c', '/p', 20, 30), s('d', '/q', 0, 40)], 0, 100)
  assert.equal(lanes[0].name, 'q') // newest activity first
  const p = lanes.find((l) => l.cwd === '/p')
  assert.deepEqual(p.rows.map((r) => r.map((x) => x.key)), [['a', 'c'], ['b']])
})

test('weave drops sessions outside the window', () => {
  const lanes = weave([{ key: 'x', cwd: '/p', updated: new Date(5).toISOString() }], 10, 20)
  assert.equal(lanes.length, 0)
})

test('paths', () => {
  assert.equal(projectName('/a/b/statefs.ai/'), 'statefs.ai')
  assert.equal(tilde('/Users/k/x', '/Users/k'), '~/x')
  assert.equal(guessHome([null, '/Users/k/dev']), '/Users/k')
  assert.equal(duration('2026-01-01T00:00:00Z', '2026-01-01T00:30:00Z'), '30 min')
})

test('shortPath keeps the file name', () => {
  const p = '~/.claude/projects/-Users-k-Development-quantumwake-test/memory/load-session-notes.md'
  const out = shortPath(p, 48)
  assert.ok(out.endsWith('/memory/load-session-notes.md') || out.endsWith('/load-session-notes.md'), out)
  assert.ok(out.length <= 52, out)
  assert.equal(shortPath('a/b.md'), 'a/b.md')
})
