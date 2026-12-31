// Markdown to safe HTML. Everything passes through DOMPurify: notes, web pages and AI answers are untrusted content.
import DOMPurify from 'dompurify'
import { Marked } from 'marked'
import { fileUrl, openUrl, rpc } from './api'
import { diagram } from './diagram'
import { esc } from './format'
import { told } from './i18n'
import { math } from './math'
import { norm, part } from './parts'
import { graph, newNote, open, run, st, toast } from './state.svelte'

const names = { v: -1, m: new Map<string, number>() }
export function resolve(t: string): number | undefined {
  if (names.v !== graph.version) {
    names.v = graph.version
    names.m.clear()
    for (const n of graph.nodes) if (n.id > 0) { const l = n.name.toLowerCase(); names.m.set(l, n.id); if (l.endsWith('.md') || !names.m.has(l.replace(/\.[^.]+$/, ''))) names.m.set(l.replace(/\.[^.]+$/, ''), n.id) }
    for (const n of graph.nodes) for (const a of n.alias) if (!names.m.has(a.toLowerCase())) names.m.set(a.toLowerCase(), n.id)
  }
  const l = decodeURI(t.replace(/%(?![0-9a-f]{2})/gi, '%25')).split('#')[0].trim().toLowerCase().split(/[\\/]/).pop()!
  return names.m.get(l) ?? names.m.get(l.replace(/\.md$/, ''))
}
const marked = new Marked({ gfm: true, breaks: false })
/** What was drawn stays drawn: while you type, only the formula or diagram you change is made again. */
const memo = (f: (s: string) => string) => { const m = new Map<string, string>(); return (s: string) => { let v = m.get(s); if (v === undefined) { if (m.size > 400) m.clear(); m.set(s, (v = f(s))) } return v } }
const inline = memo((s) => math(s)), display = memo((s) => math(s, true))
const drawn = memo((s) => { const d = diagram(s); return 'svg' in d ? `<div class="diagram">${d.svg}</div>` : `<div class="diagram odd"><p>${esc(told(d.why))}</p><pre><code>${esc(s)}</code></pre></div>` })

const CALLOUT: Record<string, [string, string]> = {
  note: ['Note', 'M4 20l1-4L16 5l3 3L8 19z'], abstract: ['Summary', 'M7 4h10v16H7zM10 9h4M10 13h4'], info: ['Info', 'M12 3a9 9 0 1 0 .01 0zM12 11v5M12 8v.01'], todo: ['To do', 'M12 3a9 9 0 1 0 .01 0zM8.5 12l2.5 2.5 4.5-5'], tip: ['Tip', 'M12 3c1 4 5 5 5 10a5 5 0 0 1-10 0c0-2 1-3 2-4 .5 1.500 1.500 2 2 2 .5-3-.5-5 1-8z'],
  success: ['Success', 'M5 12.500l4.500 4.500L19 7'], question: ['Question', 'M12 3a9 9 0 1 0 .01 0zM9.500 9.500a2.500 2.500 0 1 1 3.500 2.300c-.7.300-1 .8-1 1.500M12 16.500v.01'], warning: ['Warning', 'M12 4l9 16H3zM12 10v4M12 17v.01'], failure: ['Failure', 'M6 6l12 12M18 6L6 18'], danger: ['Danger', 'M13 3L5 14h6l-1 7 8-11h-6z'],
  bug: ['Bug', 'M8 9h8v6a4 4 0 0 1-8 0zM9 9a3 3 0 0 1 6 0M4 12h4M16 12h4M5 18l3-2M19 18l-3-2M5 7l3 2M19 7l-3 2'], example: ['Example', 'M8 6h12M8 12h12M8 18h12M4 6v.01M4 12v.01M4 18v.01'], quote: ['Quote', 'M9 7H5v5h4v-2c0 3-1 4-3 5M18 7h-4v5h4v-2c0 3-1 4-3 5'],
}
const SAME: Record<string, string> = { summary: 'abstract', tldr: 'abstract', hint: 'tip', important: 'tip', check: 'success', done: 'success', help: 'question', faq: 'question', caution: 'warning', attention: 'warning', fail: 'failure', missing: 'failure', error: 'danger', cite: 'quote' }
export const CALLOUTS = Object.keys(CALLOUT)

