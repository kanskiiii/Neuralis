// Syntax colours from the same parsers the editor uses.
import { LanguageDescription, syntaxHighlighting, HighlightStyle } from '@codemirror/language'
import { languages } from '@codemirror/language-data'
import { highlightCode, tags as t } from '@lezer/highlight'
import { esc } from './format'
export const colors = HighlightStyle.define([
  { tag: [t.keyword, t.operatorKeyword, t.modifier], color: '#c7a1ff' }, { tag: [t.string, t.special(t.string), t.regexp], color: '#9fe0b4' }, { tag: [t.number, t.bool, t.null, t.atom], color: '#ffb58a' }, { tag: [t.comment], color: '#6d7b93', fontStyle: 'italic' },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], color: '#86bfff' }, { tag: [t.typeName, t.className, t.namespace, t.tagName], color: '#7fdcdc' }, { tag: [t.propertyName, t.attributeName, t.definition(t.variableName)], color: '#c9dbff' }, { tag: [t.operator, t.punctuation, t.bracket, t.separator], color: '#93a3bd' },
  { tag: t.heading1, color: '#fff', fontWeight: '680', fontSize: '1.55em' }, { tag: t.heading2, color: '#fff', fontWeight: '660', fontSize: '1.3em' }, { tag: [t.heading3, t.heading], color: '#fff', fontWeight: '640', fontSize: '1.1em' }, { tag: t.strong, fontWeight: '680', color: '#fff' }, { tag: t.emphasis, fontStyle: 'italic' }, { tag: [t.link, t.url], color: 'var(--accent)' }, { tag: t.monospace, fontFamily: 'var(--mono)', color: '#b9d4ff' }, { tag: [t.processingInstruction, t.meta, t.quote], color: '#7888a3' }, { tag: t.invalid, color: '#ff8a8a' },
])
export const highlighting = syntaxHighlighting(colors)
export const describe = (name: string) => LanguageDescription.matchLanguageName(languages, name, true) ?? LanguageDescription.matchFilename(languages, name.includes('.') ? name : `x.${name}`)
export async function highlight(code: string, lang: string): Promise<string | null> {
  const d = describe(lang)
  if (!d || code.length > 200000) return null
  const p = (await d.load()).language.parser
  let out = ''
  highlightCode(code, p.parse(code), colors, (s, c) => (out += c ? `<span class="${c}">${esc(s)}</span>` : esc(s)), () => (out += '\n'))
  // The class rules exist only once an editor has mounted the style, so mount it here as well.
  const { StyleModule } = await import('style-mod')
  if (colors.module) StyleModule.mount(document, colors.module)
  return out
}
