<script lang="ts">
  let { value = 0, min = 0, max = 1, step = 0.01, set, label = '', show = (v: number) => (max <= 3 ? `${Math.round(v * 100)}%` : String(Math.round(v * 100) / 100)) }: { value?: number; min?: number; max?: number; step?: number; set: (v: number) => void; label?: string; show?: (v: number) => string } = $props()
</script>
<label class="s"><input type="range" {min} {max} {step} {value} aria-label={label} style:--p={`${((value - min) / (max - min)) * 100}%`} oninput={(e) => set(+e.currentTarget.value)} /><span class="num">{show(value)}</span></label>
<style>
  .s { display: flex; align-items: center; gap: 10px; min-width: 190px } span { width: 44px; text-align: right; color: var(--ink2); font-size: .92em }
  input { appearance: none; flex: 1; height: 22px; background: none; min-width: 80px }
  input::-webkit-slider-runnable-track { height: 6px; border-radius: 9px; box-shadow: inset 0 1px 2px rgba(0,0,0,.35); background: linear-gradient(90deg, #fff var(--p), rgba(255,255,255,.17) var(--p)) }
  input::-webkit-slider-thumb { appearance: none; width: 25px; height: 17px; margin-top: -5.5px; border-radius: 99px; background: linear-gradient(180deg, #fff, #e3e8ef); box-shadow: 0 2px 7px rgba(0,0,0,.5), inset 0 1px 0 #fff; transition: transform .4s var(--spring), background .2s } input:hover::-webkit-slider-thumb { transform: scale(1.08) } input:active::-webkit-slider-thumb { transform: scale(1.28); background: rgba(255,255,255,.62) }
</style>
