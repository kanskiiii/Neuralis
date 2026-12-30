<script lang="ts">
  let { value = 0, min = 0, max = 1, step = 0.01, set, label = '', show = (v: number) => (max <= 3 ? `${Math.round(v * 100)}%` : String(Math.round(v * 100) / 100)) }: { value?: number; min?: number; max?: number; step?: number; set: (v: number) => void; label?: string; show?: (v: number) => string } = $props()
</script>
<label class="s"><input type="range" {min} {max} {step} {value} aria-label={label} style:--p={`${((value - min) / (max - min)) * 100}%`} oninput={(e) => set(+e.currentTarget.value)} /><span class="num">{show(value)}</span></label>
<style>
  .s { display: flex; align-items: center; gap: 10px; min-width: 190px } span { width: 44px; text-align: right; color: var(--ink2); font-size: .92em }
  input { appearance: none; flex: 1; height: 22px; background: none; min-width: 80px }
  input::-webkit-slider-runnable-track { height: 6px; border-radius: 9px; background: linear-gradient(90deg, #eaf2ff var(--p), rgba(160,190,235,.2) var(--p)) }
  input::-webkit-slider-thumb { appearance: none; width: 18px; height: 18px; margin-top: -6px; border-radius: 50%; background: #fff; box-shadow: 0 1px 5px rgba(0,0,0,.5); transition: transform .2s } input:active::-webkit-slider-thumb { transform: scale(1.15) }
</style>
