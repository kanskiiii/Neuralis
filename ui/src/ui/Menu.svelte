<script lang="ts">
  import { graph, newNote, open, reveal, run, select, st, arrange, toggleCluster, ask } from '../lib/state.svelte'
  let { id, x, y, close }: { id: number; x: number; y: number; on?: boolean; close: () => void } = $props()
  const n = $derived(graph.get(id))
  const c = $derived(n ? graph.clusterOf.get(n.cluster) : undefined)
  const go = (f: () => unknown) => () => { close(); f() }
</script>
<svelte:window onpointerdown={(e) => !(e.target as HTMLElement).closest('.ctx') && close()} />
<div class="glass ctx" style:left={`${Math.min(x, innerWidth - 230)}px`} style:top={`${Math.min(y, innerHeight - 300)}px`}>
  {#if n}
    <div class="cap cut t">{n.name}</div>
    {#if id > 0}<button class="item" onclick={go(() => open(id))}>Open</button>{/if}
    <button class="item" onclick={go(() => reveal(id))}>Fly to it</button>
    <button class="item" onclick={go(() => { select(id); st.palette = 'connect' })}>Connect to…</button>
    <button class="item" onclick={go(() => newNote(id > 0 ? { link: id } : { dir: '' }))}>New linked note</button>
    <button class="item" onclick={go(() => (st.dialog = { kind: 'askabout', id, name: n.name }))}>Ask the assistant about it</button>
    {#if id > 0}<button class="item" onclick={go(() => run('node.favorite', { id, on: !(n.flags & 1) }))}>{n.flags & 1 ? 'Remove from favorites' : 'Add to favorites'}</button>{/if}
    {#if c}<button class="item" onclick={go(() => toggleCluster(c.id))}>{st.collapsed.includes(c.id) ? 'Expand' : 'Collapse'} “{c.label}”</button>{/if}
    <button class="item" onclick={go(() => run('file.reveal', { id }))}>Show in its folder</button>
  {:else}
    <button class="item" onclick={go(() => newNote())}>New note</button>
    <button class="item" onclick={go(() => (st.view = 'import'))}>Import files</button>
    <button class="item" onclick={go(() => run('graph.recluster'))}>Find subjects again</button>
    <button class="item" onclick={go(async () => { if (await ask('Rearrange the brain?', 'Every document gets a new place, grouped by subject. Your files are not touched.', 'Rearrange')) { await run('graph.rebalance'); await arrange() } })}>Rearrange the brain</button>
    {#if st.collapsed.length}<button class="item" onclick={go(() => { st.collapsed = []; void arrange() })}>Expand all subjects</button>{/if}
  {/if}
</div>
<style>.ctx { position: fixed; z-index: 60; width: 220px; padding: 6px; border-radius: 14px; background: rgba(16,21,33,.84); animation: a .16s var(--ease) } @keyframes a { from { opacity: 0; transform: scale(.96) } } .t { padding: 5px 10px 6px } .item { min-height: 30px }</style>
