<script lang="ts">let { size = 16, draw = false }: { size?: number; draw?: boolean } = $props()</script>
<svg class:draw width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={draw ? 1.1 : 1.9} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path pathLength="1" d="M3.2 13.2C2.6 8 6.4 4.2 11.6 4.2c5.4 0 9.2 3.3 9.2 7.4 0 2.4-1.5 3.9-3.8 4.1-1.6.1-2.2.5-2.2 1.5l.5 3.2" /><path pathLength="1" d="M3.2 13.2c.3 2 2 3 4.1 2.9 2.3-.1 4.6-.4 6.2-1.7" /><path pathLength="1" d="M7 9.8c1.5-1.4 3.2-1.2 4.4 0 1.1 1.1 2.7 1.2 4-.2" />
</svg>
<style>.draw path { stroke-dasharray: 1; animation: d 2.2s var(--ease) infinite alternate } .draw path:nth-child(2) { animation-delay: .25s } .draw path:nth-child(3) { animation-delay: .5s } @keyframes d { from { stroke-dashoffset: 1 } to { stroke-dashoffset: 0 } }</style>
