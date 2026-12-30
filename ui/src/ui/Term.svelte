<script lang="ts">
  import { onMount } from 'svelte'
  import { Terminal } from '@xterm/xterm'
  import { FitAddon } from '@xterm/addon-fit'
  import '@xterm/xterm/css/xterm.css'
  import { Plus, X } from '@lucide/svelte'
  import { on, rpc } from '../lib/api'
  import { run } from '../lib/state.svelte'
  let { dir = '' }: { dir?: string } = $props()
  let box: HTMLDivElement
  let list: { id: number; title: string; dir: string }[] = $state([])
  let cur = $state(0)
  const views = new Map<number, { t: Terminal; fit: FitAddon; el: HTMLDivElement }>()
  function make(id: number, screen = '') {
    const el = document.createElement('div')
    el.style.cssText = 'position:absolute;inset:0;padding:4px 0 4px 10px'
    box.append(el)
    const t = new Terminal({ fontFamily: "'Geist Mono Variable', Consolas, monospace", fontSize: 12.5, lineHeight: 1.25, cursorBlink: true, allowTransparency: true, scrollback: 8000, theme: { background: 'rgba(0,0,0,0)', foreground: '#dbe5f5', cursor: '#7cc4ff', selectionBackground: 'rgba(124,196,255,.3)', black: '#1b2233', brightBlack: '#5d6a82', red: '#ff8080', green: '#8be0a4', yellow: '#ffd479', blue: '#7fb4ff', magenta: '#c59bff', cyan: '#6fe0dc', white: '#dbe5f5', brightWhite: '#fff' } })
    const fit = new FitAddon()
    t.loadAddon(fit)
    t.open(el)
    t.onData((data) => void rpc('term.write', { id, data }).catch(() => {}))
    t.onResize(({ rows, cols }) => void rpc('term.resize', { id, rows, cols }).catch(() => {}))
    // Copy with a selection, interrupt without one; paste as everywhere else.
    t.attachCustomKeyEventHandler((e) => {
      if (e.type === 'keydown' && e.ctrlKey && e.key === 'c' && t.hasSelection()) { void navigator.clipboard.writeText(t.getSelection()); t.clearSelection(); return false }
      return !(e.type === 'keydown' && e.ctrlKey && (e.key === 'v' || e.key === 'k' || e.key === 'j'))
    })
    if (screen) t.write(screen)
    views.set(id, { t, fit, el })
    return id
  }
  function show(id: number) {
    cur = id
    views.forEach((v, k) => (v.el.style.visibility = k === id ? 'visible' : 'hidden'))
    requestAnimationFrame(() => { const v = views.get(id); v?.fit.fit(); v?.t.focus() })
  }
  export async function add(cmd = '') {
    const r = await run('term.open', { dir, run: cmd })
    if (r) { list.push(r); show(make(r.id)) }
  }
  function gone(id: number) {
    views.get(id)?.t.dispose()
    views.get(id)?.el.remove()
    views.delete(id)
    list = list.filter((x) => x.id !== id)
    if (cur === id) list.length ? show(list.at(-1)!.id) : (cur = 0)
  }
  onMount(() => {
    const off = on('term', (e) => (e.closed ? gone(e.id) : views.get(e.id)?.t.write(e.data)))
    const ro = new ResizeObserver(() => cur && views.get(cur)?.fit.fit())
    ro.observe(box)
    void rpc('term.list').then((l) => { l.sort((a: any, b: any) => a.id - b.id); list = l; l.forEach((x: any) => make(x.id, x.screen)); l.length ? show(l.at(-1).id) : void add() })
    return () => { off(); ro.disconnect(); views.forEach((v) => v.t.dispose()) }
  })
</script>
<div class="tw"><div class="ts">{#each list as t}<span class="tt" class:on={cur === t.id}><button onclick={() => show(t.id)} title={t.dir}>{t.title}</button><button aria-label="Close this terminal" onclick={() => { void run('term.close', { id: t.id }); gone(t.id) }}><X size={11} /></button></span>{/each}<button class="ib sm" aria-label="New terminal" title="New terminal" onclick={() => add()}><Plus size={14} /></button></div><div class="tb" bind:this={box}></div></div>
<style>.tw { flex: 1; min-height: 0; display: flex; flex-direction: column } .ts { display: flex; gap: 4px; padding: 0 10px 4px; align-items: center } .tt { display: flex; align-items: center; gap: 6px; height: 24px; padding: 0 8px 0 10px; border-radius: 7px; color: var(--ink3); font-size: .92em } .tt.on { background: var(--fill2); color: var(--ink) } .tt button { display: grid } .tb { flex: 1; position: relative; min-height: 0; overflow: hidden } .tb :global(.xterm), .tb :global(.xterm-viewport), .tb :global(.xterm-scrollable-element) { background: none !important; height: 100% }</style>
