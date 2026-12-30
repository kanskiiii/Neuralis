<script lang="ts">
  import { num } from '../lib/format'
  let { sheets, csv, tab = false }: { sheets?: any[]; csv?: string; tab?: boolean } = $props()
  function parse(t: string) {
    const first = t.slice(0, 2000).split('\n')[0], sep = tab ? '\t' : [',', ';', '\t', '|'].reduce((a, b) => (first.split(b).length > first.split(a).length ? b : a), ',')
    const out: string[][] = [], n = t.length
    let r: string[] = [], c = '', q = false
    for (let i = 0; i < n && out.length < 20000; i++) {
      const x = t[i]
      if (q) { if (x === '"') { if (t[i + 1] === '"') { c += '"'; i++ } else q = false } else c += x }
      else if (x === '"' && !c) q = true
      else if (x === sep) { r.push(c); c = '' }
      else if (x === '\n') { r.push(c.replace(/\r$/, '')); out.push(r); r = []; c = '' }
      else c += x
    }
    if (c || r.length) { r.push(c); out.push(r) }
    return [{ name: 'Table', total: out.length, rows: out }]
  }
  const all = $derived(sheets ?? parse(csv ?? ''))
  let cur = $state(0), top = $state(0), h = $state(500), sort = $state({ c: -1, up: true })
  const s = $derived(all[Math.min(cur, all.length - 1)])
  const head = $derived<string[]>(s?.rows[0] ?? [])
  const body = $derived.by(() => { const b = (s?.rows ?? []).slice(1); if (sort.c < 0) return b; const k = sort.c, m = sort.up ? 1 : -1; return [...b].sort((x: any, y: any) => { const a = x[k] ?? '', c = y[k] ?? '', p = +a, q = +c; return m * (a !== '' && c !== '' && !isNaN(p) && !isNaN(q) ? p - q : String(a).localeCompare(String(c))) }) })
  const W = $derived(head.map((x, i) => Math.min(320, Math.max(70, 26 + 7.4 * Math.max(String(x).length, ...(s?.rows ?? []).slice(1, 60).map((r: any) => String(r[i] ?? '').length))))))
  const from = $derived(Math.max(0, Math.floor(top / 28) - 8))
</script>
<div class="g">
  {#if all.length > 1}<div class="ts">{#each all as x, i}<button class:on={cur === i} onclick={() => { cur = i; sort = { c: -1, up: true } }}>{x.name}</button>{/each}</div>{/if}
  {#if s?.error}<div class="empty">{s.error}</div>{:else}
    <div class="scroll grow bx" bind:clientHeight={h} onscroll={(e) => (top = e.currentTarget.scrollTop)}>
      <div class="rw hd"><span class="ix"></span>{#each head as x, i}<button style:width={`${W[i]}px`} class="cut" onclick={() => (sort = { c: i, up: sort.c === i ? !sort.up : true })}>{x || '–'}{sort.c === i ? (sort.up ? ' ↑' : ' ↓') : ''}</button>{/each}</div>
      <div style:height={`${body.length * 28}px`} style="position:relative">{#each body.slice(from, from + Math.ceil(h / 28) + 18) as r, k (from + k)}<div class="rw" style:top={`${(from + k) * 28}px`} style="position:absolute"><span class="ix num">{from + k + 1}</span>{#each head as _, i}<span class="cut" style:width={`${W[i]}px`} title={r[i]}>{r[i] ?? ''}</span>{/each}</div>{/each}</div>
    </div>
    <div class="faint ft num">{num(Math.max(0, s.total - 1))} rows, {head.length} columns{s.total > s.rows.length ? `, first ${num(s.rows.length)} shown` : ''}</div>{/if}
</div>
<style>.g { display: flex; flex-direction: column; min-height: 0; min-width: 0; padding: 0 10px 8px } .ts { display: flex; gap: 4px; padding: 0 4px 6px; overflow: auto } .ts button { padding: 4px 12px; border-radius: 8px; color: var(--ink3); white-space: nowrap } .ts .on { background: var(--fill2); color: #fff } .bx { border-radius: 12px; background: rgba(3,6,13,.32); font-size: 12.5px; user-select: text } .rw { display: flex; height: 28px; align-items: center; min-width: 100%; border-bottom: 1px solid rgba(180,205,255,.05) } .rw > * { padding: 0 10px; flex: none } .rw:not(.hd):hover { background: var(--fill) } .hd { position: sticky; top: 0; background: rgb(22,28,42); z-index: 2; font-weight: 580; border-radius: 12px 12px 0 0 } .ix { width: 54px; color: var(--ink3); text-align: right } .ft { padding: 7px 8px 0 }</style>
