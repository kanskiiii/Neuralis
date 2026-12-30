<script lang="ts">
  import { locale, told } from '../lib/i18n'
  import { SlidersHorizontal, ChevronDown, Filter, Crosshair, SquareDashedMousePointer, Bookmark, Expand, LoaderCircle, X, Trash2, RotateCcw } from '@lucide/svelte'
  import { KIND_LABEL, KINDS } from '../lib/graph'
  import { arrange, engine, focus, full, graph, prompt, restyle, run, select, set, setMode, st, styleNow, lookNow, toast, bare } from '../lib/state.svelte'
  import { lookOf, MODES, modeOf } from '../lib/looks.svelte'
  import { when, num } from '../lib/format'
  import { lens } from '../lib/lens'
  import { keyOf } from '../lib/keys'
  import ModePic from './ModePic.svelte'
  import Styles from './Styles.svelte'

  let pop = $state('')
  let snaps: any[] = $state([])
  const g = $derived(st.s.graph)
  const active = $derived(st.filter.kinds.length + +!!st.filter.tag + +!!st.filter.folder + +!!st.filter.from + +!!st.filter.to + +!!st.filter.q)
  const busy = $derived(st.tasks.filter((t) => t.status === 'running'))
  const slot = $derived(`${styleNow()}-${st.flat ? 2 : 3}`)
  async function toggle(p: string) {
    pop = pop === p ? '' : p
    if (pop === 'snap') snaps = (await run('snapshot.list')) ?? []
  }
  let t = 0
  /** Turns the filter into the set of matching documents. Text, tag and folder use the search engine. */
  function filter(patch: any = {}) {
    Object.assign(st.filter, patch)
    clearTimeout(t)
    t = window.setTimeout(async () => {
      const f = st.filter, day = (s: string, e = 0) => (s ? Date.parse(s) + e : 0)
      if (!active) st.filterIds = null
      else {
        let found: Set<number> | null = null
        if (f.q || f.tag || f.folder) {
          const q = [f.q, f.tag && `tag:"${f.tag}"`, f.folder && `path:"${f.folder}"`].filter(Boolean).join(' ')
          const r = await run('search', { q, limit: 2000 })
          if (!r) return
          found = new Set(r.results.map((x: any) => x.id))
        }
        const a = day(f.from), b = day(f.to, 86400000), keep = new Set<number>()
        for (const n of graph.nodes) {
          if (n.id < 0) { if (f.kinds.includes('folder')) keep.add(n.id); continue }
          if ((!f.kinds.length || f.kinds.includes(KINDS[n.kind])) && (!found || found.has(n.id)) && (!a || n.modified >= a) && (!b || n.modified < b)) keep.add(n.id)
        }
        st.filterIds = keep
      }
      st.sel = 0
      focus()
    }, 180)
  }
  async function save() {
    const name = await prompt('Save this view', `${modeOf(lookNow()).name}, ${new Date().toLocaleDateString(locale)}`, 'Name')
    if (!name) return
    if (await run('snapshot.save', { name, data: { view: engine.u!.view(), sel: st.sel, lit: st.lit, filter: st.filter, colorBy: g.colorBy, show: g.show, look: lookOf($state.snapshot({ ...st.s, graph3d: lookNow() }), name), layout: st.dirtyLayout ? engine.u!.positions() : null } })) { snaps = (await run('snapshot.list')) ?? []; toast('View saved', 'ok') }
  }
  async function restore(x: any) {
    pop = ''
    const d = x.data, flat = !!d.view.flat
    st.view = flat ? 'graph' : 'universe'
    set({ graph: { colorBy: d.colorBy, show: d.show }, ...(d.look ? { [flat ? 'graph2d' : 'graph3d']: d.look.graph3d, theme: d.look.theme } : {}) })
    st.lit = d.lit ?? []
    Object.assign(st.filter, d.filter)
    filter()
    if (d.layout) set({ ui: { layouts: { [`${d.view.style}-${flat ? 2 : 3}`]: d.layout } } })
    await arrange(d.view.style, flat)
    engine.u!.setView(d.view)
    if (d.sel) select(d.sel)
  }
  function keepLayout() {
    set({ ui: { layouts: { [slot]: engine.u!.positions() } } })
    st.dirtyLayout = false
    toast('This arrangement is saved', 'ok')
  }
  const reset = () => { set({ ui: { layouts: { [slot]: null } } }); st.dirtyLayout = false; void arrange() }
