<script lang="ts">
  import { ChevronRight } from '@lucide/svelte'
  let { text = '' }: { text?: string } = $props()
  const v = $derived.by(() => { try { return { ok: JSON.parse(text) } } catch (e) { return { err: (e as Error).message } } })
  let open: Record<string, boolean> = $state({ '': true })
  let q = $state('')
</script>
{#snippet node(k: string, x: any, path: string, depth: number)}
  {#if x !== null && typeof x === 'object'}
    {@const keys = Object.keys(x)}{@const on = open[path] ?? depth < 2}
    <button class="l" style:--d={depth} onclick={() => (open[path] = !on)}><span class="c" class:on><ChevronRight size={12} /></span>{#if k !== ''}<b>{k}</b>{/if}<span class="faint">{Array.isArray(x) ? `${keys.length} items` : `${keys.length} fields`}</span></button>
    {#if on}{#each keys.slice(0, 500) as c}{@render node(c, x[c], `${path}/${c}`, depth + 1)}{/each}{#if keys.length > 500}<div class="l faint" style:--d={depth + 1}>{keys.length - 500} more, see the source</div>{/if}{/if}
  {:else}<div class="l" class:hit={q && (k + x).toLowerCase().includes(q.toLowerCase())} style:--d={depth}><span class="c"></span><b>{k}</b><span class={x === null ? 'n' : typeof x}>{typeof x === 'string' ? `"${x}"` : String(x)}</span></div>{/if}
{/snippet}
<div class="scroll j">{#if v.err}<p class="bad">This is not valid JSON: {v.err}. Switch to the source to fix it.</p>{:else}<input class="field f" placeholder="Highlight" bind:value={q} />{@render node('', v.ok, '', 0)}{/if}</div>
<style>.j { font: 12.5px/1.5 var(--mono); padding: 4px 16px 40px; position: relative } .f { position: sticky; top: 0; width: 200px; float: right; font-family: inherit; z-index: 2; background: rgba(16,21,33,.9) } .l { display: flex; gap: 8px; align-items: baseline; padding: 2px 6px 2px calc(var(--d) * 18px); border-radius: 6px; user-select: text; width: 100% } button.l:hover { background: var(--fill) } .c { width: 14px; flex: none; color: var(--ink3); display: inline-grid; transition: transform .15s; align-self: center } .c.on { transform: rotate(90deg) } b { font-weight: 500; color: #a9cbff; white-space: nowrap } .string { color: #9fe0b4; overflow-wrap: anywhere } .number { color: #ffb58a } .boolean, .n { color: #c7a1ff } .hit { background: rgba(255,212,121,.16) } .bad { color: var(--bad); padding: 20px }</style>
