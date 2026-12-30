// The interface is written in English. While building, i18n.mjs turns its text into t('…'), and pl.json and ru.json hold the Polish and Russian.
import pl from './pl.json'
import ru from './ru.json'
const TEXT = { pl, ru }
const saved = () => { try { return localStorage.getItem('lang') } catch { return null } }
/** Read once at the start: text also sits in constants, so a change needs a reload. */
export const lang = (Object.hasOwn(TEXT, saved() ?? '') ? saved() : 'en') as 'en' | keyof typeof TEXT
export const locale = { en: 'en-GB', pl: 'pl-PL', ru: 'ru-RU' }[lang]
document.documentElement.lang = lang
const { ui, core }: Record<'ui' | 'core', Record<string, string>> = lang === 'en' ? { ui: {}, core: {} } : TEXT[lang], rule = new Intl.PluralRules(lang)
/** "[файл|файла|файлов]" becomes the form that belongs to the number, or the last one without a number. */
const forms = (s: string, n?: number) => s.replace(/\[([^\]|]*)\|([^\]|]*)\|([^\]]*)\]/g, (_, one, few, many) => (n === undefined ? many : { one, few }[rule.select(n) as string] ?? many))
const fill = (s: string, a: unknown[]) => { let i = 0; const n = a.map((x) => +String(x).replace(/[\s,]/g, '')).find((x) => !Number.isNaN(x)); return forms(s, n).replace(/\{\}/g, () => String(a[i++] ?? '')) }
export const t = (s: string, ...a: unknown[]) => fill(ui[s] ?? s, a)
/** A number with its noun. */
export const say = (n: number, one: string, many: string) => `${n.toLocaleString(lang === 'en' ? 'en-US' : locale)} ${lang === 'en' ? (n === 1 ? one : many) : forms(ui[many] ?? many, n)}`
let known: [RegExp, string][] | undefined
/** Messages from the core arrive in English, with names and numbers filled in. */
export function told(s: string): string {
  if (lang === 'en' || !s) return s
  if (core[s]) return core[s]
  known ??= Object.entries(core).filter(([k]) => k.includes('{}')).sort((a, b) => b[0].length - a[0].length).map(([k, v]) => [new RegExp('^' + k.split('{}').map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('(.*?)') + '$', 's'), v])
  for (const [k, v] of known) { const m = k.exec(s); if (m) return fill(v, m.slice(1)) }
  const i = s.indexOf(': ')
  return i > 0 && core[s.slice(0, i)] ? `${core[s.slice(0, i)]}: ${told(s.slice(i + 2))}` : s
}
/** Switches the language and starts the interface again. */
export function speak(l: string) {
  try { localStorage.setItem('lang', l) } catch { return }
  if (saved() === l && l !== lang) location.reload()
}
