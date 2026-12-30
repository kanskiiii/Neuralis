<script lang="ts">
  import { told } from '../lib/i18n'
  import { onMount } from 'svelte'
  import { Search, CornerDownLeft, Clock, FilePlus2, Regex, TextQuote, Sparkle } from '@lucide/svelte'
  import { rpc } from '../lib/api'
  import { ACTIONS, keyOf } from '../lib/keys'
  import { graph, newNote, open, prompt, reveal, run, st, toast, arrange, setMode, surprise, light, sections, templates, fromTemplate } from '../lib/state.svelte'
  import { KIND_ICON } from '../lib/icons'
  import { ARRANGE, clusterColor, MODES } from '../lib/looks.svelte'
  import { dirOf, marked, num } from '../lib/format'
  import { lens } from '../lib/lens'
  let q = $state('')
  let mode: 'smart' | 'exact' | 'regex' = $state('smart')
  let hits: any[] = $state([])
  let ms = $state(-1)
  let err = $state('')
  let i = $state(0)
  let forq = $state('')
  let queued: { ctrlKey?: boolean } | null = null
  let input: HTMLInputElement
  const connecting = $derived(st.palette === 'connect')
  const cmd = $derived(st.palette === 'commands' || q.startsWith('>'))
  onMount(() => { input.focus(); void rpc('overview').then((o) => (st.overview = o)).catch(() => {}) })
  const cmds = $derived.by(() => {
    const s = q.replace(/^>/, '').trim().toLowerCase()
    const all = [...ACTIONS.map((a) => ({ label: a.label, hint: keyOf(a.id), run: a.run })),
      ...templates().map((t) => ({ label: `New note from: ${t.name.replace(/\.md$/, '')}`, hint: '', run: () => fromTemplate(t.id) })),
      { label: 'New template', hint: '', run: async () => { const title = await prompt('New template', '', 'Name', 'Create'); if (title) await newNote({ title, dir: 'Templates', content: '# {{title}}\n\n{{date}}\n\n' }) } },
      { label: 'Surprise me: new constellation, theme and shape', hint: '', run: () => { if (!st.space) st.view = 'universe'; void surprise(true) } },
      ...Object.entries(MODES).map(([k, m]) => ({ label: `Style: ${m.name}`, hint: '', run: () => { if (!st.space) st.view = 'universe'; void setMode(k) } })),
      ...ARRANGE.map(([k, n]) => ({ label: `Arrangement: ${n}`, hint: '', run: () => { if (!st.space) st.view = 'universe'; void arrange(k) } })),
      ...sections().map((x) => ({ label: `Light up: ${x.name}`, hint: num(x.files.length), run: () => { if (!st.space) st.view = 'universe'; light(x.key) } })),
      { label: 'Back up now', hint: '', run: async () => { if (await run('backup.run')) toast('Backup finished and verified', 'ok') } },
      { label: 'Scan all folders', hint: '', run: () => run('root.scan') },
      { label: 'Save a web page', hint: '', run: async () => { const u = await prompt('Save a web page', 'https://', 'The text is saved as a note', 'Save'); if (u) { const r = await run('import.web', { url: u }); if (r) open(r.id, r.name) } } }]
    return s ? all.filter((c) => s.split(' ').every((w) => c.label.toLowerCase().includes(w))) : all
  })
  // Styles and actions with that name, listed above the documents: they have the numbers below 0, so Enter still opens the first document.
  const also = $derived(cmd || connecting || q.trim().length < 3 ? [] : cmds.slice(0, 3))
  let t = 0
  $effect(() => {
    const s = q.trim(), m = mode
    i = 0
    err = ''
    if (cmd) return
    clearTimeout(t)
    if (!s) return void ((hits = []), (ms = -1))
    t = window.setTimeout(async () => {
      try {
        const r = await rpc('search', { q: s, mode: m, limit: 60 })
        if (q.trim() === s) { hits = r.results; ms = r.ms; forq = s; i = hits.length ? 0 : -also.length; if (queued) { const e = queued; queued = null; void go(i, e) } }
      } catch (e) { err = (e as Error).message; hits = [] }
    }, 70)
  })
  const rows = $derived(cmd ? cmds.length : hits.length + (q.trim() && !connecting ? 1 : 0))
  async function go(k: number, e?: { ctrlKey?: boolean }) {
    if (cmd) { const c = cmds[k]; st.palette = ''; return void c?.run() }
    if (k < 0) { const c = also[k + also.length]; st.palette = ''; return void c?.run() }
    // Enter can come before the results do: wait for them instead of creating a note by accident.
    if (q.trim() && forq !== q.trim() && !err) return void (queued = e ?? {})
    const h = hits[k]
    if (connecting) {
      const a = st.sel
      st.palette = ''
      if (!h || h.id === a) return
      const l = await prompt(`Connect to ${h.name}`, 'relates to', 'How are they related?', 'Connect')
      if (l !== null && (await run('edge.add', { a, b: h.id, rel: l }))) toast('Connected', 'ok')
      return
    }
    void rpc('search', { q, limit: 1, remember: true }).catch(() => {})
    st.palette = ''
    if (!h) return void newNote({ title: q.trim() })
    e?.ctrlKey ? open(h.id, h.name) : reveal(h.id)
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') i = Math.min(rows - 1, i + 1)
    else if (e.key === 'ArrowUp') i = Math.max(-also.length, i - 1)
    else if (e.key === 'Enter') void go(i, e)
    else if (e.key === 'Escape') { e.stopPropagation(); st.palette = '' }
    else return
    e.preventDefault()
    requestAnimationFrame(() => document.querySelector('.pal .on')?.scrollIntoView({ block: 'nearest' }))
  }
