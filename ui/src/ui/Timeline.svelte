<script lang="ts">
  import { kindColor } from '../lib/looks.svelte'
  import { told } from '../lib/i18n'
  import { Play, Pause, RotateCcw } from '@lucide/svelte'
  import { KIND_LABEL } from '../lib/graph'
  import { engine, focus, graph, reveal, run, st, SIGNAL, type Ev } from '../lib/state.svelte'
  import { date, num, source, time } from '../lib/format'
  const DAY = 86400000
  let d: any = $state.raw(null)
  let range = $state('all')
  let from = $state(''), to = $state('')
  let cat = $state('')
  let evs: Ev[] = $state.raw([])
  let at = $state(1)
  let playing = $state(false)
  let w = $state(900)
  const span = $derived.by(() => { const now = Date.now(); if (range === 'custom') return [from ? Date.parse(from) : 0, to ? Date.parse(to) + DAY : now]; return [range === 'all' ? 0 : now - +range * DAY, now] })
  $effect(() => { st.gv; const [a, b] = span; void run('timeline', { from: a, to: b }).then((x) => x && (d = x)) })
  $effect(() => { st.events.length; const [a, b] = span; void run('activity', { from: a, to: b, cats: cat ? [cat] : [], limit: 400, all: true }).then((x) => x && (evs = x)) })
  // Bars group days so that there are never more than about 90 of them.
  const bars = $derived.by(() => {
    if (!d) return { list: [], a: 0, b: 1, step: 1, max: 1, line: '' as string, total: 0 }
    const days = d.docs.map((x: any) => x.day), b = Math.floor(span[1] / DAY)
    let a = Math.max(Math.floor(span[0] / DAY), days.length ? days[0] : b - 30)
    // A few very old dates (often 1980 from archives) would squeeze everything else into one bar.
    const sum = d.docs.reduce((s: number, x: any) => s + x.n, 0)
    if (range === 'all') { let c = 0; for (const x of d.docs) { c += x.n; if (c > sum * 0.004) { a = Math.max(a, x.day - 2); break } } }
    const step = Math.max(1, Math.ceil((b - a + 1) / 90)), n = Math.ceil((b - a + 1) / step)
    const list = Array.from({ length: n }, (_, i) => ({ day: a + i * step, k: {} as Record<string, number>, n: 0, ev: 0 }))
    let early = 0
    for (const x of d.docs) { const i = Math.floor((x.day - a) / step); if (i < 0) { early += x.n; continue } const t = list[Math.min(n - 1, i)]; t.k[x.kind] = (t.k[x.kind] ?? 0) + x.n; t.n += x.n }
    for (const x of d.events) { const i = Math.floor((x.day - a) / step); if (i >= 0 && (!cat || x.cat === cat)) list[Math.min(n - 1, i)].ev += x.n }
    let c = early
    const tot = Math.max(1, sum)
    const line = list.map((t, i) => { c += t.n; return `${((i + 1) / n) * 100},${100 - (c / tot) * 96}` }).join(' ')
    return { list, a, b, step, max: Math.max(1, ...list.map((t) => t.n)), line: `0,${100 - (early / tot) * 96} ${line}`, total: sum }
  })
  const now = $derived(at >= 1 ? Infinity : (bars.a + at * (bars.b - bars.a + 1)) * DAY)
  const upto = $derived(at >= 1 ? bars.total : graph.nodes.filter((n) => n.id > 0 && Math.min(n.created || n.modified, n.modified || n.created) <= now).length)
  $effect(() => { if (engine.u) engine.u.until = now })
  $effect(() => () => { if (engine.u) engine.u.until = Infinity })
  // The whole brain is shown here, whatever was selected before.
  $effect(() => { engine.u?.select(0); engine.u?.emphasize(null); engine.u?.home(); return () => focus() })
  let raf = 0
  function play() {
    playing = !playing
    cancelAnimationFrame(raf)
    if (!playing) return
    if (at >= 1) at = 0
    let last = performance.now()
    const f = (t: number) => { at = Math.min(1, at + (t - last) / 14000); last = t; if (at >= 1) return void (playing = false); if (playing) raf = requestAnimationFrame(f) }
    raf = requestAnimationFrame(f)
  }
  $effect(() => () => cancelAnimationFrame(raf))
  const scrub = (e: PointerEvent) => { if (e.buttons || e.type === 'pointerdown') { playing = false; const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); at = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)); if (at > 0.995) at = 1 } }
  const CATS = [['', 'Everything'], ['files', 'File changes'], ['imports', 'Imports'], ['connections', 'Connections'], ['ai', 'AI changes'], ['groups', 'Groups and subjects'], ['indexing', 'Indexing'], ['errors', 'Errors']]
