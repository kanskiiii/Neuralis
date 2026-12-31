<script lang="ts">
  import { Search, Files, Clock, Radar, Sparkles, SquareTerminal, Download, Settings, PenLine, LayoutDashboard, Waypoints, ListTree, Star, ArrowDownToLine } from '@lucide/svelte'
  import { win, desktop } from '../lib/api'
  import { keyOf } from '../lib/keys'
  import { newNote, open, st } from '../lib/state.svelte'
  import { KIND_ICON } from '../lib/icons'
  import { lens } from '../lib/lens'
  import { install, up } from '../lib/update.svelte'
  import BrainMark from './BrainMark.svelte'

  const MAIN = [
    { v: 'home', n: 'Dashboard', i: LayoutDashboard, k: 'dash' }, { v: 'universe', n: 'Brain', i: BrainMark, k: 'universe' }, { v: 'graph', n: 'Graph', i: Waypoints, k: 'graph' },
    { v: 'spine', n: 'Spine', i: ListTree, k: 'spine' }, { v: 'library', n: 'Files', i: Files, k: 'library' }, { v: 'ai', n: 'Assistant', i: Sparkles, k: 'ai' },
  ] as const
  const MORE = [{ v: 'timeline', n: 'Timeline', i: Clock, k: 'timeline' }, { v: 'insights', n: 'Insights', i: Radar, k: 'insights' }, { v: 'code', n: 'Workspace', i: SquareTerminal, k: 'code' }, { v: 'import', n: 'Import', i: Download, k: 'import' }] as const
  const at = $derived(MAIN.findIndex((n) => n.v === st.view))
</script>

