<script lang="ts">
  import { ShieldQuestion } from '@lucide/svelte'
  import { run } from '../lib/state.svelte'
  import Diff from './Diff.svelte'
  let { a }: { a: any } = $props()
  let reason = $state(''), busy = $state(false)
  let picks: Record<string, string[]> = $state({})
  const name = $derived(a.tool.replace(/^mcp__neuralis__/, '').replace(/^mcp__(.+?)__/, '$1: ').replace(/_/g, ' '))
  const answer = async (v: any) => { busy = true; await run('ai.answer', { id: a.id, ...v }); busy = false }
  const title = $derived(a.question ? 'A question for you' : a.command ? 'Run this command?' : a.preview?.new !== undefined ? `Change ${a.preview.path ?? 'this file'}?` : `Allow ${name}?`)
</script>
<div class="ap"><div class="row"><ShieldQuestion size={17} /><b class="grow">{title}</b></div>
  {#if a.question}{#each a.input.questions ?? [] as q}<div class="q"><span>{q.question}</span><div class="row wr">{#each q.options ?? [] as o}<button class="tag" class:on={picks[q.question]?.includes(o.label)} title={o.description} onclick={() => { const p = picks[q.question] ?? []; picks[q.question] = q.multiSelect ? (p.includes(o.label) ? p.filter((x) => x !== o.label) : [...p, o.label]) : [o.label] }}>{o.label}</button>{/each}</div></div>{/each}
    <div class="row"><input class="field grow" placeholder="Or answer in your own words" bind:value={reason} /><button class="btn go" disabled={busy} onclick={() => { const answers: Record<string, string> = {}; for (const q of a.input.questions ?? []) answers[q.question] = [...(picks[q.question] ?? []), reason].filter(Boolean).join(', '); void answer({ allow: true, input: { ...$state.snapshot(a.input), answers } }) }}>Answer</button></div>
  {:else}
    {#if a.reason}<p class="dim">{a.reason}</p>{/if}
    {#if a.preview?.new !== undefined && a.preview?.new !== null}<div class="scroll df"><Diff a={a.preview.old ?? ''} b={a.preview.new} /></div>{:else}<pre class="sel">{a.input?.command ?? JSON.stringify(a.input, null, 2)}</pre>{/if}
    <div class="row"><button class="btn go" disabled={busy} onclick={() => answer({ allow: true })}>Allow</button><button class="btn" disabled={busy} onclick={() => answer({ allow: true, always: true })} title="Do not ask again for “{name}” in this conversation">Allow for this conversation</button><span class="grow"></span><input class="field" style="width:190px" placeholder="Reason (optional)" bind:value={reason} /><button class="btn bad" disabled={busy} onclick={() => answer({ allow: false, reason })}>Decline</button></div>
  {/if}</div>
<style>.ap { display: grid; gap: 10px; padding: 14px 15px; border-radius: 16px; background: rgba(255,196,107,.09); box-shadow: inset 0 0 0 1px rgba(255,196,107,.30); animation: i .3s var(--ease) } @keyframes i { from { opacity: 0; transform: translateY(8px) } } .ap > .row:first-child { color: var(--warn) } b { font-weight: 580; overflow-wrap: anywhere } pre { margin: 0; font: 12.5px/1.5 var(--mono); background: rgba(3,6,13,.45); border-radius: 10px; padding: 10px 12px; white-space: pre-wrap; overflow-wrap: anywhere; max-height: 260px; overflow: auto } .df { max-height: 320px; border-radius: 10px; background: rgba(3,6,13,.45) } .q { display: grid; gap: 7px } .wr { flex-wrap: wrap }</style>
