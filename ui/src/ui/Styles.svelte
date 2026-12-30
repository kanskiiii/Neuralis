<script lang="ts">
  import { t } from '../lib/i18n'
  import { GROUPS, MODES } from '../lib/looks.svelte'
  import { lookNow, setMode } from '../lib/state.svelte'
  import ModePic from './ModePic.svelte'
  let { about = false }: { about?: boolean } = $props()
  const home = $derived(Object.keys(GROUPS).find((g) => GROUPS[g].includes(lookNow().mode)) ?? 'Mind')
  let pick = $state(''), open = $derived(pick || home)
</script>
<div class="chips" role="tablist">{#each Object.keys(GROUPS) as g}<button role="tab" aria-selected={open === g} class:on={open === g} onclick={() => (pick = g)}>{t(g)}</button>{/each}</div>
<div class="modes" class:about>{#each GROUPS[open] as k (k)}{@const m = MODES[k]}<button class:on={lookNow().mode === k} title={m.about} onclick={() => setMode(k)}><span class="pv"><ModePic mode={k} /></span><b>{m.name}</b>{#if about}<span class="faint">{m.about}</span>{/if}</button>{/each}</div>
<style>
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 8px } .chips button { height: 26px; padding: 0 10px; border-radius: 99px; font-size: .9em; color: var(--ink2); transition: background .18s, color .18s } .chips button:hover { color: var(--ink); background: var(--fill) } .chips .on { background: var(--fill2); color: #fff }
  .modes { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px 6px; font-size: .84em; line-height: 1.2; color: var(--ink2) } .modes button { display: grid; gap: 5px; justify-items: center; align-content: start; text-align: center; min-width: 0 } .modes b { font-weight: 480 } .modes .on { color: #fff }
  .pv { width: 100%; aspect-ratio: 1.55; border-radius: 10px; overflow: hidden; box-shadow: inset 0 0 0 1px var(--line); transition: box-shadow .2s } button:hover .pv { box-shadow: 0 0 0 1px var(--line2) } .modes .on .pv { box-shadow: 0 0 0 1.5px var(--accent), 0 4px 18px -6px var(--accent) }
  .about { font-size: 1em; max-height: min(520px, 62vh); overflow-y: auto; gap: 6px } .about button { justify-items: stretch; text-align: left; gap: 3px; padding: 6px 6px 9px; border-radius: 14px } .about button:hover { background: var(--fill) } .about b { font-weight: 560; padding: 4px 4px 0; color: var(--ink) } .about .faint { font-size: .87em; line-height: 1.35; padding: 0 4px }
</style>
