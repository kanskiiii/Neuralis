// Markdown to safe HTML. Everything passes through DOMPurify: notes, web pages and AI answers are untrusted content.
import DOMPurify from 'dompurify'
import { Marked } from 'marked'
import { fileUrl, openUrl, rpc } from './api'
import { esc } from './format'
import { graph, newNote, open, run, st, toast } from './state.svelte'

const names = { v: -1, m: new Map<string, number>() }
export function resolve(t: string): number | undefined {
  if (names.v !== graph.version) {
    names.v = graph.version
    names.m.clear()
    for (const n of graph.nodes) if (n.id > 0) { const l = n.name.toLowerCase(); names.m.set(l, n.id); if (l.endsWith('.md') || !names.m.has(l.replace(/\.[^.]+$/, ''))) names.m.set(l.replace(/\.[^.]+$/, ''), n.id) }
  }
  const l = decodeURI(t.replace(/%(?![0-9a-f]{2})/gi, '%25')).split('#')[0].trim().toLowerCase().split(/[\\/]/).pop()!
  return names.m.get(l) ?? names.m.get(l.replace(/\.md$/, ''))
}
const marked = new Marked({ gfm: true, breaks: false })
marked.use({
  extensions: [
    { name: 'wiki', level: 'inline', start: (s: string) => s.match(/!?\[\[/)?.index, tokenizer: (s: string) => { const m = /^(!)?\[\[([^\]|\n]+)(?:\|([^\]\n]*))?\]\]/.exec(s); return m ? { type: 'wiki', raw: m[0], embed: !!m[1], target: m[2], label: m[3] } : undefined },
      renderer: (t: any) => { const id = resolve(t.target); return t.embed && id && /\.(png|jpe?g|webp|gif|svg|bmp|avif)$/i.test(t.target) ? `<img src="${fileUrl(id)}" alt="${esc(t.target)}">` : `<a class="wiki${id ? '' : ' missing'}" data-wiki="${esc(t.target)}">${esc(t.label || t.target)}</a>` } },
    { name: 'hash', level: 'inline', start: (s: string) => s.match(/(^|\s)#[\p{L}]/u)?.index, tokenizer: (s: string) => { const m = /^(\s?)#([\p{L}][\p{L}\p{N}_/-]+)/u.exec(s); return m && !/^[0-9a-f]{3,8}$/i.test(m[2]) ? { type: 'hash', raw: m[0], sp: m[1], tag: m[2] } : undefined }, renderer: (t: any) => `${t.sp}<a class="hash" data-tag="${esc(t.tag)}">#${esc(t.tag)}</a>` },
  ],
  renderer: {
    image({ href, text }) { const id = /^(https?:|data:)/.test(href) ? 0 : resolve(href); return id ? `<img src="${fileUrl(id)}" alt="${esc(text)}">` : /^data:image\//.test(href) ? `<img src="${esc(href)}" alt="${esc(text)}">` : `<a href="${esc(href)}">${esc(text || href)}</a>` },
    code({ text, lang }) { return `<pre><code class="language-${esc((lang ?? '').split(/\s/)[0])}">${esc(text)}</code></pre>` },
  },
})
const body = (t: string) => t.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n?/, '')
export const md = (t: string) => DOMPurify.sanitize(marked.parse(body(t)) as string, { ADD_ATTR: ['data-wiki', 'data-tag'], FORBID_TAGS: ['style', 'form', 'iframe', 'object', 'embed'], ALLOWED_URI_REGEXP: /^(?:https?:|mailto:|neuralis:|data:image\/|\/file\/|#|[^a-z]|[a-z+.-]+(?:[^a-z+.\-:]|$))/i })
export const clean = (h: string) => DOMPurify.sanitize(h, { FORBID_TAGS: ['style', 'form', 'iframe'] })

/** Makes links, tags and code blocks in rendered text work. */
export function live(el: HTMLElement) {
  const click = (e: MouseEvent) => {
    const a = (e.target as HTMLElement).closest('a')
    if (!a) return
    e.preventDefault()
    const w = a.dataset.wiki ?? (/^(https?:|mailto:|#)/.test(a.getAttribute('href') ?? '') ? undefined : a.getAttribute('href') ?? undefined)
    if (a.dataset.tag) return void (st.palette = 'search', setTimeout(() => { const i = document.querySelector<HTMLInputElement>('.pal input'); if (i) { i.value = `tag:${a.dataset.tag}`; i.dispatchEvent(new Event('input')) } }, 30))
    if (w) { const id = resolve(w); return void (id ? open(id) : newNote({ title: w.split('#')[0].split('/').pop() })) }
    if (/^https?:/.test(a.href)) void openUrl(a.href)
  }
  el.addEventListener('click', click)
  const mo = new MutationObserver(() => decorate())
  function decorate() {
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
  return { destroy() { el.removeEventListener('click', click); mo.disconnect() } }
}
