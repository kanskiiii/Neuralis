<script lang="ts">
  import { say } from '../lib/i18n'
  import { ArrowUpRight, Search, TriangleAlert, Unlink, FileWarning, Sparkles, ShieldQuestion, CircleCheck, Download, History, Shuffle } from '@lucide/svelte'
  import { graph, light, loadOverview, newNote, open, st, select } from '../lib/state.svelte'
  import { clusterColor, inkColor } from '../lib/looks.svelte'
  import { KIND_ICON } from '../lib/icons'
  import { num, when, date } from '../lib/format'
  import { keyOf } from '../lib/keys'
  import { hole } from '../lib/hole'
  $effect(() => { if (st.view === 'home') void loadOverview() })
  const docs = $derived.by(() => { st.gv; return graph.nodes.filter((n) => n.id > 0) })
  const subjects = $derived.by(() => { st.gv; return [...graph.clusters].sort((a, b) => b.count - a.count) })
  const links = $derived.by(() => { st.gv; return graph.edges.filter((e) => e.kind !== 0).length })
  // Half a year of changes, one column a week, in the colours of the subjects that changed.
  const WEEK = 604800000, N = 26
  const weeks = $derived.by(() => {
    const now = Date.now(), w = Array.from({ length: N }, (_, i) => ({ from: now - (N - i) * WEEK, n: 0, by: new Map<number, number>() }))
    for (const d of docs) { const i = N - 1 - Math.floor((now - d.modified) / WEEK); if (i >= 0 && i < N) { w[i].n++; w[i].by.set(d.cluster, (w[i].by.get(d.cluster) ?? 0) + 1) } }
    const max = Math.max(1, ...w.map((x) => x.n))
    return w.map((x) => ({ ...x, h: Math.sqrt(x.n / max), parts: [...x.by].sort((a, b) => b[1] - a[1]) }))
  })
  const unread = $derived(docs.filter((d) => d.flags & 2)), alone = $derived(docs.filter((d) => d.degree === 0).length)
  const broken = $derived.by(() => { st.gv; return graph.broken })
  const recent = $derived((st.overview.recent.length ? st.overview.recent : st.overview.modified).slice(0, 6))
  // One older document a day, so what you once wrote comes back. The arrow button picks another.
  let turn = $state(0)
  const past = $derived.by(() => { const now = Date.now(), l = docs.filter((d) => [0, 2, 3, 5].includes(d.kind) && now - d.modified > 30 * 864e5); return l.length ? l[(Math.floor(now / 864e5) * 7919 + turn * 104729) % l.length] : null })
  const insights = (t: string) => { st.insTab = t; st.view = 'insights' }
