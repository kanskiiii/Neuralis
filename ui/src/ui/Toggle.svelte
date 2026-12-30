<script lang="ts">
  let { on = false, set, label = '' }: { on?: boolean; set: (v: boolean) => void; label?: string } = $props()
</script>
<button class:on role="switch" aria-checked={on} aria-label={label} onclick={() => set(!on)}><i></i></button>
<style>
  button { width: 44px; height: 24px; border-radius: 99px; background: rgba(0,0,0,.3); position: relative; transition: background .3s; flex: none; box-shadow: var(--sunk) }
  i { position: absolute; top: 3px; left: 3px; width: 24px; height: 18px; border-radius: 99px; background: linear-gradient(180deg, #fff, #dfe4ec); box-shadow: 0 1px 5px rgba(0,0,0,.45), inset 0 1px 0 #fff; transition: transform .5s var(--spring), scale .3s var(--ease) }
  .on { background: color-mix(in srgb, var(--accent) 76%, #3a4150) } .on i { transform: translateX(14px) } button:active i { scale: 1.14 1.08 }
</style>
