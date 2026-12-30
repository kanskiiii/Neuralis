<script lang="ts">
  import { ChevronRight, Dices, Plus, Shuffle, X, RotateCcw } from '@lucide/svelte'
  import { KIND_LABEL, KINDS } from '../lib/graph'
  import { arrange, ask, engine, flush, look, lookNow, prompt, restyle, run, set, setAt, setForm, setTheme, st, styleNow, surprise, toast, useLook } from '../lib/state.svelte'
  import { ARRANGE, ENVS, lookOf, modeOf, PALETTES, pickOf, PRESETS, THEMES, QUALITY, qualityOf, FAMILY, FAMILY_INFO, type Look } from '../lib/looks.svelte'
  import { lens } from '../lib/lens'
  import { CONTROLS, FOLDS, FORM } from '../lib/shape'
  import { fold } from '../lib/move'
  import ModePic from './ModePic.svelte'
  import Styles from './Styles.svelte'
  import Slider from './Slider.svelte'
  import Toggle from './Toggle.svelte'
  let { page = false }: { page?: boolean } = $props()
  const at = $derived(st.flat ? 'graph2d' : 'graph3d')
  const v = $derived(lookNow()), g = $derived(st.s.graph), th = $derived(st.s.theme), p = $derived(st.s.performance)
  let shut: string[] = $state(st.s.ui.studioShut ?? ['Arrangement', 'Background', 'Documents', 'Connections', 'Light and depth', 'Camera and motion', 'Quality'])
  const flip = (k: string) => { shut = shut.includes(k) ? shut.filter((x) => x !== k) : [...shut, k]; set({ ui: { studioShut: $state.snapshot(shut) } }) }
  const put = (k: string, x: any) => void restyle({ [at]: { [k]: x } })
  const bent = $derived((v.spread ?? 1) !== 1 || Object.entries(FORM).some(([k, x]) => (v.form?.[k] ?? x) !== x))
  const same = (l: Look) => { const a: any = lookOf({ ...st.s, graph3d: v }, ''); return ['graph3d', 'theme', 'graph'].every((s) => Object.entries((l as any)[s]).every(([k, x]) => JSON.stringify(a[s][k]) === JSON.stringify(x))) }
  async function keep() {
    const name = await prompt('Save this look', modeOf(v).name, 'Name')
    if (name) { set({ looks: [...$state.snapshot(st.s.looks ?? []).filter((l: Look) => l.name !== name), lookOf($state.snapshot({ ...st.s, graph3d: v }), name)] }); toast('Look saved', 'ok') }
  }
  async function reset() {
    if (!(await ask('Back to the defaults?', 'Style, background, colours and motion return to how they were at the start. Your saved looks stay.', 'Reset'))) return
    await flush()
    let r: any
    for (const section of [at, 'theme', 'graph']) r = (await run('settings.reset', { section })) ?? r
    if (r) { st.s = r; look(); engine.u?.configure($state.snapshot(r)); void arrange() }
  }
