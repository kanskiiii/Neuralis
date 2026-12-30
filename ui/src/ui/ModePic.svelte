<script lang="ts">
  import { ENVS, MODES, palette, PALETTES } from '../lib/looks.svelte'
  import THUMBS from '../lib/thumbs.json'
  let { mode, env = '', colors = '' }: { mode: string; env?: string; colors?: string } = $props()
  const list = $derived((PALETTES[colors]?.list ?? palette.list).slice(0, 3))
  // The files of a real arrangement, a third of them in each of the first three colours.
  const parts = $derived.by(() => { const s = atob((THUMBS as Record<string, string>)[MODES[mode]?.flat] ?? ''), d = ['', '', '']; for (let i = 0; i < s.length; i += 2) d[Math.floor((i / s.length) * 3)] += `M${s.charCodeAt(i) / 4} ${s.charCodeAt(i + 1) / 4}h0`; return d })
</script>
<svg viewBox="0 0 64 40" style:background={env ? ENVS[env]?.css : '#0b0d13'} aria-hidden="true" preserveAspectRatio="xMidYMid slice">
  {#each parts as d, i}<path {d} fill="none" stroke={list[i]} stroke-width=".8" stroke-linecap="round" stroke-opacity=".9" />{/each}
</svg>
<style>svg { display: block; width: 100%; height: 100% }</style>
