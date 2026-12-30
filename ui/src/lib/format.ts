import { lang, locale, t as tr } from './i18n'
export const size = (n: number) => { if (!Number.isFinite(n)) return '–'; const u = lang === 'ru' ? ['Б', 'КБ', 'МБ', 'ГБ', 'ТБ'] : ['B', 'KB', 'MB', 'GB', 'TB']; let i = 0; while (n >= 1000 && i < 4) { n /= 1024; i++ } return `${n < 10 && i ? n.toFixed(1) : Math.round(n)} ${u[i]}` }
export const num = (n: number) => (n ?? 0).toLocaleString(lang === 'ru' ? locale : 'en-US')
export const date = (t: number) => (t > 0 ? new Date(t).toLocaleDateString(locale, { day: 'numeric', month: 'short', year: 'numeric' }) : '–')
export const time = (t: number) => new Date(t).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' })
export const when = (t: number) => { const d = (Date.now() - t) / 1000; return d < 60 ? tr('now') : d < 3600 ? `${Math.floor(d / 60)} min ago` : d < 86400 ? `${Math.floor(d / 3600)} h ago` : d < 604800 ? `${Math.floor(d / 86400)} d ago` : date(t) }
export const base = (p: string) => p?.split(/[\\/]/).pop() ?? ''
export const dirOf = (p: string) => p?.replace(/[\\/][^\\/]*$/, '') ?? ''
export const source = (s: string) => (s.startsWith('ai:') ? s.slice(3) : ({ user: 'You', disk: 'Changed on disk', import: 'Import', start: 'Start-up', backup: 'Backup', app: 'Neuralis' } as any)[s] ?? s)
export const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
/** Search snippets mark the match with control characters; this is the only place they become markup. */
export const marked = (s: string) => esc(s ?? '').replace(/\u0001/g, '<mark>').replace(/\u0002/g, '</mark>')