</script>
{#snippet range(n: string, k: string, a: number, b: number, s = 0.01)}<div class="f"><span class="grow">{n}</span><Slider value={v[k] ?? 1} min={a} max={b} step={s} label={n} set={(x) => put(k, x)} /></div>{/snippet}
{#snippet choose(n: string, k: string, o: [string, string][])}<label class="f"><span class="grow">{n}</span><select class="field" value={v[k] ?? 'auto'} onchange={(e) => put(k, e.currentTarget.value)}>{#each o as [x, t]}<option value={x}>{t}</option>{/each}</select></label>{/snippet}
{#snippet head(n: string)}<button class="sec" aria-expanded={!shut.includes(n)} onclick={() => flip(n)}><i class:o={!shut.includes(n)}><ChevronRight size={13} /></i>{n}</button>{/snippet}
<div class={page ? 'st pg' : 'glass st'} use:lens={{ depth: 34, blur: 12 }}>
  <div class="hd"><h2 class="grow">{page ? '' : 'Appearance'}</h2>{#if page}<div class="seg"><button class:on={!st.flat} onclick={() => arrange(undefined, false)}>Brain</button><button class:on={st.flat} onclick={() => arrange(undefined, true)}>Graph</button></div>{/if}<button class="ib sm" title="Back to the defaults" aria-label="Back to the defaults" onclick={reset}><RotateCcw size={14} /></button>{#if !page}<button class="ib sm" aria-label="Close" onclick={() => (st.studio = false)}><X size={15} /></button>{/if}</div>
  <div class="scroll grow bd">
    <h3>Theme</h3>
    <div class="themes">{#each Object.entries(THEMES) as [k, t]}<button class:on={g.palette === k} style:--c={t.accent} onclick={() => setTheme(k)}><i style:background={`radial-gradient(circle at 32% 26%, ${PALETTES[k].list[0]}, transparent 62%), radial-gradient(circle at 78% 72%, ${PALETTES[k].list[2]}, transparent 60%), ${PALETTES[k].list[1]}`}></i>{t.name}</button>{/each}</div>
    <h3>Style</h3>
    <Styles />
    <div class="quick">
      {@render range('Dot size', 'nodeSize', 0.3, 3)}
      {@render range('Glow', 'glow', 0, 1.5)}
      {@render range('Connections', 'links', 0, 1.5)}
      {#if styleNow() !== 'hole'}<div class="f" title="Lights that fly along your connections. They are only for the eye and do not mean that something changed."><span class="grow">Flying lights</span><Toggle on={g.comets !== false} label="Flying lights" set={(x) => setAt('graph.comets', x)} /></div>{#if g.comets !== false}<div class="f"><span class="grow">How many lights</span><Slider value={g.cometRate ?? 1} min={0.2} max={4} label="How many lights" set={(x) => setAt('graph.cometRate', x)} /></div>{/if}{/if}
      {#if !st.flat}<div class="f"><span class="grow">Spinning</span><Toggle on={v.spin !== false} label="Spinning" set={(x) => put('spin', x)} /></div>{#if v.spin !== false}{@render range('Spin speed', 'autoRotate', 0.05, 5, 0.05)}{/if}{/if}
      <div class="f"><span class="grow">Names</span><Toggle on={v.labels} label="Names" set={(x) => put('labels', x)} /></div>
      <div class="f"><span class="grow">Colour lines by kind</span><Toggle on={g.linkColor !== 'node'} label="Colour lines by kind" set={(x) => setAt('graph.linkColor', x ? 'type' : 'node')} /></div>
    </div>
    {@render head('Shape')}
    {#if !shut.includes('Shape')}<div transition:fold>
      <div class="play"><button class="btn sm" onclick={() => surprise(true)}><Dices size={14} />Surprise me</button><button class="btn sm" onclick={() => surprise(false)}><Shuffle size={14} />New shape</button><button class="btn sm quiet" disabled={!bent} onclick={() => { setForm(FORM, 1); void arrange() }}>Straighten</button></div>
      <div class="f"><span class="grow" title="Every subject becomes a universe of its own in this shape">Multiverse</span><Toggle on={!!v.multi} label="Multiverse" set={(x) => put('multi', x)} /></div>
      <div class="f"><span class="grow">Spread</span><Slider value={v.spread ?? 1} min={0.6} max={2} label="Spread" set={(x) => setForm({}, x)} /></div>
      {#each CONTROLS.filter((c) => !(st.flat && c[5]) && (c[0] !== 'folds' || FOLDS.includes(styleNow().split(':').pop()!))) as [k, n, lo, hi, s] (k)}<div class="f"><span class="grow">{n}</span><Slider value={v.form?.[k] ?? FORM[k]} min={lo} max={hi} step={s} label={n} set={(x) => setForm({ [k]: x })} /></div>{/each}
    </div>{/if}
    {@render head('Ready-made looks')}
    {#if !shut.includes('Ready-made looks')}<div transition:fold>
      <div class="looks">{#each PRESETS as l}<button class:on={same(l)} onclick={() => useLook(l)}><span class="pv"><ModePic mode={l.graph3d.mode} env={l.theme.id} colors={l.graph.palette} /></span>{l.name}</button>{/each}
        {#each st.s.looks ?? [] as l (l.name)}<div class="own"><button class:on={same(l)} onclick={() => useLook(l)}><span class="pv"><ModePic mode={l.graph3d.mode} env={l.theme.id} colors={l.graph.palette} /></span><span class="cut">{l.name}</span></button><button class="ib sm del" aria-label="Delete {l.name}" onclick={() => set({ looks: $state.snapshot(st.s.looks).filter((x: Look) => x.name !== l.name) })}><X size={12} /></button></div>{/each}
        <button class="add" onclick={keep}><span class="pv"><Plus size={18} /></span>Save this look</button></div>
    </div>{/if}
    {@render head('Arrangement')}
    {#if !shut.includes('Arrangement')}<div transition:fold>
      {@render choose('Arrangement', 'arrange', ARRANGE)}
      {@render choose('Around clusters', 'cluster', [['auto', 'Made for this style'], ['none', 'Nothing'], ['orbits', 'Orbits (Around a sun only)'], ['clouds', 'Clouds'], ['shells', 'Glass spheres'], ['blocks', 'Block corners']])}
      {#if pickOf(v, 'cluster') !== 'none'}{@render range('Its strength', 'shell', 0, 1.6)}{/if}
    </div>{/if}
    {@render head('Background')}
    {#if !shut.includes('Background')}<div transition:fold>
      <div class="envs">{#each Object.entries(ENVS) as [k, e]}<button class:on={th.id === k} onclick={() => set({ theme: { id: k } })}><i style:background={e.css}></i>{e.name}</button>{/each}</div>
      {#if th.id === 'custom'}<div class="cols">{#each [['bg', 'Background'], ['ambient', 'Light'], ['particle', 'Particles']] as [k, n]}<label><input type="color" value={th.custom[k]} oninput={(e) => set({ theme: { custom: { [k]: e.currentTarget.value } } })} />{n}</label>{/each}</div>{/if}
      <label class="f"><span class="grow" title="These lights are only for the eye. Every other light is one of your files.">Added lights</span><select class="field" value={th.effects ? (th.effect ?? 'auto') : 'none'} onchange={(e) => set({ theme: { effects: e.currentTarget.value !== 'none', effect: e.currentTarget.value } })}><option value="auto">Made for this background</option><option value="stars">Stars</option><option value="snow">Snow</option><option value="motes">Floating dust</option><option value="data">Reference marks</option><option value="none">None</option></select></label>
      {#if th.effects}<div class="f"><span class="grow">Amount</span><Slider value={th.density} max={1.6} label="Amount" set={(x) => setAt('theme.density', x)} /></div><div class="f"><span class="grow">Movement</span><Slider value={th.speed} max={3} label="Movement" set={(x) => setAt('theme.speed', x)} /></div>{/if}
      <div class="f"><span class="grow">Brightness</span><Slider value={th.brightness ?? 1} min={0.2} max={1.8} label="Brightness" set={(x) => setAt('theme.brightness', x)} /></div>
      <div class="f"><span class="grow">Contrast</span><Slider value={th.contrast ?? 1} min={0.5} max={1.8} label="Contrast" set={(x) => setAt('theme.contrast', x)} /></div>
    </div>{/if}
    {@render head('Documents')}
    {#if !shut.includes('Documents')}<div transition:fold>
      <label class="f"><span class="grow">Colour by</span><select class="field" value={g.colorBy} onchange={(e) => setAt('graph.colorBy', e.currentTarget.value)}><option value="cluster">Subject</option><option value="kind">File type</option><option value="group">Group</option><option value="age">Last change</option><option value="density">Connections</option></select></label>
      {#if g.colorBy === 'cluster'}
        <div class="pals">{#each [...Object.entries(PALETTES), ['custom', { name: 'Your own', list: g.customPalette ?? [] }]] as [k, x]}{@const P = x as any}<button class:on={g.palette === k} title={P.name} onclick={() => setAt('graph.palette', k)}><span>{#each P.list.slice(0, 6) as c}<i style:background={c}></i>{/each}</span>{P.name}</button>{/each}</div>
        {#if g.palette === 'custom'}<div class="cols tight">{#each g.customPalette as c, i}<input type="color" aria-label="Colour {i + 1}" value={c} oninput={(e) => { const l = $state.snapshot(g.customPalette); l[i] = e.currentTarget.value; setAt('graph.customPalette', l) }} />{/each}</div>{/if}
      {:else if g.colorBy === 'kind'}<div class="cols">{#each KINDS as k}<label><input type="color" value={g.kindColors[k]} oninput={(e) => set({ graph: { kindColors: { [k]: e.currentTarget.value } } })} />{KIND_LABEL[k]}</label>{/each}</div>{/if}
      <label class="f"><span class="grow">Size shows</span><select class="field" value={g.sizeBy} onchange={(e) => setAt('graph.sizeBy', e.currentTarget.value)}><option value="links">Number of connections</option><option value="activity">Recent activity</option><option value="size">Length</option><option value="same">Nothing, all equal</option></select></label>
      {@render choose('Shape', 'shape', [['auto', 'Made for this style'], ['sphere', 'Sphere'], ['crystal', 'Crystal'], ['cube', 'Cube'], ['disc', 'Disc'], ['target', 'Ring']])}
      {@render choose('Material', 'material', [['auto', 'Made for this style'], ['matte', 'Matte'], ['glass', 'Glass'], ['metal', 'Metal'], ['light', 'Light']])}
      <div class="f"><span class="grow">Fade the rest to</span><Slider value={g.isolateDim} max={0.6} label="Brightness of what is not selected" set={(x) => setAt('graph.isolateDim', x)} /></div>
    </div>{/if}
    {@render head('Connections')}
    {#if !shut.includes('Connections')}<div transition:fold>
      {#if g.linkColor !== 'node'}<div class="cols">{#each FAMILY as f}<label><input type="color" value={g.linkColors[f]} oninput={(e) => set({ graph: { linkColors: { [f]: e.currentTarget.value } } })} />{FAMILY_INFO[f].name}</label>{/each}</div>{/if}
      {@render range('Thickness', 'thick', 0.3, 3)}
      {@render range('Curve', 'curve', 0, 1)}
      <div class="f"><span class="grow">Share drawn</span><Slider value={g.density} min={0.05} label="Share of connections drawn" set={(x) => setAt('graph.density', x)} /></div>
      <div class="f"><span class="grow">Recent means (days)</span><Slider value={g.recentDays} min={1} max={30} step={1} label="Days that count as recent" show={(x) => String(x)} set={(x) => setAt('graph.recentDays', x)} /></div>
    </div>{/if}
    {@render head('Light and depth')}
    {#if !shut.includes('Light and depth')}<div transition:fold>
      {@render range('Light', 'light', 0.3, 1.8)}
      {@render range('Reflections', 'reflect', 0, 1.5)}
      {#if !st.flat}{@render range('Depth haze', 'depth', 0, 1)}{/if}
    </div>{/if}
    {#if !st.flat}{@render head('Camera and motion')}
      {#if !shut.includes('Camera and motion')}<div transition:fold>
        {@render range('Field of view', 'fov', 20, 80, 1)}
        {@render range('Softness', 'damping', 0.02, 0.3)}
        {@render range('Drift', 'speed', 0, 4)}
        <div class="f"><span class="grow">Reduce all motion</span><Toggle on={st.s.appearance.reducedMotion} label="Reduce motion" set={(x) => setAt('appearance.reducedMotion', x)} /></div>
      </div>{/if}{/if}
    {@render head('Quality')}
    {#if !shut.includes('Quality')}<div transition:fold><div class="qual">{#each Object.entries(QUALITY) as [k, q]}<button class:on={qualityOf(p) === k} onclick={() => set({ performance: q.set })}><b>{q.name}</b><span class="faint">{q.about}</span></button>{/each}</div></div>{/if}
  </div>
</div>
<style>
  .st { height: 100%; display: flex; flex-direction: column } .hd { display: flex; align-items: center; gap: 4px; padding: 12px 10px 6px 18px; flex: none } h2 { font-size: 1.2em; font-weight: 600; letter-spacing: -.01em } .bd { overflow-x: hidden; overflow-wrap: anywhere; padding: 0 14px 16px; container-type: inline-size } .pg .hd { padding: 0 0 8px } .pg .bd { padding: 0 6px 20px 0 }
  h3 { font-weight: 580; margin: 8px 0 8px } .quick { padding: 8px 0 8px } .play { display: flex; flex-wrap: wrap; gap: 6px; padding: 2px 0 6px } .play :disabled { opacity: .35 }
  .themes { overflow-wrap: normal; display: grid; grid-template-columns: repeat(auto-fill, minmax(64px, 1fr)); gap: 6px; padding-bottom: 8px; font-size: .84em; line-height: 1.2; text-align: center; color: var(--ink2) } .themes button { display: grid; justify-items: center; gap: 7px; padding: 11px 4px 8px; border-radius: 13px; background: var(--fill); box-shadow: inset 0 0 0 1px var(--line); transition: background .2s, box-shadow .2s, color .2s } .themes button:hover { background: var(--fill2); color: #fff } .themes i { width: 28px; height: 28px; border-radius: 9px; box-shadow: inset 0 1px 0 rgba(255,255,255,.35), 0 4px 14px -4px var(--c) } .themes .on { background: color-mix(in srgb, var(--c) 15%, transparent); box-shadow: inset 0 0 0 1.5px var(--c); color: #fff }
  .sec { display: flex; align-items: center; gap: 6px; width: 100%; height: 38px; margin-top: 4px; font-weight: 580; border-top: 1px solid var(--line) } .sec:first-child { border: 0; margin: 0 } .sec i { display: grid; color: var(--ink3); transition: rotate .2s } .sec .o { rotate: 90deg }
  .f { display: flex; align-items: center; gap: 12px; min-height: 34px } .f > .grow { color: var(--ink2) } .f :global(.s) { flex: 1.5; min-width: 0 } .f select { flex: 1.5; width: 0 }
  .looks, .modes, .envs { display: grid; grid-template-columns: repeat(auto-fill, minmax(82px, 1fr)); gap: 9px 8px; padding: 2px 0 10px; font-size: .9em; color: var(--ink2) } :is(.looks, .modes, .envs) button:not(.ib) { display: grid; gap: 5px; justify-items: center; text-align: center; min-width: 0; line-height: 1.2; align-content: start; width: 100% } :is(.looks, .modes, .envs) button:hover { color: #fff }
  .pv, .envs i { display: grid; place-items: center; width: 100%; aspect-ratio: 1.6; border-radius: 11px; overflow: hidden; box-shadow: inset 0 0 0 1px var(--line); transition: box-shadow .2s } .on { color: #fff } .on > .pv, .envs .on i { box-shadow: 0 0 0 1.5px var(--accent), 0 0 22px -6px var(--accent) } .add .pv { background: var(--fill); color: var(--ink3) } .own { position: relative; min-width: 0 } .own .cut { max-width: 100% } .del { position: absolute; right: -5px; top: -6px; width: 20px; height: 20px; border-radius: 50%; background: #2a2e38; opacity: 0 } .own:hover .del, .del:focus-visible { opacity: 1 }
  .cols { display: grid; grid-template-columns: repeat(auto-fill, minmax(125px, 1fr)); gap: 4px 10px; padding: 4px 0 8px; font-size: .94em; color: var(--ink2) } .cols label { display: flex; align-items: center; gap: 8px } .tight { grid-template-columns: repeat(auto-fill, 30px) }
  .pals { display: grid; grid-template-columns: repeat(auto-fill, minmax(82px, 1fr)); gap: 8px; padding: 4px 0 8px; font-size: .9em; color: var(--ink2) } .pals button { display: grid; gap: 5px; justify-items: center } .pals span { display: flex; width: 100%; height: 22px; border-radius: 8px; overflow: hidden } .pals i { flex: 1 } .pals .on span { box-shadow: 0 0 0 2px #fff }
  .qual { display: grid; gap: 4px } .qual button { display: grid; padding: 8px 12px; border-radius: 11px } .qual button:hover { background: var(--fill) } .qual .on { background: rgba(255,255,255,.13) } .qual b { font-weight: 560 }
</style>