</script>

<svelte:window onpointerdown={(e) => { if (pop && !(e.target as HTMLElement).closest('.wrap')) pop = '' }} onkeydowncapture={(e) => { if (pop && e.key === 'Escape') { pop = ''; e.preventDefault(); e.stopPropagation() } }} />

<div class="wrap">
  <div class="glass pill bar" use:lens={{ bezel: 16, depth: 34 }}>
    <button class="t" class:on={pop === 'style'} aria-expanded={pop === 'style'} onclick={() => toggle('style')}><span class="pic"><ModePic mode={lookNow().mode} /></span>{modeOf(lookNow()).name}<ChevronDown size={14} /></button>
    <i></i>
    <button class="ib" class:on={pop === 'filter' || active} onclick={() => toggle('filter')} title="Filter" aria-label="Filter"><Filter size={16} />{#if active}<b>{active}</b>{/if}</button>
    <button class="ib" onclick={() => { engine.u!.areaMode = true; toast('Drag over the documents you want to select') }} title="Select an area (Shift + drag)" aria-label="Select an area"><SquareDashedMousePointer size={16} /></button>
    <button class="ib" class:on={pop === 'snap'} onclick={() => toggle('snap')} title="Saved views" aria-label="Saved views"><Bookmark size={16} /></button>
    <button class="ib" onclick={() => { st.lit = []; select(0); engine.u?.home() }} title="Show everything ({keyOf('home')})" aria-label="Show everything"><Crosshair size={16} /></button>
    <button class="ib" onclick={() => full()} title="Full screen, without panels ({keyOf('brainfull')}). Esc brings them back." aria-label="Full screen without panels"><Expand size={16} /></button>
    <i></i>
    <button class="t look" class:on={st.studio} aria-pressed={st.studio} onclick={() => (st.studio = !st.studio)} title={keyOf('look')}><SlidersHorizontal size={15} />Appearance</button>
  </div>
  {#if busy.length}
    <button class="glass pill task" onclick={() => { st.panels.bottom = true; st.bottomTab = 'tasks' }}><span class="spin"><LoaderCircle size={14} /></span><span class="cut">{told(busy[0].title)}</span><span class="num dim">{num(busy[0].done)} / {num(busy[0].total)}</span><u style:width={`${(busy[0].done / Math.max(1, busy[0].total)) * 100}%`}></u></button>
  {/if}

  {#if pop}
    <div class="glass pop {pop}">
      {#if pop === 'style'}
        <Styles about />
        {#if st.dirtyLayout || st.s.ui.layouts?.[slot]}<div class="row end">{#if st.dirtyLayout}<button class="btn sm" onclick={keepLayout}>Keep my arrangement</button>{/if}<button class="btn sm quiet" onclick={reset}><RotateCcw size={13} />Reset positions</button></div>{/if}
      {:else if pop === 'filter'}
        <input class="field" placeholder="Words in the name or text" value={st.filter.q} oninput={(e) => filter({ q: e.currentTarget.value })} />
        <div class="wrapr">{#each KINDS.filter((k) => k !== 'folder' && k !== 'project') as k}<button class="tag" class:on={st.filter.kinds.includes(k)} onclick={() => filter({ kinds: st.filter.kinds.includes(k) ? st.filter.kinds.filter((x) => x !== k) : [...st.filter.kinds, k] })}>{KIND_LABEL[k]}</button>{/each}</div>
        <div class="row"><input class="field" list="tags" placeholder="Tag" value={st.filter.tag} oninput={(e) => filter({ tag: e.currentTarget.value.replace('#', '') })} /><datalist id="tags">{#each st.overview.tags.slice(0, 200) as t}<option value={t.tag}></option>{/each}</datalist><input class="field" placeholder="Folder" value={st.filter.folder} oninput={(e) => filter({ folder: e.currentTarget.value })} /></div>
        <div class="row"><label class="col grow"><span class="cap">Changed from</span><input class="field" type="date" value={st.filter.from} oninput={(e) => filter({ from: e.currentTarget.value })} /></label><label class="col grow"><span class="cap">until</span><input class="field" type="date" value={st.filter.to} oninput={(e) => filter({ to: e.currentTarget.value })} /></label></div>
        <label class="row"><span class="grow">Show folders as nodes</span><input type="checkbox" checked={g.folders !== false} onchange={(e) => restyle({ graph: { folders: e.currentTarget.checked } })} /></label>
        <div class="row"><span class="grow dim">{active ? `${num([...(st.filterIds ?? [])].filter((x) => x > 0).length)} documents match` : 'Everything is shown'}</span>{#if active}<button class="btn sm quiet" onclick={() => filter({ kinds: [], tag: '', folder: '', from: '', to: '', q: '' })}><X size={13} />Clear</button>{/if}</div>
      {:else if pop === 'snap'}
        <button class="btn" onclick={save}><Bookmark size={14} />Save this view</button>
        <div class="scroll legend">{#each snaps as s}<div class="row leg"><button class="grow col" onclick={() => restore(s)}><span class="cut">{s.name}</span><span class="faint">{when(s.ts)}</span></button><button class="ib sm" aria-label="Remove {s.name}" onclick={async () => { await run('snapshot.remove', { id: s.id }); snaps = snaps.filter((x) => x.id !== s.id) }}><Trash2 size={13} /></button></div>{:else}<p class="faint">Saved views keep the angle, the look, filters and your own arrangement.</p>{/each}</div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .wrap { position: relative; display: flex; gap: 10px; align-items: center; pointer-events: auto }
  .bar { display: flex; align-items: center; gap: 2px; height: 44px; padding: 0 6px } .bar > i { width: 1px; height: 18px; background: var(--line2); margin: 0 5px }
  .t { display: flex; align-items: center; gap: 9px; height: 32px; padding: 0 11px 0 5px; border-radius: 99px; font-weight: 540; white-space: nowrap; transition: background .18s } .t.look { padding: 0 13px } .t:hover, .t.on { background: var(--fill2) } .pic :global(.dots) { stroke-width: 1.7px } .pic { width: 36px; height: 22px; border-radius: 99px; overflow: hidden }
  .ib { border-radius: 99px; position: relative } .ib b { position: absolute; top: 1px; right: 0; min-width: 14px; height: 14px; border-radius: 9px; font-size: 9.5px; line-height: 14px; text-align: center; background: #fff; color: #071018 }
  .task { display: flex; align-items: center; gap: 9px; height: 36px; padding: 0 14px; max-width: 320px; overflow: hidden } .task u { position: absolute; left: 0; bottom: 0; height: 2px; background: #fff; transition: width .3s } .spin { display: grid; animation: spin 1s linear infinite } @keyframes spin { to { transform: rotate(360deg) } }
  .pop { position: absolute; top: 54px; left: 50%; translate: -50% 0; padding: 12px; display: flex; flex-direction: column; gap: 10px; width: 380px; animation: pop .3s var(--ease); background: rgba(var(--pane), .86); z-index: 5 } @keyframes pop { from { opacity: 0; transform: translateY(-8px) scale(.97) } }
  .pop.style { width: min(660px, 90vw) }
  .pop.snap { width: 320px } .wrapr { display: flex; flex-wrap: wrap; gap: 5px } .end { justify-content: flex-end } .legend { max-height: 340px } .leg { min-height: 34px; padding: 2px 8px; border-radius: 8px } .leg:hover { background: var(--fill) } input[type=checkbox] { appearance: auto; accent-color: #fff; width: 16px; height: 16px }
</style>
