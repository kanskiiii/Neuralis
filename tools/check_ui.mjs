// Checks for the parts of the interface that are easy to break without noticing. Usage: node tools/check_ui.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { translate } from '../ui/i18n.mjs'
import { pathBetween } from '../ui/src/lib/path.ts'
import { CONTROLS, FORM, reshape } from '../ui/src/lib/shape.ts'
import { math } from '../ui/src/lib/math.ts'
import { diagram } from '../ui/src/lib/diagram.ts'
import { line, marks, part } from '../ui/src/lib/parts.ts'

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

// Formulas become MathML that is closed correctly; what cannot be read stays visible with its reason.
const closed = (x) => { const open = []; for (const [, end, tag, self] of x.matchAll(/<(\/?)([\w-]+)(?:\s[^<>]*?)?(\/?)>/g)) { if (self) continue; if (!end) open.push(tag); else assert.equal(open.pop(), tag, x) } assert.deepEqual(open, [], x); return x }
for (const t of ['x^2_1', '\\frac{a+b}{\\sqrt[3]{c}}', '\\sum_{i=0}^{n} i^2 = \\int_0^\\infty e^{-x^2}\\,dx', "f''(x) \\le \\hat{y}", '\\left( \\frac12 \\middle| x \\right]', '\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}', '\\begin{cases} x & \\text{if } x > 0 \\\\ 0 & \\text{else} \\end{cases}', '\\begin{aligned} a &= b \\\\ &= c \\end{aligned}', '\\mathbb{R} \\to \\mathcal{L}', '\\lim_{x \\to 0} \\sin x', 'a \\\\ b', '\\underbrace{a+b}_{2}', '\\color{red} x', '\\begin{array}{lr} a & b \\end{array}']) assert.match(closed(math(t, true)), /^<math display="block">/, t)
assert.match(math('\\frac12'), /<mfrac><mn>1<\/mn><mn>2<\/mn><\/mfrac>/); assert.match(math('\\mathbb{R}'), /ℝ/)
for (const t of ['\\nothing_like_this', '\\frac{a', '{x', 'x}', '\\begin{pmatrix} 1', '{'.repeat(500)]) assert.match(math(t), /class="odd" title="[^"]+"/, t)
assert.ok(!math('<img src=x onerror=alert(1)>').includes('<img')); assert.ok(!math('\\text{<b>"</b>}').includes('<b>'))

// Diagrams: every kind is drawn with numbers that make sense, circles and long lines end, and labels cannot carry markup.
const drawing = (t) => { const d = diagram(t); assert.ok(d.svg, `${d.why}: ${t}`); assert.doesNotMatch(d.svg, /NaN|undefined|Infinity/, t); return closed(d.svg) }
for (const t of ['graph TD\nA[Start] --> B{Is it?}\nB -->|Yes| C([Done])\nB -- No --> D[(Data)]\nD -.-> A\nA ==> E((o))', 'flowchart LR; a-->b & c-->d; subgraph one [Group]; b; c; end; one --> z', 'graph TD\nA-->B\nB-->C\nC-->A\nA-->A', 'graph BT\nA:::k --> B\nclassDef k fill:#f00,stroke:#333', 'stateDiagram-v2\n[*] --> Still\nStill --> Moving : go\nMoving --> [*]\nstate Moving {\n[*] --> Fast\n}', 'classDiagram\nAnimal <|-- Duck\nAnimal : +int age\nclass Duck{\n+swim()\n}', 'mindmap\n  root((Idea))\n    One\n      Two\n    Three', 'sequenceDiagram\nautonumber\nactor A\nA->>+B: Hi\nNote over A,B: text\nloop Daily\nB-->>-A: Yes\nend\nB->>B: think', 'pie title Pets\n"Dogs" : 3\n"Cats" : 1', 'graph LR\n' + Array.from({ length: 200 }, (_, i) => `n${i} --> n${(i * 7) % 200}`).join('\n')]) drawing(t)
assert.equal(drawing('graph TD\nA --> B --> C').split('class="nd"').length, 4); assert.ok(!drawing('graph TD\nA["<img src=x onerror=alert(1)>"] --> B').includes('<img'))
assert.equal(drawing('graph TD\nsubgraph one\na --> b\nend\nsubgraph two\nc\nend\none --> two').split('class="nd"').length, 4)
for (const t of ['gantt\ntitle x', '', 'graph TD', 'graph TD\n--> x', 'pie']) assert.ok(diagram(t).why, t)

// The part of a note that a link names.
const note = '---\ntags: [a]\n---\n# Top\nintro ^start\n\n## One *two*\ntext\n\n```\n# no heading\n```\n### Deep\nmore\n## Next\n- a\n- b ^item\n  - under b\n- c\n\n| x |\n| - |\n\n^table\n'
assert.equal(marks(note).map((m) => m.name).join('|'), 'Top|start|One *two*|Deep|Next|item|table'); assert.match(part(note, 'one two'), /^## One[\s\S]*more$/); assert.equal(part(note, '^item'), '- b ^item\n  - under b'); assert.match(part(note, '^table'), /^\| x \|/); assert.equal(part(note, '^start'), 'intro ^start'); assert.equal(part(note, 'none'), ''); assert.equal(line(note, 'Top#Next'), 14)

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