/** The footnotes of the text that is being made: their contents, and the order they are mentioned in. */
let notes = { n: '', text: new Map<string, any[]>(), order: [] as string[] }
const ref = (k: string) => { let i = notes.order.indexOf(k); const first = i < 0; if (first) i = notes.order.push(k) - 1; return `<sup class="fn"${first ? ` id="fr${notes.n}-${i + 1}"` : ''}><a href="#fn${notes.n}-${i + 1}">${i + 1}</a></sup>` }
const MEDIA = /\.(?:(png|jpe?g|webp|gif|svg|bmp|avif)|(mp3|wav|ogg|flac|m4a)|(mp4|webm|mov))$/i
marked.use({
  extensions: [
    { name: 'wiki', level: 'inline', start: (s: string) => s.match(/!?\[\[/)?.index, tokenizer: (s: string) => { const m = /^(!)?\[\[([^\]|\n]+)(?:\|([^\]\n]*))?\]\]/.exec(s); return m ? { type: 'wiki', raw: m[0], embed: !!m[1], target: m[2], label: m[3] } : undefined },
      renderer: (t: any) => {
        const own = t.target.startsWith('#'), id = own || resolve(t.target), media = MEDIA.exec(t.target), src = id && !own ? fileUrl(id as number) : ''
        if (t.embed && media && src) return media[1] ? `<img src="${src}" alt="${esc(t.target)}"${/^\d+(x\d+)?$/.test(t.label ?? '') ? ` width="${parseInt(t.label)}"` : ''}>` : media[2] ? `<audio controls src="${src}"></audio>` : `<video controls src="${src}"></video>`
        if (t.embed && id) return `<span class="embed" data-embed="${esc(t.target)}"></span>`
        return `<a class="${id ? 'wiki' : 'wiki missing'}" data-wiki="${esc(t.target)}">${esc(t.label || t.target.replace(/^#\^?/, '').replace(/#\^?/g, ' › '))}</a>`
      } },
    { name: 'hash', level: 'inline', start: (s: string) => s.match(/(^|\s)#[\p{L}]/u)?.index, tokenizer: (s: string) => { const m = /^(\s?)#([\p{L}][\p{L}\p{N}_/-]+)/u.exec(s); return m && !/^[0-9a-f]{3,8}$/i.test(m[2]) ? { type: 'hash', raw: m[0], sp: m[1], tag: m[2] } : undefined }, renderer: (t: any) => `${t.sp}<a class="hash" data-tag="${esc(t.tag)}">#${esc(t.tag)}</a>` },
    // > [!tip]- Title: a coloured box, which opens and closes when a + or - follows.
    { name: 'callout', level: 'block', start: (s: string) => s.match(/^ {0,3}> ?\[!/m)?.index,
      tokenizer(s: string) {
        const m = /^ {0,3}> ?\[!([\w-]+)(?:\|[^\]]*)?\]([+-]?)[ \t]*([^\n]*)(?:\n|$)((?: {0,3}>[^\n]*(?:\n|$))*)/.exec(s)
        if (!m) return
        const t = { type: 'callout', raw: m[0], kind: m[1].toLowerCase(), fold: m[2], title: this.lexer.inlineTokens(m[3].trim()), tokens: [] as any[] }
        this.lexer.blockTokens(m[4].replace(/^ {0,3}> ?/gm, ''), t.tokens)
        return t
      },
      renderer(t: any) {
        const k = SAME[t.kind] ?? t.kind, [name, icon] = CALLOUT[k] ?? [t.kind[0].toUpperCase() + t.kind.slice(1), CALLOUT.note[1]], tag = t.fold ? 'details' : 'div', head = t.fold ? 'summary' : 'div'
        return `<${tag} class="callout" data-kind="${esc(k)}"${t.fold === '+' ? ' open' : ''}><${head} class="ct"><svg viewBox="0 0 24 24"><path d="${icon}"></path></svg><span>${t.title.length ? this.parser.parseInline(t.title) : esc(name)}</span></${head}>${t.tokens.length ? `<div class="cb">${this.parser.parse(t.tokens)}</div>` : ''}</${tag}>`
      } },
    { name: 'mathblock', level: 'block', start: (s: string) => s.match(/^ {0,3}\$\$/m)?.index, tokenizer: (s: string) => { const m = /^ {0,3}\$\$([^$]+?)\$\$[ \t]*(?:\n|$)/.exec(s); return m ? { type: 'mathblock', raw: m[0], tex: m[1].trim() } : undefined }, renderer: (t: any) => `<div class="mb">${display(t.tex)}</div>` },
    // $x$ is a formula, "$5 and $10" is money: no space inside the signs and no digit after them.
    { name: 'math', level: 'inline', start: (s: string) => (s.indexOf('$') + 1 || undefined)! - 1 || (s[0] === '$' ? 0 : undefined), tokenizer: (s: string) => { const m = /^\$\$([^$\n]+?)\$\$/.exec(s) ?? /^\$(?![\s$])((?:\\[^\n]|[^$\\\n])*?(?:\\[^\n]|[^$\\\s]))\$(?!\d)/.exec(s); return m ? { type: 'math', raw: m[0], tex: m[1], big: m[0][1] === '$' } : undefined }, renderer: (t: any) => (t.big ? display : inline)(t.tex) },
    { name: 'notetext', level: 'block', start: (s: string) => s.match(/^\[\^[^\]\s]+\]:/m)?.index, tokenizer(s: string) { const m = /^\[\^([^\]\s]+)\]:[ \t]*([^\n]*(?:\n(?:(?: {2,}|\t)[^\n]+|[ \t]*(?=\n+(?: {2,}|\t)\S)))*)(?:\n+|$)/.exec(s); if (!m) return; const tokens: any[] = []; this.lexer.blockTokens(m[2].replace(/^(?: {2,4}|\t)/gm, ''), tokens); notes.text.set(m[1].toLowerCase(), tokens); return { type: 'notetext', raw: m[0] } }, renderer: () => '' },
    { name: 'noteref', level: 'inline', start: (s: string) => s.match(/\[\^|\^\[/)?.index,
      tokenizer(s: string) { const m = /^\[\^([^\]\s]+)\]/.exec(s); if (m) return { type: 'noteref', raw: m[0], key: m[1].toLowerCase() }; const own = /^\^\[((?:[^[\]\n]|\[[^\]\n]*\])+)\]/.exec(s); if (!own) return; const key = ` ${notes.text.size}`; notes.text.set(key, [{ type: 'paragraph', raw: own[1], text: own[1], tokens: this.lexer.inlineTokens(own[1]) }]); return { type: 'noteref', raw: own[0], key } },
      renderer: (t: any) => (notes.text.has(t.key) ? ref(t.key) : esc(t.raw)) },
    // text ^name marks a block that links can lead to.
    { name: 'anchor', level: 'inline', start: (s: string) => s.match(/(?:^| )\^[\w-]+[ \t]*(?:\n|$)/)?.index, tokenizer: (s: string) => { const m = /^ ?\^([A-Za-z0-9-]+)[ \t]*(?=\n|$)/.exec(s); return m ? { type: 'anchor', raw: m[0], id: m[1] } : undefined }, renderer: (t: any) => `<span class="anchor" data-b="${t.id.toLowerCase()}"></span>` },
  ],
  renderer: {
    heading({ tokens, depth, text }) { return `<h${depth} data-h="${esc(norm(text)).replace(/"/g, '&quot;')}">${this.parser.parseInline(tokens)}</h${depth}>` },
    image({ href, text }) { const id = /^(https?:|data:)/.test(href) ? 0 : resolve(href); return id ? `<img src="${fileUrl(id)}" alt="${esc(text)}">` : /^data:image\//.test(href) ? `<img src="${esc(href)}" alt="${esc(text)}">` : `<a href="${esc(href)}">${esc(text || href)}</a>` },
    checkbox: ({ checked }) => `<input type="checkbox"${checked ? ' checked' : ''}> `,
    code({ text, lang }) { const l = (lang ?? '').split(/\s/)[0]; return l === 'mermaid' ? drawn(text) : `<pre><code class="language-${esc(l)}">${esc(text)}</code></pre>` },
  },
})
const body = (t: string) => t.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n?/, '')
function html(t: string) {
  // The same text always gives the same page, so nothing on it is replaced (and closed again) without a reason.
  let n = 7
  for (let i = 0; i < t.length; i++) n = (n * 31 + t.charCodeAt(i)) | 0
  notes = { n: (n >>> 0).toString(36), text: new Map(), order: [] }
  let out = marked.parse(body(t)) as string
  if (notes.order.length) {
    // A footnote can mention another one, which then joins the end of the list.
    let list = ''
    for (let i = 0; i < notes.order.length; i++) list += `<li id="fn${notes.n}-${i + 1}">${marked.parser(notes.text.get(notes.order[i])!).replace(/(<\/p>\s*)?$/, (m) => ` <a class="up" href="#fr${notes.n}-${i + 1}">↩</a>${m}`)}</li>`
    out += `<section class="fns"><ol>${list}</ol></section>`
  }
  return out
}
export const md = (t: string) => DOMPurify.sanitize(html(t), { ADD_ATTR: ['data-wiki', 'data-tag', 'dominant-baseline'], FORBID_TAGS: ['style', 'form', 'iframe', 'object', 'embed'], ALLOWED_URI_REGEXP: /^(?:https?:|mailto:|neuralis:|data:image\/|\/file\/|#|[^a-z]|[a-z+.-]+(?:[^a-z+.\-:]|$))/i })
export const clean = (h: string) => DOMPurify.sanitize(h, { FORBID_TAGS: ['style', 'form', 'iframe'] })

/** Scrolls to the heading or block a link names, and lets it light up for a moment. */
export function show(root: HTMLElement, at: string) {
  const own = (q: string) => [...root.querySelectorAll<HTMLElement>(q)].filter((e) => !e.closest('.embed') || root.closest('.embed')), k = at.split('#').pop()!
  const e = k[0] === '^' ? own(`[data-b="${CSS.escape(k.slice(1).toLowerCase())}"]`)[0] : own('[data-h]').find((h) => h.dataset.h === norm(k))
  return !!e && (light(e), true)
}
function light(e: HTMLElement) {
  for (let p = e.parentElement; p; p = p.parentElement) if (p instanceof HTMLDetailsElement) p.open = true
  let b: HTMLElement = e.closest<HTMLElement>('p, li, h1, h2, h3, h4, h5, h6, td, .callout') ?? e
  if (e.classList.contains('anchor') && b.textContent!.trim() === '' && b.previousElementSibling) b = b.previousElementSibling as HTMLElement // the name stands below a table or a quote
  b.scrollIntoView({ block: 'start', behavior: document.documentElement.dataset.still === 'true' ? 'auto' : 'smooth' })
  b.animate([{ background: 'color-mix(in srgb, var(--accent) 30%, transparent)' }, { background: 'transparent' }], 1600)
}

const texts = new Map<number, { m: number; t: string }>()
/** Puts the contents of another note, or of one part of it, where ![[…]] stands. */
async function embed(s: HTMLElement) {
  const t = s.dataset.embed!, [name, at] = [t.split('#')[0], t.slice(t.split('#')[0].length + 1)], up = s.parentElement?.closest<HTMLElement>('[data-from]'), id = name ? resolve(name) : +(up?.dataset.from ?? st.tab), n = id ? graph.get(id) : undefined
  const link = `<a class="wiki" data-wiki="${esc(t).replace(/"/g, '&quot;')}">${esc(at ? `${name} › ${at.replace(/^\^/, '')}` : name)}</a>`, key = `${id}#${norm(at)}`
  let deep = 0, loop = !at && (!name || (!up && id === st.tab)) // a note does not show itself again
  for (let p = s.parentElement?.closest<HTMLElement>('.embed'); p; p = p.parentElement?.closest<HTMLElement>('.embed')) { deep++; loop ||= p.dataset.key === key }
  s.dataset.key = key
  if (!id || !n || loop || deep > 3 || !/\.(md|markdown|mdx|txt)$/i.test(n.name)) return void (s.innerHTML = DOMPurify.sanitize(link))
  let c = texts.get(id)
  if (c?.m !== n.modified) {
    const r = await rpc('file.read', { id }).catch(() => null)
    if (texts.size > 200) texts.clear()
    texts.set(id, (c = { m: n.modified, t: r?.text ?? '' }))
  }
  s.dataset.from = String(id)
  s.dataset.m = String(n.modified)
  s.innerHTML = `<span class="et">${DOMPurify.sanitize(link)}</span>${md(at ? part(c!.t, at) : c!.t)}`
  s.querySelectorAll<HTMLInputElement>('input').forEach((i) => (i.disabled = true)) // they belong to the other note
}

/** Makes links, tags and code blocks in rendered text work. */
export function live(el: HTMLElement) {
  const click = (e: MouseEvent) => {
    const a = (e.target as HTMLElement).closest('a')
    if (!a) return
    e.preventDefault()
    const href = a.getAttribute('href') ?? ''
    if (href[0] === '#') { const to = el.querySelector<HTMLElement>(`#${CSS.escape(href.slice(1))}`); return void (to ? light(to) : show(el, decodeURI(href.slice(1)).replace(/-/g, ' '))) }
    const w = a.dataset.wiki ?? (/^(https?:|mailto:|#)/.test(a.getAttribute('href') ?? '') ? undefined : a.getAttribute('href') ?? undefined)
    if (a.dataset.tag) return void (st.palette = 'search', setTimeout(() => { const i = document.querySelector<HTMLInputElement>('.pal input'); if (i) { i.value = `tag:${a.dataset.tag}`; i.dispatchEvent(new Event('input')) } }, 30))
    if (w) {
      const at = w.includes('#') ? w.slice(w.indexOf('#') + 1) : '', id = w[0] === '#' ? +(a.closest<HTMLElement>('[data-from]')?.dataset.from ?? st.tab) : resolve(w)
      return void (id ? open(id, undefined, at) : newNote({ title: w.split('#')[0].split('/').pop() }))
    }
    if (/^https?:/.test(a.href)) void openUrl(a.href)
  }
  el.addEventListener('click', click)
  // Boxes that were opened or closed stay that way while the text around them is edited.
  const folds = new Map<string, boolean>(), name = (d: Element) => d.querySelector('summary')?.textContent ?? ''
  const fold = (e: Event) => { const d = e.target as HTMLDetailsElement; if (d.dataset.ok) folds.set(name(d), d.open) }
  el.addEventListener('toggle', fold, true)
  const mo = new MutationObserver(() => decorate())
  function decorate() {
    el.querySelectorAll<HTMLDetailsElement>('details:not([data-ok])').forEach((d) => { d.dataset.ok = '1'; d.open = folds.get(name(d)) ?? d.open })
    el.querySelectorAll<HTMLElement>('[data-embed]:not([data-ok])').forEach((s) => { if (s.closest('[data-streaming]')) return; s.dataset.ok = '1'; void embed(s) })
    el.querySelectorAll<HTMLElement>('pre:not([data-ok])').forEach((p) => {
      const c = p.querySelector('code')
      if (!c || p.closest('[data-streaming]')) return
      p.dataset.ok = '1'
      const b = document.createElement('button')
      b.className = 'btn sm copy'
      b.textContent = 'Copy'
      b.onclick = () => { void navigator.clipboard.writeText(c.textContent ?? ''); b.textContent = 'Copied'; setTimeout(() => (b.textContent = 'Copy'), 1200) }
      p.append(b)
      const lang = /language-(\S+)/.exec(c.className)?.[1]
      if (lang) void import('./highlight').then((h) => h.highlight(c.textContent ?? '', lang)).then((html) => html && (c.innerHTML = html))
    })
  }
  mo.observe(el, { childList: true, subtree: true })
  decorate()
  // A note that is shown inside another one follows its changes.
  const off = graph.changed(() => el.querySelectorAll<HTMLElement>('[data-from]').forEach((s) => { if (graph.get(+s.dataset.from!)?.modified !== +s.dataset.m!) void embed(s) }))
  return { destroy() { el.removeEventListener('click', click); el.removeEventListener('toggle', fold, true); mo.disconnect(); off() } }
}
