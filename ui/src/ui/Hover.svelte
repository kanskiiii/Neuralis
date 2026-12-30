<script lang="ts">
  import { rpc } from '../lib/api'
  import { EDGE_LABEL, KINDS, KIND_LABEL } from '../lib/graph'
  import { graph, st } from '../lib/state.svelte'
  import { clusterColor } from '../lib/looks.svelte'
  import { KIND_ICON } from '../lib/icons'
  import { date, dirOf, size, num } from '../lib/format'
  import { lens } from '../lib/lens'
  let card: any = $state(null)
  let t = 0
  const n = $derived(graph.get(st.hover.id))
  $effect(() => {
    const id = st.hover.id
    card = null
    clearTimeout(t)
    t = window.setTimeout(() => rpc('node.card', { id }).then((c) => id === st.hover.id && (card = c)).catch(() => {}), 90)
    return () => clearTimeout(t)
  })
  const left = $derived(st.hover.x + 350 > innerWidth - (st.studio || (st.panels.right && st.sel) ? st.sizes.right + 20 : 0) ? st.hover.x - 338 : st.hover.x + 20)
  const top = $derived(Math.min(Math.max(12, st.hover.y - 30), innerHeight - 330))
</script>
{#if n}
  {@const K = KINDS[n.kind]}{@const I = KIND_ICON[K]}
  <div class="glass card" use:lens={{ bezel: 20, depth: 50, blur: 9 }} style:left={`${left}px`} style:top={`${top}px`}>
    <div class="row"><span class="ic" style:color={clusterColor(n.cluster)}><I size={17} /></span><b class="cut grow">{n.name}</b></div>
    <div class="faint sub cut">{KIND_LABEL[K]}{#if card?.cluster}, {card.cluster}{/if}</div>
    {#if card}
      {#if card.summary}<p class="sum">{card.summary}</p><span class="faint sub">Summary by {card.summary_by}</span>
      {:else if card.preview}<p>{card.preview}</p>{/if}
      {#if card.tags?.length}<div class="tags">{#each card.tags.slice(0, 7) as t}<span class="tag">#{t}</span>{/each}</div>{/if}
      <dl><dt>Created</dt><dd>{date(card.created)}</dd><dt>Changed</dt><dd>{date(card.modified)}</dd><dt>Size</dt><dd>{size(card.size)}</dd><dt>Folder</dt><dd class="cut" title={card.path}>{dirOf(card.path)}</dd></dl>
      <div class="con"><b class="num">{num(card.degree)}</b> connections{#each Object.entries(card.counts).slice(0, 4) as [k, v]}<span class="faint">{v} {EDGE_LABEL[k].toLowerCase()}</span>{/each}</div>
    {/if}
  </div>
{/if}
<style>
  .card { position: fixed; width: 318px; padding: 14px 16px; z-index: 35; pointer-events: none; animation: in .22s var(--ease); display: grid; gap: 7px; background: linear-gradient(180deg, rgba(var(--pane), calc(var(--glass) + .08)), rgba(var(--pane), calc(var(--glass) + .22))) } @keyframes in { from { opacity: 0; transform: translateY(6px) scale(.98) } }
  .ic { display: grid } b { font-weight: 600 } .sub { font-size: .9em; margin-top: -5px } p { color: #d3ddec; font-size: .95em; line-height: 1.5; display: -webkit-box; -webkit-line-clamp: 4; -webkit-box-orient: vertical; overflow: hidden } .sum { -webkit-line-clamp: 6 }
  .tags { display: flex; flex-wrap: wrap; gap: 4px } dl { display: grid; grid-template-columns: auto 1fr; gap: 2px 14px; margin: 2px 0 0; font-size: .92em } dt { color: var(--ink3) } dd { margin: 0; color: var(--ink2) } .con { font-size: .92em; display: flex; flex-wrap: wrap; gap: 3px 10px; padding-top: 7px; border-top: 1px solid var(--line) }
</style>
