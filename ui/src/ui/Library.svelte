<script lang="ts">
  import { ChevronRight, Star, Plus, Trash2, FolderInput, Layers, X } from '@lucide/svelte'
  import { KINDS, KIND_LABEL } from '../lib/graph'
  import { ask, graph, newNote, open, reveal, run, set, st, toast, closeTab } from '../lib/state.svelte'
  import { clusterColor } from '../lib/looks.svelte'
  import { KIND_ICON } from '../lib/icons'
  import { dirOf, num, size, when } from '../lib/format'
  let list: any[] = $state.raw([])
  let q = $state(''), kind = $state(''), folder = $state(0), sort = $state(st.s.ui.libSort ?? 'modified')
  let chosen: number[] = $state([])
  let open_: number[] = $state([])
  let top = $state(0), h = $state(600)
  const ROW = 38
  $effect(() => { st.gv; void run('library', { sort }).then((l) => l && (list = l)) })
  const kids = $derived.by(() => { st.gv; const m = new Map<number, any[]>(); graph.nodes.filter((n) => n.id < 0).forEach((n) => (m.get(n.folder) ?? m.set(n.folder, []).get(n.folder)!).push(n)); m.forEach((v) => v.sort((a, b) => a.name.localeCompare(b.name))); return m })
  const inside = $derived.by(() => { if (!folder) return null; const s = new Set([folder]), todo = [folder]; while (todo.length) for (const k of kids.get(todo.pop()!) ?? []) { s.add(k.id); todo.push(k.id) } return s })
  const shown = $derived(list.filter((f) => (!kind || f.kind === kind) && (!inside || inside.has(f.folder)) && (!q || f.rel.toLowerCase().includes(q.toLowerCase()))))
  const from = $derived(Math.max(0, Math.floor(top / ROW) - 6))
  const view = $derived(shown.slice(from, from + Math.ceil(h / ROW) + 14))
  let last = 0
  function click(e: MouseEvent, f: any, i: number) {
    if (e.shiftKey) { const a = Math.min(last, i), b = Math.max(last, i); chosen = [...new Set([...chosen, ...shown.slice(a, b + 1).map((x) => x.id)])] }
    else if (e.ctrlKey || e.metaKey) chosen = chosen.includes(f.id) ? chosen.filter((x) => x !== f.id) : [...chosen, f.id]
    else return open(f.id, f.name)
    last = i
  }
  async function move() {
    const to = graph.get(folder)
    if (!to) return toast('Choose the destination in the folder list first, then press Move here.')
    const p = (await run('node.card', { id: folder }))?.path
    if (!(await ask(`Move ${chosen.length} documents to ${to.name}?`, 'Links between your notes keep working.', 'Move'))) return
    let n = 0
    for (const id of chosen) if (await run('file.move', { id, dir: p })) n++
    toast(`Moved ${n} documents`, 'ok')
    chosen = []
  }
  async function del() {
    if (!(await ask(`Delete ${chosen.length} documents?`, 'They move to the recycle bin.', 'Delete', true))) return
    if (await run('file.delete', { ids: chosen })) { chosen.forEach(closeTab); chosen = [] }
  }
