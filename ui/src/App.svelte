<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { ChevronLeft, Sparkles, FileUp } from '@lucide/svelte'
  import { Universe } from './engine/universe'
  import { arrange, boot, engine, focus, graph, light, savePanels, select, st, flush, settle, type View } from './lib/state.svelte'
  import { on, win, desktop } from './lib/api'
  import { told } from './lib/i18n'
  import { keyOf, shortcut } from './lib/keys'
  import Sidebar from './ui/Sidebar.svelte'
  import TopBar from './ui/TopBar.svelte'
  import Inspector from './ui/Inspector.svelte'
  import Studio from './ui/Studio.svelte'
  import Legend from './ui/Legend.svelte'
  import Resizer from './ui/Resizer.svelte'
  import Hover from './ui/Hover.svelte'
  import Bottom from './ui/Bottom.svelte'
  import Palette from './ui/Palette.svelte'
  import Dialogs from './ui/Dialogs.svelte'
  import Welcome from './ui/Welcome.svelte'
  import Menu from './ui/Menu.svelte'
  import Home from './ui/Home.svelte'
  import Spine from './ui/Spine.svelte'
  import Library from './ui/Library.svelte'
  import Doc from './ui/Doc.svelte'
  import Timeline from './ui/Timeline.svelte'
  import Insights from './ui/Insights.svelte'
  import Import from './ui/Import.svelte'
  import Settings from './ui/Settings.svelte'
  import Ai from './ui/Ai.svelte'
  import Code from './ui/Code.svelte'
  import Chat from './ui/Chat.svelte'
  import BrainMark from './ui/BrainMark.svelte'
  import { lens } from './lib/lens'
  import { pop, shade } from './lib/move'
  import { palette } from './lib/looks.svelte'
  import { watch } from './lib/update.svelte'

  let canvas: HTMLCanvasElement, overlay: HTMLCanvasElement
  let menu = $state({ id: 0, x: 0, y: 0, on: false })
  let failed = $state('')

  onMount(() => {
    const u = new Universe(canvas, overlay, graph, {
      hover: (id, x, y) => (st.hover = { id, x, y }),
      select: (id, e) => { menu.on = false; id || !st.lit.length ? select(id, { add: e.add, open: e.open }) : ((st.lit = []), select(0)) },
      subject: (id, add) => light(`c${id}`, add),
      area: (ids) => { st.multi = ids; st.sel = ids[0] ?? 0; engine.u!.areaMode = false; if (ids.length) { st.panels.right = true; st.studio = false } focus() },
      moved: () => (st.dirtyLayout = true),
      menu: (id, x, y) => (menu = { id, x, y, on: true }),
      stats: (s) => (st.stats = s),
    })
    engine.u = u
    boot(() => u.configure($state.snapshot(st.s))).then(watch).catch((e) => (failed = told(e.message)))
    window.addEventListener('beforeunload', () => void flush())
    on('leave', async () => { void win('wait'); if (await settle()) void win('leave') })
    return () => u.destroy()
  })
  /** The light on a pane follows the pointer. */
  const shine = (e: PointerEvent) => {
    const g = (e.target as Element).closest?.<HTMLElement>('.glass')
    if (!g || e.buttons) return
    const b = g.getBoundingClientRect()
    g.style.setProperty('--mx', `${e.clientX - b.left}px`)
    g.style.setProperty('--my', `${e.clientY - b.top}px`)
  }
  // What shines through the glass has the colours of the theme.
  $effect(() => { const l = palette.list, n = l.length, r = document.documentElement.style; r.setProperty('--a1', st.s?.appearance?.accent ?? l[0]); r.setProperty('--a2', l[Math.floor(n / 3)]); r.setProperty('--a3', l[Math.floor(n * 2 / 3)]) })
  const sheet = $derived(!st.space)
  // These pages keep their place, scroll and text while you are elsewhere. They are made on the first visit.
  const KEEP: Partial<Record<View, any>> = { home: Home, spine: Spine, library: Library, insights: Insights, settings: Settings, ai: Ai, code: Code }
  let seen: View[] = $state([])
  $effect(() => { const v = st.view; untrack(() => { if (KEEP[v] && !seen.includes(v)) seen.push(v) }) })

  const wide = $derived((st.space && st.studio) || (st.panels.right && (st.space || st.view === 'doc') && (st.sel !== 0 || st.multi.length > 1)))
  const L = $derived(st.panels.left ? st.sizes.left + 20 : 10), R = $derived(wide ? st.sizes.right + 20 : 10), B = $derived(st.panels.bottom ? st.sizes.bottom + 20 : 10)
  // The brain keeps its centre in the part of the window nothing covers.
  $effect(() => {
    const u = engine.u, h = st.hole
    if (!u || !st.booted) return
    if (st.view === 'timeline') u.insets(L, 0, 340, 350)
    else if (h && !st.space) u.insets(h.l, h.t, h.r, h.b)
    else if (st.space) u.insets((st.panels.left ? L : 0) + (!st.bare && st.s.ui.legend ? 296 : 0), st.panels.top ? 60 : 0, wide ? R : 0, st.panels.bottom ? B : 0)
  })
  const empty = $derived.by(() => { st.gv; return !graph.nodes.some((n) => n.id > 0) })
  // Nothing is drawn that cannot be seen: other pages get a still sky, the small windows half the frames.
  $effect(() => { if (engine.u) engine.u.mode = st.space || !st.ready || st.view === 'timeline' || (st.view === 'settings' && st.settingsTab === 'diagnostics') ? 'full' : st.hole ? 'calm' : 'sky' })
  $effect(() => { const flat = st.view === 'graph' ? true : st.view === 'universe' || st.view === 'home' ? false : null; if (st.booted && st.ready && flat !== null) untrack(() => flat !== st.flat && void arrange(undefined, flat)) })
  // The dashboard always shows the whole brain. Your own angle is waiting when you go back.
  let was: View | '' = '', kept: any = null
  $effect(() => {
    const v = st.view
    untrack(() => {
      const u = engine.u
      if (!u || !st.booted) return
      if (v === 'home' && was && was !== 'home') { if (st.sel) select(0); kept = st.flat ? null : u.view(); setTimeout(() => u.home(), 40) }
      if (was === 'home' && v === 'universe' && kept) { const k = kept; setTimeout(() => u.setView(k)) }
      was = v
    })
  })
  $effect(() => { document.title = st.view === 'doc' ? `${st.tabs.find((t) => t.id === st.tab)?.name ?? ''} – Neuralis` : 'Neuralis' })
