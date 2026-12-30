<script lang="ts">
  import { pop } from '../lib/move'
  import { Plus, Pin, Folder, EllipsisVertical, ChevronRight, Orbit } from '@lucide/svelte'
  import { folderColor, graph, light, open, reveal, run, sections, set, st, type Section } from '../lib/state.svelte'
  import { KINDS } from '../lib/graph'
  import { clusterColor } from '../lib/looks.svelte'
  import { GROUP_ICON, KIND_ICON } from '../lib/icons'
  import { num, size, when } from '../lib/format'
  // Column by column, from the vertebrae outwards: a group or folder, what is inside it, and so on.
  // A vertebra out of dots: the body, two side processes and the nerves that leave it.
  const DOTS = Array.from({ length: 66 }, (_, i) => { const a = i * 2.4, r = Math.sqrt((i + 0.5) / 38), t = (i - 38) / 28, s = i % 2 ? 1 : -1; return i < 38 ? [32 + 11 * r * Math.cos(a), 17 + 7.5 * r * Math.sin(a), 1.05 - r * 0.35] : i < 52 ? [32 + s * (11 + t * 18), 14 - t * 9 + (i % 3) - 1, 0.7] : [32 + s * (4 + t * 27), 19 + t * t * 14 + (i % 3) * 0.6, 0.55] })
  let path: string[] = $state([]) // g1 (group), f-12 (folder), d34 (document)
  const list = $derived(sections())
  const col = (s: Section) => s.color || folderColor(s.id)
  const most = $derived(Math.max(1, ...list.map((s) => s.files.length)))
  let begun = false
  $effect(() => { if (!begun && list.length) { begun = true; if (!path.length) path = [list[0].key] } })
  const kids = $derived.by(() => { st.gv; const m = new Map<number, any[]>(); graph.nodes.forEach((n) => (m.get(n.folder) ?? m.set(n.folder, []).get(n.folder)!).push(n)); m.forEach((l) => l.sort((a, b) => +(b.id < 0) - +(a.id < 0) || a.name.localeCompare(b.name))); return m })
  function inside(key: string) {
    const id = +key.slice(1)
    if (key[0] === 'f') return { name: graph.get(id)?.name ?? '', groups: [] as any[], nodes: kids.get(id) ?? [] }
    const g = st.groups.find((x) => x.id === id)
    return { name: g?.name ?? '', groups: st.groups.filter((x) => x.parent === id && !x.hidden), nodes: (g?.files ?? []).map((f) => graph.get(f)).filter((n): n is NonNullable<typeof n> => !!n).sort((a, b) => a.name.localeCompare(b.name)) }
  }
  const cols = $derived.by(() => { st.gv; return path.filter((k) => k[0] !== 'd').map((k) => ({ k, ...inside(k) })) })
  const doc = $derived(path.at(-1)?.[0] === 'd' ? +path.at(-1)!.slice(1) : 0)
  let card: any = $state(null)
  $effect(() => { const id = doc; card = null; if (id) void run('node.card', { id }).then((c) => id === doc && (card = c)) })
  let strip: HTMLElement
  function pick(depth: number, key: string) {
    path = [...path.slice(0, depth), key]
    setTimeout(() => strip?.scrollTo({ left: 9999, behavior: st.s.appearance.reducedMotion ? 'auto' : 'smooth' }), 30)
  }
  const show = (key: string) => { if (st.lit.length !== 1 || st.lit[0] !== key) light(key); st.view = 'universe'; setTimeout(() => light(key), 80) }
  // Reordering uses the pointer directly: the desktop window reserves native drag and drop for files.
  let drag = $state({ id: 0, y: 0, over: 0, on: false }), menu = $state(0)
  function down(e: PointerEvent, s: Section) { if (s.group && !e.button) drag = { id: s.id, y: e.clientY, over: 0, on: false } }
  async function up() {
    if (drag.on && drag.over && drag.over !== drag.id) {
      const g = st.groups.find((x) => x.id === drag.id)!, o = st.groups.find((x) => x.id === drag.over)!
      const ids = st.groups.filter((x) => x.id !== g.id && x.parent === o.parent).map((x) => x.id)
      ids.splice(ids.indexOf(o.id), 0, g.id)
      if (g.parent !== o.parent) await run('group.save', { id: g.id, parent: o.parent })
      await run('group.order', { ids })
    }
    setTimeout(() => (drag = { id: 0, y: 0, over: 0, on: false }))
  }