</script>
<div class="tl">
  <div class="glass sheet hist">
    <div class="row hd"><h2>Timeline</h2><span class="grow"></span><div class="seg">{#each [['30', '30 days'], ['90', '3 months'], ['365', 'Year'], ['all', 'All'], ['custom', 'Dates']] as [k, n]}<button class:on={range === k} onclick={() => { range = k; at = 1 }}>{n}</button>{/each}</div>{#if range === 'custom'}<input type="date" class="field dt" bind:value={from} aria-label="From" /><input type="date" class="field dt" bind:value={to} aria-label="Until" />{/if}</div>
    <div class="play"><button class="btn go rnd" onclick={play} aria-label={playing ? 'Pause' : 'Watch the brain grow'} title="Watch the brain grow">{#if playing}<Pause size={16} fill="currentColor" />{:else}<Play size={16} fill="currentColor" />{/if}</button><div class="col grow"><b class="num">{num(upto)} documents</b><span class="faint">{at >= 1 ? 'Today. Drag across the chart, or play, to see the brain at an earlier time.' : `As of ${date(now)}`}</span></div>{#if at < 1}<button class="btn sm" onclick={() => { at = 1; playing = false }}><RotateCcw size={13} />Today</button><button class="btn sm go" onclick={() => { const u = engine.u!, t = now; st.view = 'universe'; setTimeout(() => (u.until = t), 0); }}>Look around</button>{/if}</div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="ch" bind:clientWidth={w} onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); scrub(e) }} onpointermove={scrub}>
      {#each bars.list as b, i}<div class="b" class:past={(i + 1) / bars.list.length > at + 0.001} title="{date(b.day * DAY)}: {num(b.n)} documents{b.ev ? `, ${num(b.ev)} recorded changes` : ''}">{#each Object.entries(b.k).sort() as [k, n]}<i style:height={`${(Math.sqrt(b.n / bars.max) * 100 * n) / b.n}%`} style:background={kindColor(st.s.graph, k)}></i>{/each}</div>{/each}
      <svg viewBox="0 0 100 100" preserveAspectRatio="none"><polyline points={bars.line} /></svg>
      <u style:left={`${at * 100}%`}></u>
    </div>
    <div class="ax faint num"><span>{date(bars.a * DAY)}</span><span>{date(((bars.a + bars.b) / 2) * DAY)}</span><span>{date(bars.b * DAY)}</span></div>
    <div class="lg">{#each Object.keys(KIND_LABEL).filter((k) => d?.docs.some((x: any) => x.kind === k)) as k}<span class="row faint"><span class="dot" style:--c={kindColor(st.s.graph, k)}></span>{KIND_LABEL[k]}</span>{/each}<span class="row faint"><svg width="18" height="8"><path d="M1 7 17 1" stroke="#fff" stroke-opacity=".7" /></svg>Total</span></div>
  </div>
  <div class="glass sheet feed">
    <div class="row fh"><b class="grow">What happened</b><select class="field" style="width:170px" bind:value={cat} aria-label="Category">{#each CATS as [k, n]}<option value={k}>{n}</option>{/each}</select></div>
    <div class="scroll grow">{#each evs as e, i (e.id)}{#if !i || new Date(e.ts).toDateString() !== new Date(evs[i - 1].ts).toDateString()}<div class="cap dy">{date(e.ts)}</div>{/if}<button class="ev" onclick={() => e.file && graph.get(e.file) && reveal(e.file)}><span class="faint num">{time(e.ts)}</span><span class="dot" style:--c={SIGNAL(e)}></span><span class="grow">{told(e.text)}<span class="faint sr">{source(e.source)}</span></span></button>{:else}<div class="empty">Nothing recorded in this period.</div>{/each}</div>
  </div>
</div>
<style>
  .tl { flex: 1; display: grid; grid-template-columns: minmax(0, 1fr) 320px; grid-template-rows: minmax(0, 1fr); gap: 10px; align-items: end; min-width: 0; min-height: 0; pointer-events: none } .tl > * { pointer-events: auto } .hist { padding: 16px 18px 14px; display: grid; gap: 12px } .feed { height: 100%; min-height: 0; display: flex; flex-direction: column; padding: 12px 8px } h2 { font-size: 1.35em; font-weight: 620 } .dt { width: 138px } .play { display: flex; align-items: center; gap: 12px } .rnd { width: 40px; height: 40px; border-radius: 50%; padding: 0 } .play b { font-size: 1.2em; font-weight: 600 }
  .ch { position: relative; height: 150px; display: flex; align-items: flex-end; gap: 2px; border-radius: 10px; touch-action: none; cursor: ew-resize } .b { flex: 1; height: 100%; display: flex; flex-direction: column-reverse; transition: opacity .2s; min-width: 1px } .b i { display: block; opacity: .88 } .b i:last-child { border-radius: 3px 3px 0 0 } .b:hover i { opacity: 1 } .past { opacity: .22 } .ch svg { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none } polyline { fill: none; stroke: rgba(255,255,255,.62); stroke-width: 1.3; vector-effect: non-scaling-stroke } .ch u { position: absolute; top: -6px; bottom: -4px; width: 2px; margin-left: -1px; background: #fff; border-radius: 2px; box-shadow: 0 0 12px var(--accent); pointer-events: none }
  .ax { display: flex; justify-content: space-between; font-size: .9em } .lg { display: flex; flex-wrap: wrap; gap: 4px 14px; font-size: .92em } .fh { padding: 2px 6px 8px 10px } .dy { padding: 10px 10px 4px } .ev { display: flex; gap: 10px; padding: 6px 10px; border-radius: 9px; width: 100%; align-items: baseline; line-height: 1.4 } .ev:hover { background: var(--fill) } .ev .dot { align-self: center } .sr { margin-left: 7px }
  @media (max-width: 1180px) { .tl { grid-template-columns: minmax(0, 1fr) } .feed { display: none } }
</style>