</script>
<div class="back" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && (st.palette = '')}>
  <div class="glass pal" use:lens={{ depth: 44, blur: 14 }} role="dialog" aria-label="Search">
    <div class="in"><Search size={18} /><input bind:this={input} bind:value={q} onkeydown={key} placeholder={connecting ? 'Which document should it connect to?' : cmd ? 'What do you want to do?' : 'Search notes, files and text'} spellcheck="false" />
      {#if !cmd}<div class="md2"><button class="ib sm" class:on={mode === 'smart'} title="Smart: forgiving names and full text" aria-label="Smart search" onclick={() => (mode = 'smart')}><Sparkle size={14} /></button><button class="ib sm" class:on={mode === 'exact'} title="Exact phrase" aria-label="Exact phrase" onclick={() => (mode = 'exact')}><TextQuote size={14} /></button><button class="ib sm" class:on={mode === 'regex'} title="Regular expression" aria-label="Regular expression" onclick={() => (mode = 'regex')}><Regex size={14} /></button></div>{/if}</div>
    <div class="scroll res">
      {#if err}<p class="note" style="color:var(--bad)">{told(err)}</p>
      {:else if cmd}{#each cmds as c, k}<button class="r" class:on={i === k} onpointermove={() => (i = k)} onclick={() => go(k)}><span class="grow">{c.label}</span>{#if c.hint}<kbd>{c.hint}</kbd>{/if}</button>{:else}<p class="note">No command matches.</p>{/each}
      {:else if !q.trim()}
        {#if connecting}<p class="note">Type part of a name.</p>{:else}
          {#each st.overview.searches.slice(0, 6) as s}<button class="r" onclick={() => (q = s.q)}><Clock size={14} /><span class="grow">{s.q}</span></button>{/each}
          {#each st.overview.recent.slice(0, 7) as f}{@const I = KIND_ICON[f.kind] ?? KIND_ICON.other}<button class="r" onclick={() => { st.palette = ''; reveal(f.id) }}><I size={14} /><span class="grow cut">{f.name}</span><span class="faint cut">{dirOf(f.rel)}</span></button>{/each}
          <p class="note ops">Narrow it down with <kbd>tag:</kbd> <kbd>type:</kbd> <kbd>path:</kbd> <kbd>group:</kbd> <kbd>before:</kbd> <kbd>after:</kbd> <kbd>is:favorite</kbd> <kbd>"exact words"</kbd> <kbd>-without</kbd>. Start with <kbd>&gt;</kbd> for commands.</p>{/if}
      {:else}
        {#each also as c, k}{@const n = k - also.length}<button class="r" class:on={i === n} onpointermove={() => (i = n)} onclick={() => go(n)}><Sparkle size={15} /><span class="grow">{c.label}</span>{#if c.hint}<kbd>{c.hint}</kbd>{/if}</button>{/each}
        {#each hits as h, k (h.id)}{@const I = KIND_ICON[h.kind] ?? KIND_ICON.other}<button class="r h" class:on={i === k} onpointermove={() => (i = k)} onclick={(e) => go(k, e)}><span style:color={clusterColor(graph.get(h.id)?.cluster ?? 0)}><I size={16} /></span><span class="col grow"><span class="row"><b class="cut">{h.name}</b><span class="faint cut">{dirOf(h.rel)}</span></span>{#if h.snippet}<span class="sn">{@html marked(h.snippet)}</span>{/if}</span></button>{/each}
        {#if !connecting}<button class="r" class:on={i === hits.length} onpointermove={() => (i = hits.length)} onclick={() => go(hits.length)}><FilePlus2 size={15} /><span class="grow">Create the note “{q.trim()}”</span></button>{/if}
      {/if}
    </div>
    <div class="ft faint">{#if ms >= 0 && !cmd && q}<span class="num">{hits.length}{hits.length === 60 ? '+' : ''} results in {ms} ms</span>{/if}<span class="grow"></span>{#if !cmd}<span><CornerDownLeft size={12} /> {connecting ? 'connect' : 'show in the brain'}</span>{#if !connecting}<span><kbd>Ctrl</kbd> <CornerDownLeft size={12} /> open</span>{/if}{/if}</div>
  </div>
</div>
<style>
  .back { position: fixed; inset: 0; z-index: 70; display: flex; justify-content: center; align-items: flex-start; padding-top: 12vh; background: rgba(4,6,12,.28); animation: f .2s } @keyframes f { from { opacity: 0 } }
  .pal { width: min(680px, calc(100vw - 40px)); border-radius: 22px; overflow: hidden; background: rgba(13,17,28,calc(var(--glass) + .16)); animation: p .32s var(--ease) } @keyframes p { from { opacity: 0; transform: translateY(-14px) scale(.97) } }
  .in { display: flex; align-items: center; gap: 12px; padding: 0 12px 0 18px; height: 56px; color: var(--ink3) } .in input { flex: 1; font-size: 17px; color: #fff; height: 100% } .md2 { display: flex; gap: 2px }
  .res { max-height: 52vh; padding: 0 8px } .r { display: flex; align-items: center; gap: 11px; width: 100%; min-height: 36px; padding: 5px 11px; border-radius: 11px; color: var(--ink2) } .r.on, .r:hover { background: var(--fill2); color: var(--ink) } .r b { font-weight: 560; color: var(--ink) } .h { padding: 8px 11px; align-items: flex-start } .h .row { min-width: 0 } .sn { font-size: .92em; color: var(--ink3); display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; line-height: 1.4 }
  .note { padding: 12px; color: var(--ink3); line-height: 2 } .ft { display: flex; gap: 16px; padding: 9px 18px; font-size: .9em; border-top: 1px solid var(--line); margin-top: 6px } .ft span { display: inline-flex; align-items: center; gap: 5px }
</style>
