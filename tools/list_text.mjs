// Lists the text of the interface that has no Russian translation yet. Usage: node tools/list_text.mjs
import { readFileSync, readdirSync } from 'node:fs'
import { walk } from '../ui/i18n.mjs'
const root = new URL('../ui/src/', import.meta.url), dict = JSON.parse(readFileSync(new URL('lib/ru.json', root), 'utf8')).ui, seen = new Map()
for (const f of readdirSync(root, { recursive: true }).map((f) => f.replaceAll('\\', '/')).filter((f) => /\.(svelte|ts)$/.test(f) && !/shaders|\.d\.ts|worker|i18n/.test(f)).sort())
  walk(readFileSync(new URL(f, root), 'utf8'), f, (kind, key) => {
    const words = key.replaceAll('{}', '')
    // Text in markup always counts, a string in code only when it reads like a sentence or a label.
    if (/[A-Za-z]{2}/.test(words) && !Object.hasOwn(dict, key) && !seen.has(key) && (kind === 'text' || kind === 'attr' || kind === 'say' || (/^[A-Z{ ]|^[a-z]+ [a-z]+/.test(key) && !/[<>;=_#]|^[A-Z]+$|\b(var|px|rgba?|flex|sans)\b/.test(key)))) seen.set(key, f)
  })
let last = ''
for (const [k, f] of [...seen].sort((a, b) => (a[1] < b[1] ? -1 : a[1] > b[1] ? 1 : 0))) { if (f !== last) console.log(`## ${(last = f)}`); console.log(k) }
