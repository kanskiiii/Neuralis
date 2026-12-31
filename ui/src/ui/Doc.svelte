<script lang="ts">
  import { tick as settled } from 'svelte'
  import { told } from '../lib/i18n'
  import { X, Bold, Italic, Heading1, Heading2, List, ListOrdered, ListChecks, Code, Link2, Quote, Table, Undo2, Redo2, Crosshair, SquareCode, Columns2, Eye, PenLine, Info, Sigma, Workflow, Superscript } from '@lucide/svelte'
  import { closeTab, graph, reveal, run, set, st, toast, unsaved } from '../lib/state.svelte'
  import { fileUrl, rpc } from '../lib/api'
  import { KIND_ICON } from '../lib/icons'
  import { clean, live, md, show } from '../lib/md'
  import { line } from '../lib/parts'
  import { num, size } from '../lib/format'
  import Editor from './Editor.svelte'
  import Json from './Json.svelte'
  import Grid from './Grid.svelte'
  import Pdf from './Pdf.svelte'
  import Picture from './Picture.svelte'

  let f: any = $state.raw(null)
  let text = $state('')
  let status: '' | 'saving' | 'saved' | 'conflict' | 'failed' = $state('')
  let mode: 'edit' | 'split' | 'read' = $state(st.s.ui.docMode ?? 'edit')
  let raw = $state(false)
  let ed: any = $state(null)
  let hash = ''
  let timer = 0
  let err = $state('')
  const isMd = $derived(/^(md|markdown|mdx)$/.test(f?.ext ?? ''))
  const tab = $derived(st.tabs.find((t) => t.id === st.tab))
  $effect(() => { const id = st.tab; if (id) void load(id); return () => void (status === 'conflict' && tab?.dirty ? keep() : save()) })
  $effect(() => { const all = async () => { await save(); return !tab?.dirty }; unsaved.add(all); return () => void unsaved.delete(all) })
  // A change made elsewhere shows up here, unless there are unsaved edits.
  $effect(() => { st.gv; const n = graph.get(st.tab); if (n && f && n.id === f.id && n.modified !== f.modified && status !== 'saving' && !tab?.dirty) void refresh() })
  async function load(id: number) {
    err = ''
    f = null
    try {
      const r = await rpc('file.read', { id })
      if (id !== st.tab) return
      text = r.text ?? ''
      hash = r.hash ?? ''
      raw = false
      status = ''
      f = r
      const t = st.tabs.find((t) => t.id === id)
      if (t) t.name = r.name
    } catch (e) { err = (e as Error).message }
  }
  async function refresh() {
    const r = await rpc('file.read', { id: st.tab }).catch(() => null)
    if (!r || r.id !== st.tab || tab?.dirty) return
    if (r.hash !== hash && r.text !== undefined) { text = r.text; hash = r.hash; ed?.reset(r.text) }
    f = r
  }
  function change(t: string) {
    text = t
    if (tab) tab.dirty = true
    clearTimeout(timer)
    timer = window.setTimeout(save, st.s.files.autosaveMs)
  }
  async function save(force = false) {
    clearTimeout(timer)
    const t = tab, doc = f
    if (!doc || !t?.dirty || t.id !== doc.id || (status === 'conflict' && !force)) return
    const body = text
    status = 'saving'
    try {
      const r = await rpc('file.write', { id: doc.id, text: body, ...(force ? {} : { base: hash }) })
      hash = r.hash
      status = 'saved'
      if (text === body) t.dirty = false
    } catch (e) {
      const m = (e as Error).message
      status = m.startsWith('CONFLICT') ? 'conflict' : 'failed'
      if (status === 'failed') toast(m, 'error')
    }
  }
  /** Leaving a note whose file another program changed: the user's version stays beside it as a copy. */
  async function keep() {
    const t = tab!, r = await run('file.create', { title: f.name.replace(/\.[^.]+$/, '') + ' (my version)', ext: f.ext, dir: f.path.replace(/[\\/][^\\/]*$/, ''), content: text })
    if (r) { t.dirty = false; toast('Your version was kept as a copy beside the note', 'info') }
  }
  const setMode = (m: typeof mode) => { mode = m; set({ ui: { docMode: m } }) }
  const TOOLS: [string, any, string][] = [['h1', Heading1, 'Title'], ['h2', Heading2, 'Heading'], ['bold', Bold, 'Bold (Ctrl+B)'], ['italic', Italic, 'Italic (Ctrl+I)'], ['list', List, 'List'], ['num', ListOrdered, 'Numbered list'], ['check', ListChecks, 'Checklist'], ['quote', Quote, 'Quote'], ['code', Code, 'Code'], ['block', SquareCode, 'Code block'], ['table', Table, 'Table'], ['link', Link2, 'Link a note'], ['callout', Info, 'Callout'], ['math', Sigma, 'Formula'], ['diagram', Workflow, 'Diagram'], ['foot', Superscript, 'Footnote'], ['undo', Undo2, 'Undo (Ctrl+Z)'], ['redo', Redo2, 'Redo (Ctrl+Y)']]
  let html = $state('')
  let shown = $state('')
  let page: HTMLElement | undefined = $state()
  let rt = 0
  let took = 0 // very long notes are drawn less often, so that typing never waits for them
  $effect(() => { const t = text; if (!isMd || mode === 'edit') return; st.gv; clearTimeout(rt); rt = window.setTimeout(() => { const s = performance.now(); html = md(t); shown = t; void settled().then(() => (took = performance.now() - s)) }, html ? Math.max(120, took * 4) : 0) })
  // A link to a heading or block: wait until this note is on the page, then go there.
  $effect(() => {
    const at = st.jump
    if (!at || !isMd || f?.id !== st.tab || (mode !== 'read' && !ed) || (mode !== 'edit' && shown !== text)) return
    void settled().then(() => {
      st.jump = ''
      const found = [mode !== 'edit' && !!page && show(page, at), mode !== 'read' && ed?.go(line(text, at))].some(Boolean)
      if (!found) toast('This part of the note was not found', 'info')
    })
  })
  /** Ticking a checkbox in the preview changes the note itself. */
  function tick(e: MouseEvent) {
    const b = e.target as HTMLInputElement
    if (b.tagName !== 'INPUT' || b.type !== 'checkbox') return
    if (!f.editable) return void e.preventDefault()
    const all = [...(e.currentTarget as HTMLElement).querySelectorAll('input[type=checkbox]')].filter((x) => !x.closest('.embed')), n = all.indexOf(b)
    let k = -1, fence = false
    const t = text.split('\n').map((l) => { if (/^[\s>]*(```|~~~)/.test(l)) fence = !fence; return !fence && /^[\s>]*(?:[-*+]|\d+[.)]) \[[ xX]\]\s+\S/.test(l) && ++k === n ? l.replace(/\[[ xX]\]/, (m) => (m === '[ ]' ? '[x]' : '[ ]')) : l }).join('\n')
    e.preventDefault()
    ed ? ed.reset(t) : null
    change(t)
  }
</script>
<div class="glass sheet doc">
  <div class="tabs">{#each st.tabs as t (t.id)}{@const I = KIND_ICON[['note', 'image', 'project', 'research', 'code', 'document', 'data', 'web', 'folder', 'other'][graph.get(t.id)?.kind ?? 9]]}<div class="tb" class:on={t.id === st.tab}><button class="row" onclick={() => { st.tab = t.id; st.sel = t.id }} onauxclick={(e) => e.button === 1 && closeTab(t.id)}><I size={13} /><span class="cut">{t.name}</span>{#if t.dirty}<i></i>{/if}</button><button class="cl" aria-label="Close {t.name}" onclick={async () => { if (t.id === st.tab) await save(); closeTab(t.id) }}><X size={12} /></button></div>{/each}<span class="grow"></span></div>
  {#if err}<div class="empty"><p>{told(err)}</p><button class="btn" onclick={() => closeTab(st.tab)}>Close</button></div>
  {:else if f}
    <div class="bar">
      {#if isMd && f.editable && mode !== 'read'}{#each TOOLS as [k, I, n]}<button class="ib sm" title={n} aria-label={n} onclick={() => ed?.act(k)}><I size={15} /></button>{/each}{:else}<span class="faint cut">{f.rel}</span>{/if}
      <span class="grow"></span>
      <span class="faint st" class:bad={status === 'conflict' || status === 'failed'}>{status === 'saving' ? 'Saving' : status === 'failed' ? 'Not saved' : tab?.dirty ? '' : status === 'saved' ? 'Saved' : ''}</span>
      {#if text}<span class="faint num">{num(text.trim() ? text.trim().split(/\s+/).length : 0)} words</span>{:else}<span class="faint">{size(f.size)}</span>{/if}
      {#if isMd}<div class="seg"><button class:on={mode === 'edit'} title="Write" aria-label="Write" onclick={() => setMode('edit')}><PenLine size={14} /></button><button class:on={mode === 'split'} title="Side by side" aria-label="Side by side" onclick={() => setMode('split')}><Columns2 size={14} /></button><button class:on={mode === 'read'} title="Read" aria-label="Read" onclick={() => setMode('read')}><Eye size={14} /></button></div>
      {:else if f.text !== undefined && /^(json|html?|csv|tsv|svg)$/.test(f.ext)}<div class="seg"><button class:on={!raw} onclick={() => (raw = false)}>View</button><button class:on={raw} onclick={() => (raw = true)}>Source</button></div>{/if}
      <button class="ib sm" title="Show in the brain" aria-label="Show in the brain" onclick={() => reveal(f.id)}><Crosshair size={15} /></button>
    </div>
    {#if status === 'conflict'}<div class="conf"><span class="grow">Another program changed this file while you were writing. Nothing was overwritten.</span><button class="btn sm" onclick={() => { if (tab) tab.dirty = false; status = ''; void refresh() }}>Load their version</button><button class="btn sm go" onclick={() => { status = ''; void save(true) }}>Keep mine</button></div>{/if}
    {#key f.id}
      <div class="bd" class:split={isMd && mode === 'split'}>
        {#if isMd}
          {#if mode !== 'read'}<Editor bind:this={ed} {text} name={f.name} readonly={!f.editable} {change} save={() => save()} />{/if}
          {#if mode !== 'edit'}<div class="scroll rd"><!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions --><div class="md pg" style:--doc={`${st.s.appearance.editorSize}px`} bind:this={page} use:live onclick={tick}>{@html html}</div></div>{/if}
        {:else if f.kind === 'image' && !(f.ext === 'svg' && raw)}<Picture src={fileUrl(f.id)} name={f.name} />
        {:else if f.ext === 'pdf'}<Pdf src={fileUrl(f.id)} />
        {:else if f.html !== undefined}<div class="scroll rd full"><div class="md pg paper">{@html clean(f.html)}</div></div>
        {:else if f.sheets}<Grid sheets={f.sheets} />
        {:else if f.mime.startsWith('audio/')}<div class="empty"><audio controls src={fileUrl(f.id)}></audio></div>
        {:else if f.mime.startsWith('video/')}<div class="empty"><!-- svelte-ignore a11y_media_has_caption --><video controls src={fileUrl(f.id)}></video></div>
        {:else if f.ext === 'json' && !raw}<Json {text} />
        {:else if /^(csv|tsv)$/.test(f.ext) && !raw}<Grid csv={text} tab={f.ext === 'tsv'} />
        {:else if /^html?$/.test(f.ext) && !raw}<iframe title={f.name} sandbox="" srcdoc={text}></iframe>
        {:else if f.text !== undefined && f.encoding}<Editor bind:this={ed} {text} name={f.name} readonly={!f.editable} {change} save={() => save()} />
        {:else if f.text}<div class="scroll rd full"><div class="md pg" style="white-space:pre-wrap">{f.text}</div></div>
        {:else}<div class="empty"><p>{f.tooBig ? 'This file is too large to open here.' : 'There is no preview for this type of file.'}<br />It is still part of your brain, with its name, location and connections.</p><div class="row"><button class="btn go" onclick={() => run('file.open', { id: f.id })}>Open with its own app</button><button class="btn" onclick={() => run('file.reveal', { id: f.id })}>Show in its folder</button></div></div>{/if}
      </div>
    {/key}
    {#if f.encoding && !f.editable && f.text !== undefined}<div class="faint nt">Read only: {f.encoding.startsWith('utf-8') ? 'the file is protected' : `saved with the older ${f.encoding} encoding`}</div>{/if}
  {/if}
</div>
<style>
  .doc { flex: 1; display: flex; flex-direction: column; min-width: 0; overflow: hidden } .tabs { display: flex; gap: 3px; padding: 7px 8px 0; overflow: auto; flex: none } .tabs::-webkit-scrollbar { display: none }
  .tb { display: flex; align-items: center; height: 32px; border-radius: 10px; color: var(--ink3); max-width: 230px; padding-right: 5px; flex: none } .tb:hover { background: var(--fill) } .tb.on { background: var(--fill2); color: var(--ink) } .tb .row { padding: 0 4px 0 12px; height: 100%; min-width: 0 } .tb i { width: 7px; height: 7px; border-radius: 50%; background: var(--accent); flex: none } .cl { width: 20px; height: 20px; border-radius: 6px; display: grid; place-items: center; opacity: 0 } .tb:hover .cl, .tb.on .cl { opacity: .7 } .cl:hover { background: var(--fill2) }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 3px; padding: 7px 10px 7px 14px; min-height: 44px; flex: none } .bar > .cut { flex: 999 1 0 } .bar .num, .st { margin-right: 10px; white-space: nowrap } .bad { color: var(--bad) } .bar .seg { margin-right: 5px } .bar .seg button { padding: 0 9px; display: grid; place-items: center }
  .bd { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) } .bd.split { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) } .split .rd { border-left: 1px solid var(--line) } .pg { max-width: 780px; margin: 0 auto; padding: 14px 34px 120px } .paper { background: rgba(255,255,255,.03); border-radius: 14px; padding-top: 34px; margin-top: 8px }
  iframe { width: calc(100% - 20px); height: calc(100% - 10px); margin: 0 10px 10px; border: 0; background: #fff; border-radius: 12px } video { max-width: 90%; max-height: 70vh; border-radius: 12px } .conf { display: flex; align-items: center; gap: 8px; margin: 0 12px 8px; padding: 9px 10px 9px 14px; border-radius: 11px; background: rgba(255,196,107,.15) } .nt { padding: 6px 16px 9px }
</style>
