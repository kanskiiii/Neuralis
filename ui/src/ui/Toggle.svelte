<script lang="ts">
  let { on = false, set, label = '' }: { on?: boolean; set: (v: boolean) => void; label?: string } = $props()
</script>
<button class:on role="switch" aria-checked={on} aria-label={label} onclick={() => set(!on)}><i></i></button>
<style>
  button { width: 38px; height: 22px; border-radius: 99px; background: rgba(150,175,215,.22); position: relative; transition: background .25s; flex: none; box-shadow: inset 0 1px 3px rgba(0,0,0,.3) }
  i { position: absolute; top: 2px; left: 2px; width: 18px; height: 18px; border-radius: 50%; background: #fff; box-shadow: 0 1px 4px rgba(0,0,0,.4); transition: transform .3s var(--ease), width .2s }
  .on { background: var(--accent) } .on i { transform: translateX(16px) } button:active i { width: 21px } .on:active i { transform: translateX(13px) }
</style>
