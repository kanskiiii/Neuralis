<script lang="ts">
  import { diff, type Line } from '../lib/diff'
  let { a = '', b = '', unified = '' }: { a?: string | null; b?: string | null; unified?: string } = $props()
  const lines = $derived<Line[]>(unified ? unified.split('\n').map((l) => ({ t: l.startsWith('+++') || l.startsWith('---') || l.startsWith('@@') || l.startsWith('diff ') || l.startsWith('index ') ? '…' : l[0] === '+' ? '+' : l[0] === '-' ? '-' : ' ', s: /^[+\- ]/.test(l) && !/^(\+\+\+|---)/.test(l) ? l.slice(1) : l })) : diff(a ?? '', b ?? ''))
</script>
<div class="d">{#each lines.slice(0, 6000) as l}<div class={l.t === '+' ? 'p' : l.t === '-' ? 'm' : l.t === '…' ? 'f' : ''}><i>{l.t === '…' ? '' : l.t}</i><span>{l.s || ' '}</span></div>{:else}<div class="f"><i></i><span>No differences</span></div>{/each}</div>
<style>.d { font: 12.5px/1.6 var(--mono); padding: 8px 0; user-select: text; min-width: max-content } .d > div { display: flex; padding-right: 16px; white-space: pre } i { width: 28px; text-align: center; font-style: normal; color: var(--ink3); flex: none; user-select: none } .p { background: rgba(90,220,140,.13); color: #c4f3d5 } .m { background: rgba(255,100,100,.13); color: #ffcaca } .f { color: var(--ink3) }</style>