</script>

<svelte:window onkeydown={(e) => shortcut(e)} onpointermove={shine} />

<canvas class="sky" bind:this={canvas}></canvas>
<canvas class="names" bind:this={overlay} class:away={sheet && !st.hole && st.view !== 'timeline'}></canvas>
<div class="aura" class:on={sheet && st.view !== 'timeline'} class:soft={!!st.hole} data-at={st.view}><i></i><i></i><i></i></div>
{#if !st.panels.left}<div class="grip" role="presentation" onpointerdown={(e) => e.button === 0 && desktop && win('drag')} ondblclick={() => win('maximize')}></div>{/if}

{#if failed}
  <div class="fail glass"><h2>Neuralis could not start</h2><p class="dim sel">{failed}</p></div>
{:else if !st.booted}
  <div class="load" role="status"><BrainMark size={44} draw /><span>Opening your vault</span></div>
{:else if !st.ready}
  <Welcome />
{:else}
  <aside class="left" class:shut={!st.panels.left} style:width={`${st.sizes.left}px`} inert={!st.panels.left}><Sidebar /><Resizer side="left" /></aside>
  <button class="fold" class:shut={!st.panels.left} class:bare={st.bare} style:left={`${st.panels.left ? st.sizes.left + 13 : 0}px`} title="{st.panels.left ? 'Hide the sidebar' : 'Show the sidebar'} ({keyOf('left')})" aria-label={st.panels.left ? 'Hide the sidebar' : 'Show the sidebar'} aria-expanded={st.panels.left} onclick={() => { st.panels.left = !st.panels.left; savePanels() }}><ChevronLeft size={14} /></button>

  <header class="top" class:shut={!st.panels.top || sheet} style:left={`${L}px`} style:right={`${R}px`} inert={!st.panels.top || sheet}><TopBar /></header>
  {#if st.space && !st.bare}<div class="key" style:left={`${L}px`} style:bottom={`${B}px`}><Legend /></div>{/if}

  <main class="stage" class:on={sheet} style:left={`${L}px`} style:right={wide && st.view === 'doc' ? `${R}px` : '10px'} style:bottom={`${B}px`}>
    {#each seen as v (v)}{@const V = KEEP[v]}<div class="page" class:here={st.view === v} inert={st.view !== v}><V /></div>{/each}
    {#if st.view === 'doc' || st.view === 'timeline' || st.view === 'import'}<div class="page here">{#if st.view === 'doc'}<Doc />{:else if st.view === 'timeline'}<Timeline />{:else}<Import />{/if}</div>{/if}
  </main>

  <aside class="right" class:shut={!wide} style:width={`${st.sizes.right}px`} inert={!wide}>{#if st.studio && st.space}<Studio />{:else}<Inspector />{/if}<Resizer side="right" /></aside>
  <section class="bottom" class:shut={!st.panels.bottom} style:left={`${L}px`} style:right={`${R}px`} style:height={`${st.sizes.bottom}px`} inert={!st.panels.bottom}><Bottom /><Resizer side="bottom" /></section>

  {#if st.space && empty}<div class="none" style:left={`${L}px`} style:right={`${R}px`}><b>Your brain grows from your documents</b><span class="dim">Add the first one and it appears here.</span><button class="btn go" onclick={() => (st.view = 'import')}>Import files</button></div>{/if}
  {#if st.hover.id && st.space && !menu.on}<Hover />{/if}
  {#if menu.on}<Menu {...menu} close={() => (menu.on = false)} />{/if}
  {#if st.floating && st.view !== 'ai'}<div class="float glass over" transition:pop={{ y: 30, from: 0.7, ms: 360 }} use:lens={{ depth: 30 }}><Chat compact /></div>{/if}
  {#if !st.floating && st.space && !st.bare}<button class="fab glass pill" transition:pop={{ y: 0, from: 0.5 }} style:right={`${R + 6}px`} style:bottom={`${B + 6}px`} use:lens={{ bezel: 18 }} onclick={() => (st.floating = true)} title="Ask (Ctrl+Space)" aria-label="Open the assistant"><Sparkles size={18} />{#if st.approvals.length}<i></i>{/if}</button>{/if}
  {#if st.palette}<Palette />{/if}
  {#if st.dropping}<div class="drop" transition:shade><div class="glass over" transition:pop><FileUp size={34} strokeWidth={1.4} /><b>Drop to import</b><span class="dim">You choose what happens to the files next</span></div></div>{/if}
{/if}
<Dialogs />

<style>
  .none { position: fixed; inset: 0; display: grid; place-content: center; justify-items: center; gap: 8px; pointer-events: none } .none b { font-size: 1.35em; font-weight: 600; letter-spacing: -.02em } .none button { margin-top: 10px; pointer-events: auto }
  .sky, .names { position: fixed; inset: 0; width: 100%; height: 100%; display: block; touch-action: none }
  .names { pointer-events: none; transition: opacity .3s } .names.away { opacity: 0 }
  /* Three soft lights behind the pages. They glide to another place with every page and then rest, so the glass costs nothing while you read. */
  .aura { position: fixed; inset: 0; overflow: hidden; background: rgba(5,6,10,.38); opacity: 0; pointer-events: none; transition: opacity .6s var(--ease), background .6s } .aura.on { opacity: 1 } .aura.soft { background: none; opacity: .5 }
  .aura i { position: absolute; width: 74vmax; height: 74vmax; left: -37vmax; top: -37vmax; border-radius: 50%; background: radial-gradient(in oklab closest-side, var(--c), color-mix(in srgb, var(--c) 38%, transparent) 42%, transparent); transform: translate(var(--x), var(--y)); transition: transform 1.3s var(--ease) }
  .aura i:nth-child(1) { --c: color-mix(in srgb, var(--a1) 46%, transparent); --x: 16vw; --y: 4vh } .aura i:nth-child(2) { --c: color-mix(in srgb, var(--a2) 40%, transparent); --x: 92vw; --y: 96vh } .aura i:nth-child(3) { --c: color-mix(in srgb, var(--a3) 30%, transparent); --x: 84vw; --y: -8vh }
  .aura:is([data-at='library'], [data-at='ai']) i:nth-child(1) { --x: 4vw; --y: 70vh } .aura:is([data-at='library'], [data-at='ai']) i:nth-child(2) { --x: 66vw; --y: 4vh } .aura:is([data-at='library'], [data-at='ai']) i:nth-child(3) { --x: 98vw; --y: 92vh }
  .aura:is([data-at='settings'], [data-at='insights']) i:nth-child(1) { --x: 96vw; --y: 10vh } .aura:is([data-at='settings'], [data-at='insights']) i:nth-child(2) { --x: 20vw; --y: 100vh } .aura:is([data-at='settings'], [data-at='insights']) i:nth-child(3) { --x: 6vw; --y: -4vh }
  .grip { position: fixed; top: 0; left: 0; right: 0; height: 12px; z-index: 30 }
  .left, .right { position: fixed; top: 10px; bottom: 10px; left: 10px; z-index: 20; transition: transform var(--t) var(--ease), visibility var(--t), width var(--t) var(--ease) }
  .fold { position: fixed; top: calc(50% - 32px); z-index: 21; width: 14px; height: 64px; display: grid; place-items: center; color: var(--ink3); border-radius: 0 10px 10px 0; transition: left var(--t) var(--ease), width .25s var(--ease), background .2s, color .2s, opacity .3s } .fold:is(:hover, :focus-visible) { width: 20px; color: #fff; background: rgba(255,255,255,.13) } .fold :global(svg) { transition: rotate var(--t) var(--ease) } .fold.shut { width: 18px; background: rgba(255,255,255,.08) } .fold.shut :global(svg) { rotate: 180deg } .fold.bare:not(:hover, :focus-visible) { opacity: 0 }
  .left.shut { transform: translateX(calc(-100% - 40px)); visibility: hidden } .right { left: auto; right: 10px; z-index: 18 } .right.shut { transform: translateX(calc(100% + 40px)); visibility: hidden }
  .top { position: fixed; top: 10px; z-index: 16; display: flex; justify-content: center; pointer-events: none; transition: transform var(--t) var(--ease), opacity .3s, left var(--t) var(--ease), right var(--t) var(--ease) } .top.shut { transform: translateY(-70px); opacity: 0 } .top.shut :global(*) { pointer-events: none }
  .key { position: fixed; z-index: 14; transition: left var(--t) var(--ease), bottom var(--t) var(--ease) }
  .stage { position: fixed; top: 10px; z-index: 15; pointer-events: none; transition: left var(--t) var(--ease), right var(--t) var(--ease), bottom var(--t) var(--ease) }
  /* A page out of sight keeps its place but is not laid out again. */
  .page { position: absolute; inset: 0; display: flex; opacity: 0; visibility: hidden; content-visibility: hidden; transform: translateY(14px) scale(.985); transition: opacity .16s, transform 0s .16s, visibility 0s .16s, content-visibility .16s allow-discrete } .page.here { opacity: 1; visibility: visible; content-visibility: visible; transform: none; transition: opacity .28s, transform .62s var(--spring), visibility 0s } .on .page.here { pointer-events: auto }
  .bottom { position: fixed; bottom: 10px; z-index: 17; transition: transform var(--t) var(--ease), opacity .3s, left var(--t) var(--ease), right var(--t) var(--ease), height var(--t) var(--ease) } .bottom.shut { transform: translateY(calc(100% + 20px)); opacity: 0; pointer-events: none }
  :global([data-sizing]) :is(.left, .right, .bottom, .fold, .stage, .top, .key) { transition: none }
  .load { position: fixed; inset: 0; display: grid; place-content: center; justify-items: center; gap: 16px; color: var(--ink2) }
  .fail { position: fixed; left: 50%; top: 50%; translate: -50% -50%; padding: 28px 32px; max-width: 520px; display: grid; gap: 10px }
  .float { position: fixed; right: 18px; bottom: 18px; width: min(440px, calc(100vw - 40px)); height: min(640px, calc(100vh - 90px)); z-index: 40; overflow: hidden; display: flex; transform-origin: calc(100% - 30px) calc(100% - 30px); }
  .fab { position: fixed; width: 48px; height: 48px; display: grid; place-items: center; z-index: 13; transition: transform .45s var(--spring), right var(--t) var(--ease), bottom var(--t) var(--ease) } .fab:hover { transform: scale(1.07) } .fab:active { transform: scale(.92) } .fab i { position: absolute; top: 3px; right: 3px; width: 10px; height: 10px; border-radius: 50%; background: var(--warn) }
  .drop { position: fixed; inset: 0; z-index: 80; display: grid; place-items: center; background: rgba(6,8,14,.55) } .drop div { display: grid; justify-items: center; gap: 8px; padding: 40px 60px; font-size: 15px }
</style>
