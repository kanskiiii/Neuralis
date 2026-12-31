<script lang="ts">
  import { onMount } from 'svelte'
  import { EditorState, Compartment } from '@codemirror/state'
  import { EditorView, keymap, drawSelection, highlightActiveLine, lineNumbers, placeholder } from '@codemirror/view'
  import { defaultKeymap, history, historyKeymap, indentWithTab, undo, redo } from '@codemirror/commands'
  import { bracketMatching, indentOnInput, foldGutter } from '@codemirror/language'
  import { markdown, markdownLanguage } from '@codemirror/lang-markdown'
  import { yamlFrontmatter } from '@codemirror/lang-yaml'
  import { languages } from '@codemirror/language-data'
  import { search, searchKeymap, highlightSelectionMatches } from '@codemirror/search'
  import { autocompletion, closeBrackets, type CompletionContext } from '@codemirror/autocomplete'
  import { describe, highlighting } from '../lib/highlight'
  import { rpc } from '../lib/api'
  import { resolve } from '../lib/md'
  import { marks, plain } from '../lib/parts'
  import { graph, st, run } from '../lib/state.svelte'
  let { text = '', name = 'x.md', readonly = false, change, save }: { text?: string; name?: string; readonly?: boolean; change: (t: string) => void; save?: () => void } = $props()
  let el: HTMLDivElement
  let v: EditorView
  const isMd = /\.(md|markdown|mdx)$/i.test(name)
  const put = (l: string) => (w: EditorView, _: any, a: number, b: number) => { const more = w.state.sliceDoc(b, b + 2) === ']]'; w.dispatch({ changes: { from: a, to: b, insert: l + (more ? '' : ']]') }, selection: { anchor: a + l.length + 2 } }) }
  async function links(c: CompletionContext) {
    const m = c.matchBefore(/\[\[[^\]\n]*/), h = /^\[\[([^#|]*)#[^|]*$/.exec(m?.text ?? '')
    if (m && h) {
      const id = h[1] ? resolve(h[1]) : 0, t: string = h[1] ? (id && (await rpc('file.read', { id }).catch(() => null))?.text) || '' : c.state.doc.toString()
      return { from: m.from + h[1].length + 3, options: marks(t).map((x) => ({ label: x.depth ? plain(x.name) : `^${x.name}`, detail: '#'.repeat(x.depth), type: 'text' })).map((o) => ({ ...o, apply: put(o.label) })), validFor: /^[^\]\n|]*$/ }
    }
    if (m) return { from: m.from + 2, options: graph.nodes.filter((n) => n.id > 0).slice(0, 20000).flatMap((n) => { const l = n.name.replace(/\.md$/i, ''); return [{ label: l, type: 'text', apply: put(l) }, ...n.alias.map((a) => ({ label: a, detail: l, type: 'text', apply: put(`${l}|${a}`) }))] }), validFor: /^[^\]\n#]*$/ }
    const t = c.matchBefore(/(?:^|\s)#[\p{L}\p{N}_/-]*/u)
    if (t && t.text.trim().length > 1) return { from: t.from + t.text.indexOf('#') + 1, options: st.overview.tags.map((x: any) => ({ label: x.tag })) }
    return null
  }
  const wrap = (a: string, b = a) => (w: EditorView) => { const r = w.state.selection.main, s = w.state.sliceDoc(r.from, r.to), on = s.startsWith(a) && s.endsWith(b) && s.length >= a.length + b.length; w.dispatch({ changes: { from: r.from, to: r.to, insert: on ? s.slice(a.length, -b.length) : a + s + b }, selection: on ? { anchor: r.from, head: r.to - a.length - b.length } : { anchor: r.from + a.length, head: r.to + a.length } }); return true }
  const line = (p: string) => (w: EditorView) => { const l = w.state.doc.lineAt(w.state.selection.main.head), old = /^(#{1,6} |- \[[ x]\] |[-*] |\d+\. |> )/.exec(l.text)?.[0] ?? ''; w.dispatch({ changes: { from: l.from, to: l.from + old.length, insert: old === p ? '' : p } }); return true }
  /** Puts something that needs its own lines below the line of the cursor, and the cursor `at` characters into it. */
  const below = (t: string, at: number) => (w: EditorView) => { const l = w.state.doc.lineAt(w.state.selection.main.head), gap = l.text.trim() ? '\n\n' : ''; w.dispatch({ changes: { from: l.to, insert: gap + t }, selection: { anchor: l.to + gap.length + at }, scrollIntoView: true }) }
  /** Shows a line at the top, for links to a heading. */
  export function go(n: number) {
    if (n < 0) return false
    const at = v.state.doc.line(Math.min(n + 1, v.state.doc.lines)).from
    v.dispatch({ selection: { anchor: at }, effects: EditorView.scrollIntoView(at, { y: 'start', yMargin: 24 }) })
    return true
  }
  export function act(k: string) {
    const m: Record<string, (w: EditorView) => unknown> = { bold: wrap('**'), italic: wrap('_'), code: wrap('`'), link: wrap('[[', ']]'), h1: line('# '), h2: line('## '), list: line('- '), num: line('1. '), check: line('- [ ] '), quote: line('> '), undo, redo, math: wrap('$'),
      callout: (w) => { const r = w.state.selection.main; if (r.empty) return below('> [!note] \n> ', 10)(w); const a = w.state.doc.lineAt(r.from), z = w.state.doc.lineAt(r.to); w.dispatch({ changes: { from: a.from, to: z.to, insert: '> [!note] \n' + w.state.sliceDoc(a.from, z.to).replace(/^/gm, '> ') }, selection: { anchor: a.from + 10 } }) },
      diagram: below('```mermaid\nflowchart LR\n  A[Start] --> B[End]\n```\n', 30),
      foot: (w) => { const t = w.state.doc.toString(), n = Math.max(0, ...[...t.matchAll(/\[\^(\d+)\]/g)].map((m) => +m[1])) + 1, add = `${t.endsWith('\n') ? '' : '\n'}\n[^${n}]: `, at = w.state.selection.main.to; w.dispatch({ changes: [{ from: at, insert: `[^${n}]` }, { from: t.length, insert: add }], selection: { anchor: t.length + add.length + `[^${n}]`.length }, scrollIntoView: true }) },
      block: (w) => { const r = w.state.selection.main; w.dispatch({ changes: { from: r.from, to: r.to, insert: '```\n' + w.state.sliceDoc(r.from, r.to) + '\n```\n' }, selection: { anchor: r.from + 3 } }) },
      table: (w) => { const p = w.state.selection.main.head; w.dispatch({ changes: { from: p, insert: '\n| Column | Column |\n| --- | --- |\n|  |  |\n' } }) } }
    m[k]?.(v)
    v.focus()
  }
  /** Replaces the text from outside, keeping the cursor where it can. */
  export function reset(t: string) {
    if (t === v.state.doc.toString()) return
    const a = Math.min(v.state.selection.main.head, t.length)
    quiet = true
    v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: t }, selection: { anchor: a } })
    quiet = false
  }
  export const value = () => v.state.doc.toString()
  let quiet = false
  async function image(f: File) {
    const b = await new Promise<string>((ok) => { const r = new FileReader(); r.onload = () => ok((r.result as string).split(',')[1]); r.readAsDataURL(f) })
    const r = await run('file.attach', { name: f.name && f.name !== 'image.png' ? f.name : `Pasted ${new Date().toISOString().slice(0, 19).replace(/[T:]/g, '-')}.png`, data: b })
    if (r) v.dispatch(v.state.replaceSelection(`![[${r.name}]]`))
  }
  onMount(() => {
    const lang = new Compartment(), a = st.s.appearance
    const mono = !isMd || a.editorFont === 'mono'
    v = new EditorView({
      parent: el,
      state: EditorState.create({
        doc: text,
        // Writing starts below the properties of a note, not inside them.
        selection: { anchor: isMd ? (/^---\n[\s\S]*?\n---(\n|$)/.exec(text.replace(/\r\n?/g, '\n'))?.[0].length ?? 0) : 0 },
        extensions: [
          ...(isMd ? [] : [lineNumbers(), foldGutter()]), history(), drawSelection(), indentOnInput(), bracketMatching(), closeBrackets(), highlightActiveLine(), highlightSelectionMatches(), search({ top: true }), EditorView.lineWrapping, EditorState.readOnly.of(readonly),
          keymap.of([{ key: 'Mod-s', run: () => (save?.(), true) }, { key: 'Mod-b', run: wrap('**') }, { key: 'Mod-i', run: wrap('_') }, ...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab]),
          autocompletion({ override: isMd ? [links] : undefined }), highlighting, lang.of(isMd ? yamlFrontmatter({ content: markdown({ base: markdownLanguage, codeLanguages: languages }) }) : []), isMd ? placeholder('Write. Type [[ to link another note.') : [],
          EditorView.updateListener.of((u) => u.docChanged && !quiet && change(u.state.doc.toString())),
          EditorView.domEventHandlers({ paste: (e) => { const f = [...(e.clipboardData?.files ?? [])].find((f) => f.type.startsWith('image/')); if (f && isMd) { e.preventDefault(); void image(f); return true } } }),
          EditorView.theme({ '&': { height: '100%', color: '#dfe7f3', background: 'none', fontSize: `${isMd ? a.editorSize : 13}px` }, '.cm-scroller': { fontFamily: mono ? 'var(--mono)' : 'inherit', lineHeight: isMd ? '1.7' : '1.6', padding: isMd ? '6px 0 120px' : '0 0 60px', overflow: 'auto' }, '.cm-content': isMd ? { maxWidth: '780px', margin: '0 auto', padding: '0 34px', caretColor: 'var(--accent)' } : { caretColor: 'var(--accent)' }, '&.cm-focused': { outline: 'none' }, '.cm-cursor': { borderLeftColor: 'var(--accent)', borderLeftWidth: '2px' }, '.cm-activeLine': { background: isMd ? 'none' : 'rgba(160,190,240,.05)' }, '.cm-gutters': { background: 'none', border: 0, color: '#55627a' }, '.cm-activeLineGutter': { background: 'none', color: '#9fb0cb' }, '&.cm-focused .cm-selectionBackground, .cm-selectionBackground': { background: 'rgba(124,196,255,.26) !important' },
            '.cm-tooltip': { background: 'rgb(28,31,39)', border: '1px solid var(--line2)', borderRadius: '11px', overflow: 'hidden' }, '.cm-tooltip-autocomplete ul li': { padding: '4px 10px' }, '.cm-tooltip-autocomplete ul li[aria-selected]': { background: 'var(--fill2)', color: '#fff' }, '.cm-completionIcon': { display: 'none' }, '.cm-panels': { background: 'rgb(28,31,39)', color: 'inherit', border: 0 }, '.cm-panel input, .cm-panel button': { background: 'var(--fill2)', border: 0, borderRadius: '6px', color: 'inherit', backgroundImage: 'none' }, '.cm-searchMatch': { background: 'rgba(255,212,121,.25)' }, '.cm-foldPlaceholder': { background: 'var(--fill2)', border: 0, color: 'inherit' } }, { dark: true }),
        ],
      }),
    })
    if (!isMd) void describe(name)?.load().then((l) => v.dispatch({ effects: lang.reconfigure(l) }))
    if (!readonly) v.focus()
    return () => v.destroy()
  })
</script>
<div class="ed" bind:this={el}></div>
<style>.ed { height: 100%; min-height: 0; min-width: 0; user-select: text }</style>
