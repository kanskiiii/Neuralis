<script lang="ts">
  import { onMount } from 'svelte'
  import { ChevronLeft, ChevronRight, ZoomIn, ZoomOut } from '@lucide/svelte'
  import * as pdfjs from 'pdfjs-dist'
  import worker from 'pdfjs-dist/build/pdf.worker.min.mjs?url'
  import 'pdfjs-dist/web/pdf_viewer.css'
  let { src }: { src: string } = $props()
  pdfjs.GlobalWorkerOptions.workerSrc = worker
  let box: HTMLDivElement
  let n = $state(0), page = $state(1), z = $state(1.25), err = $state('')
  let sizes: { w: number; h: number }[] = $state([])
  let doc: pdfjs.PDFDocumentProxy
  let io: IntersectionObserver
  const done = new Map<number, pdfjs.RenderTask>()
  async function draw(i: number) {
    if (done.has(i)) return
    const el = box.querySelector<HTMLElement>(`[data-p="${i}"]`)
    if (!el) return
    const p = await doc.getPage(i), v = p.getViewport({ scale: z }), c = document.createElement('canvas'), d = devicePixelRatio
    if (done.has(i)) return
    c.width = v.width * d; c.height = v.height * d
    const t = p.render({ canvas: c, viewport: v, transform: d === 1 ? undefined : [d, 0, 0, d, 0, 0] })
    done.set(i, t)
    try { await t.promise } catch { return }
    const l = document.createElement('div')
    l.className = 'textLayer'
    l.style.setProperty('--total-scale-factor', String(z))
    el.replaceChildren(c, l)
    await new pdfjs.TextLayer({ textContentSource: p.streamTextContent(), container: l, viewport: v }).render()
  }
  function reset() {
    done.forEach((t) => t.cancel())
    done.clear()
    box.querySelectorAll('[data-p]').forEach((e) => { e.replaceChildren(); io.unobserve(e); io.observe(e) })
  }
  const go = (i: number) => box.querySelector(`[data-p="${Math.min(n, Math.max(1, i))}"]`)?.scrollIntoView()
  onMount(() => {
    const task = pdfjs.getDocument({ url: src, isEvalSupported: false } as any)
    io = new IntersectionObserver((es) => es.forEach((e) => { const i = +(e.target as HTMLElement).dataset.p!; if (e.isIntersecting) void draw(i) }), { root: box, rootMargin: '800px' })
    void task.promise.then(async (d) => {
      doc = d
      const v = (await d.getPage(1)).getViewport({ scale: 1 })
      sizes = Array.from({ length: d.numPages }, () => ({ w: v.width, h: v.height }))
      n = d.numPages
      z = Math.min(1.5, Math.max(0.6, (box.clientWidth - 60) / v.width))
      requestAnimationFrame(() => box.querySelectorAll('[data-p]').forEach((e) => io.observe(e)))
    }).catch((e) => (err = e.name === 'PasswordException' ? 'This PDF is protected with a password.' : `This PDF could not be opened: ${e.message}`))
    return () => { io.disconnect(); void task.destroy() }
  })
  const scroll = () => { const m = box.scrollTop + box.clientHeight / 2; let h = 0; for (let i = 0; i < n; i++) { h += sizes[i].h * z + 14; if (h > m) { page = i + 1; break } } }
</script>
<div class="w">{#if err}<div class="empty">{err}</div>{/if}
  <div class="scroll b" bind:this={box} onscroll={scroll}>{#each sizes as s, i}<div class="pg" data-p={i + 1} style:width={`${s.w * z}px`} style:height={`${s.h * z}px`}></div>{/each}</div>
  {#if n}<div class="glass pill c"><button class="ib sm" aria-label="Previous page" onclick={() => go(page - 1)}><ChevronLeft size={16} /></button><input class="num" value={page} aria-label="Page" onchange={(e) => go(+e.currentTarget.value)} /><span class="faint num">of {n}</span><button class="ib sm" aria-label="Next page" onclick={() => go(page + 1)}><ChevronRight size={16} /></button><i></i><button class="ib sm" aria-label="Zoom out" onclick={() => { z = Math.max(0.4, z / 1.2); requestAnimationFrame(reset) }}><ZoomOut size={15} /></button><button class="ib sm" aria-label="Zoom in" onclick={() => { z = Math.min(4, z * 1.2); requestAnimationFrame(reset) }}><ZoomIn size={15} /></button></div>{/if}</div>
<style>.w { position: relative; min-height: 0; min-width: 0 } .b { height: 100%; padding: 4px 16px 70px } .pg { background: #fff; border-radius: 5px; margin: 0 auto 14px; position: relative; overflow: hidden; box-shadow: 0 8px 26px rgba(0,0,0,.4) } .pg :global(canvas) { width: 100%; height: 100%; display: block } .pg :global(.textLayer) { inset: 0; user-select: text } .c { background: rgba(20,26,40,.86); position: absolute; bottom: 16px; left: 50%; translate: -50% 0; display: flex; align-items: center; gap: 5px; padding: 5px 7px } .c input { width: 34px; text-align: right } .c i { width: 1px; height: 16px; background: var(--line2); margin: 0 4px }</style>