</script>
<div class="h">
  <div class="scroll left">
    <h1>{#if docs.length}{say(docs.length, 'document', 'documents')}<br /><span>{subjects.length ? `in ${say(subjects.length, 'subject', 'subjects')}, ${say(links, 'connection', 'connections')}` : 'waiting to find each other'}</span>{:else}Nothing here yet<br /><span>Your brain grows from your documents</span>{/if}</h1>
    {#if docs.length}
      <button class="find" onclick={() => (st.palette = 'search')}><Search size={17} /><span class="grow">Search everything</span><kbd>{keyOf('search')}</kbd></button>
      <section><h2>{st.overview.recent.length ? 'Continue' : 'Changed lately'}</h2>
        {#each recent as f (f.id)}{@const I = KIND_ICON[f.kind] ?? KIND_ICON.other}<button class="d" onclick={() => open(f.id, f.name)} title={f.rel}><span class="ic" style:color={inkColor(graph.get(f.id)?.cluster ?? 0)}><I size={16} /></span><span class="cut grow">{f.name}</span><span class="faint">{when(f.ts ?? f.opened ?? f.modified ?? graph.get(f.id)?.modified ?? 0)}</span></button>{/each}</section>
      {#if past}<section><h2>Worth another look</h2><div class="past"><button class="d grow" onclick={() => open(past.id, past.name)}><span class="ic" style:color={inkColor(past.cluster)}><History size={16} /></span><span class="cut grow">{past.name}</span><span class="faint">{when(past.modified)}</span></button><button class="ib sm" title="Another one" aria-label="Another one" onclick={() => turn++}><Shuffle size={14} /></button></div></section>{/if}
      <section><h2>Needs attention</h2>
        {#if st.approvals.length}<button class="d" onclick={() => { st.conv = st.approvals[0].conv; st.view = 'ai' }}><span class="ic warn"><ShieldQuestion size={16} /></span><span class="grow">{say(st.approvals.length, 'AI step waits for your approval', 'AI steps wait for your approval')}</span></button>{/if}
        {#if st.proposals}<button class="d" onclick={() => insights('review')}><span class="ic ai"><Sparkles size={16} /></span><span class="grow">{say(st.proposals, 'suggestion to review', 'suggestions to review')}</span></button>{/if}
        {#if broken}<button class="d" onclick={() => insights('gaps')}><span class="ic bad"><Unlink size={16} /></span><span class="grow">{say(broken, 'link leads to a missing note', 'links lead to a missing note')}</span></button>{/if}
        {#if unread.length}<button class="d" onclick={() => { st.view = 'universe'; select(unread[0].id, { fly: true }) }}><span class="ic bad"><FileWarning size={16} /></span><span class="grow">{say(unread.length, 'file could not be read completely', 'files could not be read completely')}</span></button>{/if}
        {#if alone}<button class="d" onclick={() => insights('gaps')}><span class="ic"><TriangleAlert size={16} /></span><span class="grow">{say(alone, 'document has no connection', 'documents have no connection')}</span></button>{/if}
        {#if !st.approvals.length && !st.proposals && !broken && !unread.length && !alone}<p class="ok"><CircleCheck size={16} />Everything is connected and readable.</p>{/if}</section>
    {:else}<p class="lead">Every document you add becomes a point of light. Links, tags, folders and shared meaning connect them, and the brain takes its shape from that.</p>
      <div class="row"><button class="btn go lg" onclick={() => (st.view = 'import')}><Download size={16} />Import files</button><button class="btn lg" onclick={() => newNote()}>Write a note</button></div>{/if}
  </div>
  <div class="hole" use:hole={st.view === 'home'}><button class="btn glass pill enter" onclick={() => (st.view = 'universe')}>Open the brain<ArrowUpRight size={15} /></button></div>
  {#if docs.length}
    <div class="glass strip">
      <div class="wk"><h2>Half a year of changes</h2><div class="bars">{#each weeks as w}<div class="b" title="{date(w.from)} and the week after: {say(w.n, 'document', 'documents')}"><span style:height={`${w.h * 100}%`}>{#each w.parts.slice(0, 8) as [c, n]}<i style:flex={n} style:background={clusterColor(c)}></i>{/each}</span></div>{/each}</div></div>
      <div class="sb"><h2>Subjects</h2><div class="flow">{#each subjects.slice(0, 14) as c (c.id)}<button style:flex={`${Math.max(1, Math.sqrt(c.count))} 1 auto`} style:--c={clusterColor(c.id)} title="{c.label}: {say(c.count, 'document', 'documents')}" onclick={() => { st.view = 'universe'; setTimeout(() => light(`c${c.id}`), 60) }}><span class="cut">{c.label}</span><b class="num">{num(c.count)}</b></button>{/each}</div></div>
    </div>{/if}
</div>
<style>
  .h { flex: 1; display: grid; grid-template: minmax(0, 1fr) auto / minmax(330px, 400px) minmax(0, 1fr); gap: 10px; min-width: 0; pointer-events: none } .h > * { pointer-events: auto } .left { padding: 30px 12px 12px 26px; display: flex; flex-direction: column; gap: 24px }
  h1 { font-size: 34px; font-weight: 600; letter-spacing: -.035em; line-height: 1.12; font-variant-numeric: tabular-nums } h1 span { font-size: 17px; font-weight: 440; letter-spacing: -.01em; color: var(--ink2) } h2 { font-size: 1em; font-weight: 580; color: var(--ink2); margin-bottom: 6px } section { display: grid } .lead { font-size: 15.5px; line-height: 1.6; color: var(--ink2); max-width: 38ch } .lg { height: 38px; padding: 0 17px; border-radius: 12px }
  .past { display: flex; align-items: center; gap: 12px; min-width: 0; margin-right: -10px }
  .find { display: flex; align-items: center; gap: 11px; height: 44px; padding: 0 14px; border-radius: 99px; background: linear-gradient(180deg, rgba(255,255,255,.15), rgba(255,255,255,.07)); box-shadow: var(--rim); color: var(--ink2); transition: background .2s } .find:hover { background: rgba(255,255,255,.13); color: #fff }
  .d { display: flex; align-items: center; gap: 11px; min-height: 35px; padding: 0 10px; margin: 0 -10px; border-radius: 10px; min-width: 0; transition: background .15s } .d:hover { background: rgba(255,255,255,.08) } .d .faint { font-size: .92em; white-space: nowrap } .ic { display: grid; color: var(--ink2) } .warn { color: var(--warn) } .bad { color: var(--ink) } .ai { color: #b894ff } .ok { display: flex; gap: 9px; align-items: center; color: var(--ink2); min-height: 35px } .ok :global(svg) { color: var(--good) }
  .hole { position: relative; min-width: 0; pointer-events: none } .enter { position: absolute; right: 8px; top: 8px; height: 36px; padding: 0 13px 0 17px; pointer-events: auto }
  .strip { grid-column: 1 / -1; display: grid; grid-template-columns: minmax(0, 5fr) minmax(0, 6fr); gap: 26px; padding: 15px 20px 17px }
  .bars { display: flex; gap: 4px; height: 78px } .b { flex: 1; display: flex; align-items: flex-end; border-radius: 4px; background: linear-gradient(transparent 60%, rgba(255,255,255,.04)) } .b span { width: 100%; display: flex; flex-direction: column-reverse; border-radius: 4px; overflow: hidden; min-height: 2px; background: rgba(255,255,255,.12); opacity: .92; transition: opacity .2s, height .7s var(--ease) } .b:hover span { opacity: 1 }
  .flow { display: flex; flex-wrap: wrap; gap: 5px; max-height: 78px; overflow: hidden } .flow button { display: flex; align-items: center; justify-content: space-between; gap: 9px; height: 36px; min-width: 0; max-width: 240px; padding: 0 11px; border-radius: 10px; background: color-mix(in srgb, var(--c) 24%, rgba(255,255,255,.05)); box-shadow: var(--rim), inset 0 0 0 1px color-mix(in srgb, var(--c) 34%, transparent); transition: background .2s, transform .45s var(--spring) } .flow button:hover { background: color-mix(in srgb, var(--c) 34%, transparent) } .flow button:active { transform: scale(.96) } .flow b { font-weight: 600; color: color-mix(in oklab, var(--c) 52%, #fff) }
  @media (max-height: 720px) { .strip .bars, .flow { height: 44px; max-height: 40px } h1 { font-size: 27px } .left { padding-top: 16px; gap: 15px } }
</style>
