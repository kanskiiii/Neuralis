<script lang="ts">
  import { slide } from 'svelte/transition'
  import { ChevronRight, Eye, EyeOff, Waypoints, FoldVertical, UnfoldVertical } from '@lucide/svelte'
  import { EDGE_LABEL, EDGES } from '../lib/graph'
  import { engine, focus, graph, light, select, set, st, toggleCluster } from '../lib/state.svelte'
  import { clusterColor, FAMILY, FAMILY_INFO, FAMILY_OF } from '../lib/looks.svelte'
  import { num } from '../lib/format'
  import { lens } from '../lib/lens'
  import Toggle from './Toggle.svelte'
  let open = $state(st.s.ui.legend ?? false), tab: 'links' | 'subjects' = $state('subjects'), more = $state('')
  const g = $derived(st.s.graph)
  const DASH: Record<string, string> = { reference: '8 3', tag: '5 3', similar: '1.5 3', suggested: '4 3' }
  const counts = $derived.by(() => { st.gv; const k = Array(EDGES.length).fill(0); graph.edges.forEach((e) => k[e.kind]++); return k })
  const count = (f: string) => { st.gv; void g.show; void g.recentDays; void st.stats.links; return FAMILY_INFO[f].kinds.length ? EDGES.reduce((s, _, i) => s + (FAMILY[FAMILY_OF[i]] === f ? counts[i] : 0), 0) : (engine.u?.families[FAMILY.indexOf(f as any)] ?? 0) }
  const keys = (f: string) => (FAMILY_INFO[f].kinds.length ? FAMILY_INFO[f].kinds : [f])
  const shown = (f: string) => keys(f).some((k) => g.show[k] !== false)
  const flip = (f: string) => { const v = !shown(f); set({ graph: { show: Object.fromEntries(keys(f).map((k) => [k, v])) } }) }
  const subjects = $derived.by(() => { st.gv; return [...graph.clusters].sort((a, b) => b.count - a.count) })
  const docs = $derived.by(() => { st.gv; return graph.nodes.filter((n) => n.id > 0) })
  const links = $derived.by(() => { st.gv; return graph.edges.filter((e) => e.kind !== 0).length })
  const best = $derived([...docs].sort((a, b) => b.degree - a.degree).slice(0, 5).filter((n) => n.degree > 0))
  const most = $derived(subjects[0]?.count ?? 1)