</script>
{#snippet branch(id: number, depth: number)}
  {#each kids.get(id) ?? [] as f (f.id)}
    <div class="f" class:on={folder === f.id} style:--d={depth}><button class="ch" class:o={open_.includes(f.id)} class:no={!kids.get(f.id)} aria-label="Expand {f.name}" onclick={() => (open_ = open_.includes(f.id) ? open_.filter((x) => x !== f.id) : [...open_, f.id])}><ChevronRight size={12} /></button><button class="cut grow" onclick={() => (folder = folder === f.id ? 0 : f.id)}>{f.name}</button></div>
    {#if open_.includes(f.id)}{@render branch(f.id, depth + 1)}{/if}
  {/each}
{/snippet}
<div class="glass sheet lib">
  <div class="tree"><div class="cap t">Folders</div><div class="scroll grow"><div class="f" class:on={!folder} style:--d={0}><button class="ch no" aria-hidden="true" tabindex="-1"></button><button class="grow" onclick={() => (folder = 0)}>Everything</button></div>{@render branch(0, 0)}</div></div>
  <div class="main">
    <div class="bar"><h2>{folder ? graph.get(folder)?.name : 'Files'}</h2><span class="faint num">{num(shown.length)}</span><span class="grow"></span><input class="field" style="width:220px" placeholder="Filter by name or folder" bind:value={q} />
      <select class="field" style="width:140px" bind:value={kind} aria-label="Type"><option value="">All types</option>{#each KINDS.filter((k) => k !== 'folder' && k !== 'project') as k}<option value={k}>{KIND_LABEL[k]}</option>{/each}</select>
      <select class="field" style="width:130px" value={sort} onchange={(e) => { sort = e.currentTarget.value; set({ ui: { libSort: sort } }) }} aria-label="Sort"><option value="modified">Last changed</option><option value="created">Created</option><option value="name">Name</option><option value="size">Size</option><option value="kind">Type</option></select>
      <button class="btn go" onclick={async () => newNote(folder ? { dir: (await run('node.card', { id: folder }))?.path } : {})}><Plus size={15} />New note</button></div>
    {#if chosen.length}<div class="sel2"><b>{num(chosen.length)} selected</b><button class="btn sm" onclick={move}><FolderInput size={13} />Move here</button><button class="btn sm" onclick={() => (st.dialog = { kind: 'group', group: null, rules: chosen.map((id) => ({ type: 'file', id })) })}><Layers size={13} />Make a group</button><button class="btn sm" onclick={async () => { const r = await run('export', { what: 'files', ids: chosen }); if (r) toast(`Saved to ${r.path}`, 'ok') }}>Export</button><button class="btn sm bad" onclick={del}><Trash2 size={13} />Delete</button><span class="grow"></span><button class="ib sm" aria-label="Clear the selection" onclick={() => (chosen = [])}><X size={14} /></button></div>{/if}
    <div class="scroll grow rows" bind:clientHeight={h} onscroll={(e) => (top = e.currentTarget.scrollTop)}>
      <div style:height={`${shown.length * ROW}px`} style="position:relative">
        {#each view as f, k (f.id)}{@const I = KIND_ICON[f.kind] ?? KIND_ICON.other}
          <div class="r" class:on={chosen.includes(f.id)} style:top={`${(from + k) * ROW}px`}><button class="grow row main2" onclick={(e) => click(e, f, from + k)}><span style:color={clusterColor(f.cluster ?? 0)}><I size={15} /></span><span class="cut nm">{f.name}</span><span class="cut faint dr">{dirOf(f.rel)}</span>{#if f.status === 'error'}<span class="tag" style="color:var(--bad)">Partly read</span>{/if}<span class="faint num sz">{size(f.size)}</span><span class="faint wh">{when(sort === 'created' ? f.created : f.modified)}</span></button>
            <button class="ib sm st" class:fav={f.favorite} aria-label="Favorite {f.name}" onclick={() => run('node.favorite', { id: f.id, on: !f.favorite })}><Star size={14} fill={f.favorite ? 'currentColor' : 'none'} /></button><button class="btn sm quiet go2" onclick={() => reveal(f.id)}>Show</button></div>{/each}
      </div>
      {#if !shown.length}<div class="empty">{list.length ? 'Nothing matches.' : 'Your library is empty.'}{#if !list.length}<button class="btn go" onclick={() => (st.view = 'import')}>Import files</button>{/if}</div>{/if}
    </div>
  </div>
</div>
<style>
  .lib { flex: 1; display: flex; min-width: 0; overflow: hidden } .tree { width: 210px; border-right: 1px solid var(--line); display: flex; flex-direction: column; padding: 14px 6px 8px; flex: none } .t { padding: 2px 12px 8px } .main { flex: 1; min-width: 0; display: flex; flex-direction: column }
  .f { display: flex; align-items: center; height: 29px; padding-left: calc(4px + var(--d) * 13px); border-radius: 8px; color: var(--ink2) } .f:hover { background: var(--fill) } .f.on { background: var(--fill2); color: #fff } .ch { width: 20px; height: 24px; display: grid; place-items: center; color: var(--ink3); transition: transform .2s } .ch.o { transform: rotate(90deg) } .ch.no { visibility: hidden }
  .bar { display: flex; align-items: center; gap: 8px; padding: 14px 16px 10px } h2 { font-size: 1.35em; font-weight: 620; letter-spacing: -.015em } .sel2 { display: flex; align-items: center; gap: 6px; margin: 0 14px 8px; padding: 6px 8px 6px 14px; border-radius: 11px; background: var(--fill2) }
  .rows { padding: 0 10px 10px } .r { position: absolute; left: 0; right: 0; height: 36px; display: flex; align-items: center; border-radius: 9px; padding-right: 6px } .r:hover { background: var(--fill) } .r.on { background: color-mix(in srgb, var(--accent) 18%, transparent) } .main2 { height: 100%; padding: 0 10px; gap: 11px; min-width: 0 } .nm { max-width: 46%; flex: none } .dr { flex: 1; font-size: .93em } .sz { width: 66px; text-align: right } .wh { width: 92px; text-align: right }
  .st { opacity: 0 } .st.fav { opacity: 1; color: var(--warn) } .go2 { opacity: 0 } .r:hover .st, .r:hover .go2, .st:focus-visible, .go2:focus-visible { opacity: 1 }
</style>
