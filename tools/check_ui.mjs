// Checks for the parts of the interface that are easy to break without noticing. Usage: node tools/check_ui.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { translate } from '../ui/i18n.mjs'
import { pathBetween } from '../ui/src/lib/path.ts'
import { CONTROLS, FORM, reshape } from '../ui/src/lib/shape.ts'

// Shape sliders: at rest they change nothing, at the ends they stay finite, and a flat picture stays flat.
const cloud = () => Float32Array.from({ length: 300 }, (_, i) => Math.sin(i * 12.9898) * 1.4), at = cloud()
reshape(at, 3, FORM, 1, false)
cloud().forEach((v, i) => assert.ok(Math.abs(v - at[i]) < 1e-5))
for (const [key, , lo, hi] of CONTROLS) for (const v of [lo, hi]) for (const flat of [false, true]) {
  const p = cloud().map((x, i) => (flat && i % 3 === 2 ? 0 : x))
  reshape(p, 3, { ...FORM, [key]: v }, 1, flat)
  assert.ok(p.every((x) => Number.isFinite(x) && Math.abs(x) < 20), `${key} ${v}`)
  assert.ok(!flat || p.every((x, i) => i % 3 < 2 || Math.abs(x) < 1e-6), `${key} ${v} leaves the plane`)
}

// The way between two documents is the shortest one, and there may be none.
const way = [[1, 2], [2, 3], [3, 4], [1, 5], [5, 4], [8, 9]].map(([a, b]) => ({ a, b }))
assert.deepEqual(pathBetween(way, 1, 4), [1, 5, 4]); assert.deepEqual(pathBetween(way, 4, 1), [4, 5, 1]); assert.deepEqual(pathBetween(way, 1, 9), []); assert.deepEqual(pathBetween(way, 2, 2), [2])

// Polish and Russian: the same texts in both, and every blank of the English text has its place in the translation.
const [pl, ru] = ['pl', 'ru'].map((l) => JSON.parse(readFileSync(new URL(`../ui/src/lib/${l}.json`, import.meta.url), 'utf8'))), blanks = (s) => s.split('{}').length
for (const part of ['ui', 'core']) {
  assert.deepEqual(Object.keys(pl[part]).sort(), Object.keys(ru[part]).sort())
  for (const d of [pl, ru]) for (const [en, own] of Object.entries(d[part])) { assert.equal(blanks(own), blanks(en), en); assert.ok(own.trim(), en) }
}

// The build step: text and labels are translated; values, keys on the keyboard and the user's own content are not.
const d = { Delete: 'Удалить', '{} files': 'Файлов: {}', files: 'файлов' }, to = (s) => translate(s, 'a.svelte', d)?.code ?? s
assert.match(to('<script>let n = 2</script><b title="Delete">Delete</b>'), /title=\{__t\("Delete"\)\}>\{__t\("Delete"\)\}</)
assert.match(to('<script>let n = 2, s = `${n} files`</script>'), /__t\("\{\} files",\(n\)\)/)
assert.doesNotMatch(to(`<script>let what = 'files', del = (e) => e.key === 'Delete'</script><b>{what}</b>`), /__t\(/)
console.log('ok')
