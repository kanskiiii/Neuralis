<script lang="ts">
  import { ZoomIn, ZoomOut, Maximize } from '@lucide/svelte'
  let { src, name }: { src: string; name: string } = $props()
  let z = $state(1), x = $state(0), y = $state(0), dim = $state(''), bad = $state(false)
  let d: { x: number; y: number } | null = null
  const zoom = (f: number) => { z = Math.min(16, Math.max(0.1, z * f)); if (z === 1) x = y = 0 }
</script>
<div class="p" role="presentation" onwheel={(e) => { e.preventDefault(); zoom(Math.exp(-e.deltaY * 0.0015)) }} onpointerdown={(e) => { d = { x: e.clientX - x, y: e.clientY - y }; e.currentTarget.setPointerCapture(e.pointerId) }} onpointermove={(e) => { if (d) { x = e.clientX - d.x; y = e.clientY - d.y } }} onpointerup={() => (d = null)}>
  {#if bad}<div class="empty">This image format cannot be shown here.</div>{:else}<img {src} alt={name} draggable="false" style:transform={`translate(${x}px, ${y}px) scale(${z})`} onload={(e) => { const i = e.currentTarget as HTMLImageElement; dim = `${i.naturalWidth} × ${i.naturalHeight}` }} onerror={() => (bad = true)} />{/if}
  <div class="glass pill c"><button class="ib sm" aria-label="Zoom out" onclick={() => zoom(0.8)}><ZoomOut size={15} /></button><span class="num">{Math.round(z * 100)}%</span><button class="ib sm" aria-label="Zoom in" onclick={() => zoom(1.25)}><ZoomIn size={15} /></button><button class="ib sm" aria-label="Fit" onclick={() => { z = 1; x = y = 0 }}><Maximize size={14} /></button><span class="faint">{dim}</span></div>
</div>
<style>.p { position: relative; overflow: hidden; display: grid; place-items: center; min-height: 0; touch-action: none; padding: 10px 20px 60px } img { max-width: 100%; max-height: 100%; object-fit: contain; min-height: 0; border-radius: 6px; user-select: none } .c { background: rgba(20,26,40,.86); position: absolute; bottom: 16px; display: flex; align-items: center; gap: 6px; padding: 5px 14px 5px 7px } .c .num { width: 42px; text-align: center }</style>
