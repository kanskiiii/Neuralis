// Swaps the English text of the interface for a lookup in src/lib/ru.json while building. The source stays plain English,
// and only text written in the source is touched, never names or content that belong to the user.
import MagicString from 'magic-string'
import { readFileSync } from 'node:fs'
import { parse } from 'svelte/compiler'
import ts from 'typescript'
const ATTR = /^(title|placeholder|label|aria-label|alt|hint|text|about|name|empty)$/
const tidy = (s) => s.replace(/\s+/g, ' ').trim()
/** Calls `hit(kind, key, node, parent)` for every piece of text: 'text', 'attr', 'string' or 'template'. */
export function walk(code, file, hit) {
  if (file.endsWith('.ts')) {
    const visit = (n, parent) => {
      const at = { start: n.getStart?.(src), end: n.end }
      if (ts.isImportDeclaration(n) || ts.isTypeNode(n) || ts.isInterfaceDeclaration(n) || ts.isTypeAliasDeclaration(n)) return
      if (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) { if (!(parent && parent.name === n)) hit('string', n.text, at) }
      else if (ts.isTemplateExpression(n)) hit('template', [n.head, ...n.templateSpans.map((s) => s.literal)].map((x) => x.text).join('{}'), { ...at, parts: n.templateSpans.map((s) => [s.expression.getStart(src), s.expression.end]) })
      ts.forEachChild(n, (c) => visit(c, n))
    }
    const src = ts.createSourceFile(file, code, ts.ScriptTarget.Latest, true)
    visit(src)
    return
  }
  const visit = (n, parent, key, attr) => {
    if (!n || typeof n !== 'object') return
    if (Array.isArray(n)) { n.forEach((x) => visit(x, parent, key, attr)); return }
    if (/^(ImportDeclaration|StyleSheet|Style|Comment)$/.test(n.type) || /^TS(Type|Interface|Literal|Union|Array|Tuple)/.test(n.type ?? '')) return
    if (n.type === 'Text') { if (parent?.type !== 'Attribute') hit('text', tidy(n.raw ?? n.data), n); else if (ATTR.test(attr)) hit('attr', tidy(n.data), n, parent) ; return }
    if (n.type === 'Literal' && typeof n.value === 'string') {
      const other = parent?.type === 'BinaryExpression' && (key === 'left' ? parent.right : parent.left)
      if (!(parent?.type === 'Property' && key === 'key') && other?.property?.name !== 'key') hit(parent?.callee?.name === 'say' ? 'say' : 'string', n.value, n)
      return
    }
    if (n.type === 'TemplateLiteral') hit(n.expressions.length ? 'template' : 'string', n.quasis.map((q) => q.value.cooked).join('{}'), { start: n.start, end: n.end, parts: n.expressions.map((e) => [e.start, e.end]) })
    for (const k in n) if (k !== 'metadata' && k !== 'loc' && k !== 'parent') visit(n[k], n.type ? n : parent, k, n.type === 'Attribute' ? n.name : attr)
  }
  const ast = parse(code, { modern: true })
  visit(ast.fragment); visit(ast.instance?.content); visit(ast.module?.content)
}
const HELPER = "import { t as __t } from '/src/lib/i18n.ts';"
export function translate(code, file, dict) {
  const s = new MagicString(code), q = JSON.stringify
  let n = 0
  walk(code, file, (kind, key, at, parent) => {
    // A single lower-case word in code is a value, not text.
    if (kind === 'say' || !Object.hasOwn(dict, key) || (kind === 'string' && /^[a-z:-]+$/.test(key))) return
    n++
    if (kind === 'text' || (kind === 'attr' && Array.isArray(parent.value) && parent.value.length > 1)) { const raw = code.slice(at.start, at.end); s.overwrite(at.start + raw.search(/\S/), at.end - (raw.length - raw.trimEnd().length), `{__t(${q(key)})}`) }
    else if (kind === 'attr') { const c = code.slice(parent.start, parent.end).indexOf('='); s.overwrite(parent.start + c + 1, parent.end, `{__t(${q(key)})}`) }
    else if (kind === 'string') s.overwrite(at.start, at.end, `__t(${q(key)})`)
    else { let from = at.start; at.parts.forEach(([a, b], i) => { s.overwrite(from, a, i ? '),(' : `__t(${q(key)},(`); from = b }); s.overwrite(from, at.end, '))') }
  })
  if (!n) return
  const m = file.endsWith('.ts') ? { index: 0, 0: '' } : /<script(?![^>]*\bmodule\b)[^>]*>/.exec(code)
  if (m) s.appendLeft(m.index + m[0].length, HELPER)
  else s.prepend(`<script>${HELPER}</script>\n`)
  return { code: s.toString(), map: s.generateMap({ hires: true }) }
}
const dict = () => JSON.parse(readFileSync(new URL('./src/lib/ru.json', import.meta.url), 'utf8')).ui
export const i18nMarkup = { name: 'i18n', markup: ({ content, filename }) => (/[\\/]src[\\/]/.test(filename) ? translate(content, filename, dict()) : undefined) }
export const i18n = { name: 'i18n', enforce: 'pre', transform: (code, id) => (/[\\/]src[\\/].*\.ts$/.test(id) && !/i18n\.ts$|\.worker|shaders/.test(id) ? translate(code, id, dict()) : undefined) }