</script>
<svelte:window onpointerup={up} onpointermove={(e) => { if (drag.id && Math.abs(e.clientY - drag.y) > 5) { drag.on = true; drag.over = +((document.elementFromPoint(e.clientX, e.clientY) as HTMLElement)?.closest<HTMLElement>('[data-g]')?.dataset.g ?? 0) } }} onclick={() => (menu = 0)} />
<div class="glass sheet sp">
  <div class="col spine">
    <div class="hd"><h2 class="grow">Spine</h2><button class="btn sm" onclick={() => (st.dialog = { kind: 'group', group: null })}><Plus size={14} />New group</button></div>
    <div class="scroll grow bones">
      {#each list as s, i (s.key)}
        {@const Icon = s.group ? (GROUP_ICON[s.group.icon] ?? GROUP_ICON.circle) : Folder}
        <div class="bone" class:on={path[0] === s.key} class:rest={path.length && path[0] !== s.key} class:over={drag.on && drag.over === s.id && !!s.group} data-g={s.group ? s.id : undefined} style:--c={col(s)} style:--d={s.depth} style:--n={Math.sqrt(s.files.length / most)}>
          <i class="cord" class:first={i === 0} class:last={i === list.length - 1}></i>
          <svg class="v" viewBox="0 0 64 34" aria-hidden="true">{#each DOTS as [x, y, r]}<circle cx={x} cy={y} {r} />{/each}</svg>
          <button class="name" onpointerdown={(e) => down(e, s)} onclick={() => !drag.on && pick(0, s.key)}><span class="row"><span class="ic"><Icon size={14} /></span><b class="cut">{s.name}</b>{#if s.group?.pinned}<Pin size={11} />{/if}</span><span class="faint num">{num(s.files.filter((f) => f > 0).length)} documents</span></button>
          <button class="ib sm act" title="Show in the brain" aria-label="Show {s.name} in the brain" onclick={() => show(s.key)}><Orbit size={14} /></button>
          <button class="ib sm act" aria-label="Options for {s.name}" onclick={(e) => { e.stopPropagation(); s.group ? (st.dialog = { kind: 'group', group: s.group }) : (menu = menu === i + 1 ? 0 : i + 1) }}><EllipsisVertical size={14} /></button>
          {#if menu === i + 1}<div class="glass over drop" transition:pop={{ ms: 220 }}><button class="item" onclick={() => (st.dialog = { kind: 'group', group: null, from: s })}>Make it a group</button><button class="item" onclick={() => set({ spine: { hidden: [...(st.s.spine.hidden ?? []), s.key] } })}>Hide from the spine</button></div>{/if}
        </div>
      {:else}<div class="empty"><p>Your folders and groups form the spine.<br />Import a folder or create a group to grow it.</p><button class="btn go" onclick={() => (st.view = 'import')}>Import a folder</button></div>{/each}
    </div>
  </div>
  <div class="strip" bind:this={strip}>
    {#each cols as c, i (c.k)}
      <div class="col side"><div class="hd2"><b class="cut grow">{c.name}</b><span class="faint num">{num(c.nodes.length + c.groups.length)}</span></div>
        <div class="scroll grow">
          {#each c.groups as g (g.id)}{@const I = GROUP_ICON[g.icon] ?? GROUP_ICON.circle}<button class="r" class:on={path[i + 1] === 'g' + g.id} onclick={() => pick(i + 1, 'g' + g.id)}><span class="ic" style:color={g.color}><I size={15} /></span><span class="cut grow">{g.name}</span><ChevronRight size={13} /></button>{/each}
          {#each c.nodes.slice(0, 1500) as n (n.id)}{@const I = KIND_ICON[KINDS[n.kind]]}{@const k = n.id < 0 ? 'f' + n.id : 'd' + n.id}
            <button class="r" class:on={path[i + 1] === k} onclick={() => pick(i + 1, k)} ondblclick={() => n.id > 0 && open(n.id, n.name)}><span class="ic" style:color={n.id < 0 ? folderColor(n.id) : clusterColor(n.cluster)}><I size={15} /></span><span class="cut grow">{n.name}</span>{#if n.id < 0}<ChevronRight size={13} />{/if}</button>
          {:else}{#if !c.groups.length}<p class="faint none">Empty</p>{/if}{/each}
          {#if c.nodes.length > 1500}<p class="faint none">{num(c.nodes.length - 1500)} more. Files shows them all.</p>{/if}
        </div></div>
    {/each}
    {#if doc}{@const n = graph.get(doc)}{#if n}<div class="col card">{#key doc}<div class="in"><h3>{n.name}</h3>{#if card}{#if card.summary || card.preview}<p>{card.summary || card.preview}</p>{/if}{#if card.tags?.length}<div class="tags">{#each card.tags.slice(0, 10) as t}<span class="tag">#{t}</span>{/each}</div>{/if}<dl><dt>Subject</dt><dd>{card.cluster || '–'}</dd><dt>Changed</dt><dd>{when(card.modified)}</dd><dt>Size</dt><dd>{size(card.size)}</dd><dt>Connections</dt><dd>{num(card.degree)}</dd></dl>{/if}
      <div class="row"><button class="btn go" onclick={() => open(doc, n.name)}>Open</button><button class="btn" onclick={() => { st.view = 'universe'; reveal(doc) }}>Show in the brain</button></div></div>{/key}</div>{/if}
    {:else if !path.length && list.length}<div class="empty grow"><p>Choose a vertebra to see what it carries.</p></div>{/if}
  </div>
</div>
<style>
  .sp { flex: 1; display: flex; min-width: 0; overflow: hidden } .col { display: flex; flex-direction: column; min-height: 0 } .spine { width: 340px; flex: none; border-right: 1px solid var(--line) } .hd { display: flex; align-items: center; padding: 16px 14px 10px 20px } h2 { font-size: 1.35em; font-weight: 600; letter-spacing: -.02em }
  .bones { padding: 6px 10px 30px } .bone { position: relative; display: flex; align-items: center; height: 54px; padding-left: calc(86px + var(--d) * 12px); padding-right: 4px; border-radius: 13px; transition: opacity .25s, background .2s } .bone:hover { background: var(--fill) } .bone.on { background: rgba(255,255,255,.10) } .rest { opacity: .62 } .rest:hover { opacity: 1 } .over { box-shadow: inset 0 2px 0 #fff }
  .cord { position: absolute; left: 41px; top: 0; bottom: 0; width: 4px; border-radius: 4px; background: linear-gradient(90deg, rgba(255,255,255,.05), color-mix(in srgb, var(--c) 60%, #fff 10%), rgba(255,255,255,.05)); opacity: .55 } .first { top: 50% } .last { bottom: 50% }
  .v { position: absolute; left: 11px; width: 64px; height: 34px; overflow: visible } .v circle { fill: var(--c) } .v circle:nth-child(3n) { fill: color-mix(in srgb, var(--c) 60%, #fff) } .on .v { filter: drop-shadow(0 0 7px var(--c)) }
  .name { flex: 1; min-width: 0; display: grid; gap: 1px; height: 100%; align-content: center } .name b { font-weight: 540 } .name .faint { font-size: .9em } .row { min-width: 0 } .ic { display: grid; flex: none } .name .ic { color: oklch(from var(--c) max(l, .66) c h) } .act { opacity: 0 } .bone:hover .act, .act:focus-visible { opacity: 1 } .drop { position: absolute; right: 4px; top: 46px; z-index: 9; padding: 5px; width: 180px; border-radius: 13px }
  .strip { flex: 1; min-width: 0; display: flex; overflow-x: auto } .side { width: 250px; flex: none; border-right: 1px solid var(--line); animation: s .32s var(--ease) } @keyframes s { from { opacity: 0; transform: translateX(-14px) } } .hd2 { display: flex; gap: 8px; padding: 19px 14px 10px 16px } .hd2 b { font-weight: 580 } .side .scroll { padding: 0 7px 14px } .none { padding: 8px 10px }
  .r { display: flex; align-items: center; gap: 9px; width: 100%; height: 31px; padding: 0 9px; border-radius: 9px; color: var(--ink2); content-visibility: auto; contain-intrinsic-size: 31px } .r:hover { background: var(--fill); color: var(--ink) } .r.on { background: rgba(255,255,255,.13); color: #fff } .r > :global(svg) { color: var(--ink3); flex: none }
  .card { flex: 1; min-width: 300px; overflow: auto } .in { display: grid; gap: 14px; padding: 44px 34px; max-width: 520px; animation: s .32s var(--ease) } h3 { font-size: 23px; font-weight: 600; letter-spacing: -.025em; line-height: 1.2; overflow-wrap: anywhere } .in p { color: var(--ink2); line-height: 1.6; display: -webkit-box; -webkit-line-clamp: 9; -webkit-box-orient: vertical; overflow: hidden } .tags { display: flex; flex-wrap: wrap; gap: 5px } dl { display: grid; grid-template-columns: auto 1fr; gap: 5px 22px; margin: 0 } dt { color: var(--ink3) } dd { margin: 0 }
</style>