</script>
<div class="glass k" class:open use:lens={{ bezel: 16, depth: 30, blur: 9 }}>
  <div class="hd"><button class="tt" aria-expanded={open} onclick={() => { open = !open; set({ ui: { legend: open } }) }}><Waypoints size={15} />{#if !open}Subjects{/if}<ChevronRight size={14} /></button>
    {#if open}<span class="grow"></span><div class="seg"><button class:on={tab === 'subjects'} onclick={() => (tab = 'subjects')}>Subjects</button><button class:on={tab === 'links'} onclick={() => (tab = 'links')}>Connections</button></div>{/if}</div>
  {#if open}
    <div class="scroll bd" transition:slide={{ duration: matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 320 }}>
      {#if tab === 'links'}
        {#each FAMILY as f, i}{@const I = FAMILY_INFO[f]}
          <div class="r" class:off={!shown(f)} role="group" onpointerenter={() => engine.u?.highlight(i)} onpointerleave={() => engine.u?.highlight(-1)}>
            <label class="sw" style:--c={g.linkColors[f]} title="Change this colour"><input type="color" aria-label="Colour of {I.name}" value={g.linkColors[f]} oninput={(e) => set({ graph: { linkColors: { [f]: e.currentTarget.value } } })} /></label>
            <button class="grow col" disabled={!I.kinds.length} onclick={() => (more = more === f ? '' : f)}><span class="row nm">{I.name}{#if I.kinds.length}<i class:o={more === f}><ChevronRight size={12} /></i>{/if}</span><span class="faint ab">{I.about}</span></button>
            <span class="num faint">{num(count(f))}</span>
            <button class="ib sm" aria-label="{shown(f) ? 'Hide' : 'Show'} {I.name}" onclick={() => flip(f)}>{#if shown(f)}<Eye size={14} />{:else}<EyeOff size={14} />{/if}</button>
          </div>
          {#if more === f}{#each I.kinds as k}<div class="s"><svg width="26" height="8"><line x1="1" y1="4" x2="25" y2="4" stroke={g.linkColors[f]} stroke-width="1.8" stroke-dasharray={DASH[k]} /></svg><span class="grow">{EDGE_LABEL[k]}</span><span class="faint num">{num(counts[EDGES.indexOf(k as any)])}</span><Toggle on={g.show[k] !== false} label={EDGE_LABEL[k]} set={(v) => set({ graph: { show: { [k]: v } } })} /></div>{/each}{/if}
        {/each}
      {:else}
        <div class="sum"><div><b class="num">{num(docs.length)}</b><span class="faint">documents</span></div><div><b class="num">{num(links)}</b><span class="faint">connections</span></div><div><b class="num">{(docs.length ? (2 * links) / docs.length : 0).toFixed(1)}</b><span class="faint">each</span></div></div>
        {#each subjects as c (c.id)}{@const on = st.lit.includes(`c${c.id}`)}
          <div class="r sub" class:off={st.lit.length > 0 && !on}><button class="grow row" title="Show only this subject. Hold Ctrl for several." onclick={(e) => light(`c${c.id}`, e.ctrlKey || e.metaKey)}><span class="dot" style:--c={clusterColor(c.id)}></span><span class="cut grow">{c.label}</span><u style:width={`${Math.max(4, (c.count / most) * 54)}px`} style:background={clusterColor(c.id)}></u><span class="faint num ct">{num(c.count)}</span></button>
            <button class="ib sm" title={st.collapsed.includes(c.id) ? 'Spread out again' : 'Draw as one point'} aria-label="{st.collapsed.includes(c.id) ? 'Expand' : 'Collapse'} {c.label}" onclick={() => toggleCluster(c.id)}>{#if st.collapsed.includes(c.id)}<UnfoldVertical size={13} />{:else}<FoldVertical size={13} />{/if}</button></div>
        {:else}<p class="faint em">Subjects appear once a few documents belong together.</p>{/each}
        {#if best.length}<h4>Best connected</h4>{#each best as n (n.id)}<button class="r bc" onclick={() => select(n.id, { fly: true })}><span class="dot" style:--c={clusterColor(n.cluster)}></span><span class="cut grow">{n.name}</span><span class="faint num ct">{num(n.degree)}</span></button>{/each}{/if}
        {#if st.lit.length}<button class="btn sm" onclick={() => { st.lit = []; focus(); engine.u?.home() }}>Show everything</button>{/if}
      {/if}
    </div>
  {/if}
</div>
<style>
  .k { width: max-content; interpolate-size: allow-keywords; transition: width var(--t) var(--ease); overflow: hidden; border-radius: 17px; animation: i .4s var(--ease) } .open { width: 286px } .sum { display: grid; grid-template-columns: 1fr 1.2fr .7fr; gap: 6px; padding: 6px 10px 10px } .sum div { display: grid; line-height: 1.25 } .sum b { font-size: 1.35em; font-weight: 600; letter-spacing: -.02em } .sum .faint { font-size: .86em } h4 { font-weight: 560; color: var(--ink2); padding: 12px 10px 4px } .bc { width: 100%; min-height: 28px; padding: 0 8px 0 10px } @keyframes i { from { opacity: 0; transform: translateY(10px) } } .hd { display: flex; align-items: center; padding: 5px } .tt { display: flex; align-items: center; gap: 7px; height: 30px; padding: 0 9px; border-radius: 12px; color: var(--ink2); font-weight: 520 } .tt:hover { background: var(--fill); color: #fff } .tt :global(svg:last-child) { transition: rotate var(--t) var(--ease) } .open .tt :global(svg:last-child) { rotate: 90deg }
  .bd { padding: 2px 6px 7px; overflow-x: hidden; grid-template-columns: minmax(0, 1fr); max-height: min(62vh, 560px); display: grid; gap: 1px } .r { display: flex; align-items: center; gap: 10px; padding: 5px 4px 5px 9px; border-radius: 11px; transition: opacity .2s, background .15s } .r:hover { background: var(--fill) } .off > :not(:last-child) { opacity: .4 }
  .sw { position: relative; width: 22px; height: 22px; display: grid; place-items: center; flex: none } .sw::before { content: ''; width: 20px; height: 4px; border-radius: 9px; background: var(--c); box-shadow: 0 0 10px var(--c) } .sw input { position: absolute; inset: 0; opacity: 0; width: 100% } .sw:focus-within { outline: 2px solid #fff; border-radius: 6px }
  .nm { gap: 4px; font-weight: 520 } .nm i { display: grid; color: var(--ink3); transition: rotate .2s } .nm .o { rotate: 90deg } .ab { font-size: .86em; line-height: 1.25 } .s { display: flex; align-items: center; gap: 10px; padding: 3px 8px 3px 41px; min-height: 28px; font-size: .95em; color: var(--ink2) } .sub { padding: 1px 4px 1px 10px } .sub .row { min-height: 27px; gap: 9px } .sub u { height: 3px; border-radius: 9px; opacity: .75 } .ct { min-width: 30px; text-align: right } .em { padding: 6px 10px 10px }
</style>
