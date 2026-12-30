<script lang="ts">
  import { savePanels, st } from '../lib/state.svelte'
  let { side }: { side: 'left' | 'right' | 'bottom' } = $props()
  const MIN = { left: 200, right: 280, bottom: 150 }, name = { left: 'sidebar', right: 'details panel', bottom: 'activity panel' }
  const max = () => (side === 'bottom' ? innerHeight * 0.65 : innerWidth * (side === 'left' ? 0.3 : 0.42))
  const put = (v: number) => (st.sizes[side] = Math.round(Math.max(MIN[side], Math.min(max(), v))))
  let on = $state(false)
  function move(e: PointerEvent) {
    if (on) put(side === 'left' ? e.clientX - 10 : side === 'right' ? innerWidth - e.clientX - 10 : innerHeight - e.clientY - 10)
  }
  function key(e: KeyboardEvent) {
    const d = ({ left: { ArrowLeft: -16, ArrowRight: 16 }, right: { ArrowLeft: 16, ArrowRight: -16 }, bottom: { ArrowUp: 16, ArrowDown: -16 } } as any)[side][e.key]
    if (d) { put(st.sizes[side] + d); savePanels(); e.preventDefault() }
  }
</script>
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="z {side}" class:on role="separator" tabindex="0" aria-label="Resize the {name[side]}" aria-orientation={side === 'bottom' ? 'horizontal' : 'vertical'} aria-valuenow={st.sizes[side]}
  onpointerdown={(e) => { on = true; document.documentElement.dataset.sizing = ''; e.currentTarget.setPointerCapture(e.pointerId) }} onpointermove={move} onpointerup={() => { on = false; delete document.documentElement.dataset.sizing; savePanels() }} ondblclick={() => { put({ left: 232, right: 320, bottom: 252 }[side]); savePanels() }} onkeydown={key}></div>
<style>
  .z { position: absolute; z-index: 5; touch-action: none; outline: 0 } .z::after { content: ''; position: absolute; border-radius: 9px; background: #fff; opacity: 0; transition: opacity .2s } .z:hover::after, .z.on::after, .z:focus-visible::after { opacity: .5 }
  .left, .right { top: 20px; bottom: 20px; width: 10px; cursor: ew-resize } .left { right: -5px } .right { left: -5px } .left::after, .right::after { left: 4px; width: 3px; height: 44px; top: calc(50% - 22px) }
  .bottom { left: 20px; right: 20px; top: -5px; height: 10px; cursor: ns-resize } .bottom::after { top: 4px; height: 3px; width: 44px; left: calc(50% - 22px) }
</style>