<div class="glass bar" use:lens={{ depth: 40, blur: 12 }}>
  <div class="head" role="presentation" onpointerdown={(e) => e.button === 0 && e.target === e.currentTarget && desktop && win('drag')} ondblclick={(e) => e.target === e.currentTarget && win('maximize')}>
    <div class="lights">
      <button class="x" onclick={() => win('close')} aria-label="Close"><svg viewBox="0 0 12 12"><path d="M3.6 3.6l4.8 4.8M8.4 3.6L3.6 8.4" /></svg></button>
      <button class="m" onclick={() => win('minimize')} aria-label="Minimize"><svg viewBox="0 0 12 12"><path d="M2.8 6h6.4" /></svg></button>
      <button class="z" onclick={(e) => win(e.altKey ? 'fullscreen' : 'maximize')} aria-label="Maximize"><svg viewBox="0 0 12 12"><path d="M3.6 6.6v1.8h1.8M8.4 5.4V3.6H6.6" /></svg></button>
    </div>
    <span class="grow"></span>
    <button class="ib sm" title="Search ({keyOf('search')})" aria-label="Search" onclick={() => (st.palette = 'search')}><Search size={15} /></button>
    <button class="ib sm" title="New note ({keyOf('new')})" aria-label="New note" onclick={() => newNote()}><PenLine size={15} /></button>
  </div>
  <nav>
    {#if at >= 0}<i class="here" style:transform={`translateY(${at * 34}px)`}></i>{/if}
    {#each MAIN as n}<button class="nav" class:on={st.view === n.v} aria-current={st.view === n.v ? 'page' : undefined} title={keyOf(n.k)} onclick={() => (st.view = n.v)}><n.i size={17} /><span class="grow">{n.n}</span>
      {#if n.v === 'ai' && (st.approvals.length || st.running.length)}<em class:warn={st.approvals.length > 0} class="num">{st.approvals.length || st.running.length}</em>{/if}</button>{/each}
  </nav>
  <nav class="more">
    {#each MORE as n}<button class="nav sm" class:on={st.view === n.v} class:lit={st.view === n.v} aria-current={st.view === n.v ? 'page' : undefined} title={keyOf(n.k)} onclick={() => (st.view = n.v)}><n.i size={15} /><span class="grow">{n.n}</span>{#if n.v === 'insights' && st.proposals}<em class="num">{st.proposals}</em>{/if}{#if n.v === 'import' && st.busy}{@const j = st.job}<em class="num run">{j.total ? `${Math.floor((j.part ?? j.done / j.total) * 100)}%` : ''}<svg viewBox="0 0 12 12" role="img" aria-label="Importing"><circle cx="6" cy="6" r="4.6" /></svg></em>{/if}</button>{/each}
  </nav>
  <div class="scroll grow list">
    {#each [['Open now', st.tabs], ['Favorites', st.overview.favorites], ['Recent', st.overview.recent.filter((r: any) => !st.tabs.some((t) => t.id === r.id))]] as [t, l]}
      {#if l.length}<div class="cap h">{t}</div>
        {#each l.slice(0, 10) as f (f.id)}{@const I = t === 'Favorites' ? Star : (KIND_ICON[f.kind] ?? KIND_ICON.note)}<button class="nav sm" class:lit={st.view === 'doc' && st.tab === f.id} onclick={() => open(f.id, f.name)} title={f.rel ?? f.name}><I size={14} /><span class="cut grow">{f.name}</span>{#if f.dirty}<u title="Not saved yet"></u>{/if}</button>{/each}{/if}
    {/each}
  </div>
  {#if up.version}<button class="nav sm up" disabled={up.busy} onclick={install}><i style:width={`${up.busy ? up.part : 0}%`}></i><ArrowDownToLine size={15} /><span class="grow">{up.busy ? (up.part < 100 ? `Updating, ${up.part}%` : 'Restarting') : `Update to ${up.version}`}</span></button>{/if}
  <button class="nav sm" class:lit={st.view === 'settings'} onclick={() => (st.view = 'settings')} title={keyOf('settings')}><Settings size={15} /><span class="grow">Settings</span></button>
</div>

<style>
  .bar { height: 100%; display: flex; flex-direction: column; padding: 0 9px 9px }
  .head { display: flex; align-items: center; gap: 2px; height: 48px; padding: 0 2px 0 8px; flex: none }
  .lights { display: flex; gap: 8px } .lights button { width: 12.5px; height: 12.5px; border-radius: 50%; display: grid; place-items: center; box-shadow: inset 0 0 0 .5px rgba(0,0,0,.25), inset 0 1px 1px rgba(255,255,255,.35) } .x { background: #ff5f57 } .m { background: #febc2e } .z { background: #28c840 }
  .lights svg { width: 11px; stroke: rgba(60,20,0,.65); stroke-width: 1.4; stroke-linecap: round; fill: none; opacity: 0 } .lights:hover svg, .lights button:focus-visible svg { opacity: 1 }
  nav { position: relative; flex: none } .more { padding: 10px 0 2px }
  .here { position: absolute; inset: 0 0 auto; height: 34px; border-radius: 11px; background: linear-gradient(180deg, rgba(255,255,255,.2), rgba(255,255,255,.1)); box-shadow: var(--rim), 0 6px 16px -8px rgba(0,0,0,.7); transition: transform .52s var(--spring) }
  .nav { position: relative; display: flex; align-items: center; gap: 11px; width: 100%; height: 34px; padding: 0 11px; border-radius: 11px; color: var(--ink2); font-weight: 500; transition: background .16s, color .16s } .nav:hover { color: var(--ink) } .nav:not(.on):hover, .nav.sm:hover { background: var(--fill) } .nav.on { color: #fff }
  .nav.sm { height: 29px; font-weight: 440; border-radius: 9px } .nav.lit { background: rgba(255,255,255,.13); box-shadow: var(--rim); color: #fff } .nav u { width: 6px; height: 6px; border-radius: 50%; background: var(--warn) }
  .nav em { font-style: normal; font-size: 11px; font-weight: 600; min-width: 18px; text-align: center; padding: 0 5px; border-radius: 9px; background: var(--fill2) } .nav em.warn { background: var(--warn); color: #241500 }
  .nav em.run { display: flex; align-items: center; gap: 5px; background: color-mix(in srgb, var(--accent) 26%, transparent) } .run svg { width: 11px; fill: none; stroke: var(--accent); stroke-width: 1.8; stroke-linecap: round; stroke-dasharray: 17 12; animation: s .9s linear infinite } @keyframes s { to { transform: rotate(360deg) } }
  .up { overflow: hidden; margin-bottom: 4px; color: var(--ink); font-weight: 560; background: color-mix(in srgb, var(--accent) 24%, transparent) } .nav.up:hover { background: color-mix(in srgb, var(--accent) 36%, transparent) } .up i { position: absolute; inset: 0 auto 0 0; background: color-mix(in srgb, var(--accent) 40%, transparent); transition: width .3s } .up > :global(:not(i)) { position: relative }
  .list { margin: 6px -4px; padding: 0 4px } .h { padding: 12px 11px 5px }
</style>
