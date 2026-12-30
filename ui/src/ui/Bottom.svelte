<script lang="ts">
  import { told } from '../lib/i18n'
  import { Trash2, Plus, X, CircleCheck, CircleAlert, LoaderCircle } from '@lucide/svelte'
  import { EDGES } from '../lib/graph'
  import { ask, engine, graph, lightFor, reveal, run, select, st, SIGNAL, type Ev } from '../lib/state.svelte'
  import { date, num, source, time } from '../lib/format'
  import { lens } from '../lib/lens'
  import Term from './Term.svelte'
  const CATS = [['files', 'Files'], ['imports', 'Imports'], ['connections', 'Connections'], ['ai', 'AI'], ['indexing', 'Indexing'], ['groups', 'Groups'], ['errors', 'Errors']]
  let off: string[] = $state([])
  const list = $derived(st.events.filter((e) => !off.includes(e.cat)))
  function go(e: Ev) {
    if (!st.space) st.view = 'universe'
    const pair = e.related?.find(Array.isArray) as number[] | undefined
    if (pair && graph.get(pair[0]) && graph.get(pair[1])) {
      const ids = [...new Set((e.related as number[][]).flat())]
      if (ids.length <= 2) select(pair[0], { fly: true })
      else { st.sel = 0; st.multi = []; engine.u?.emphasize(new Set(ids), 0.12); engine.u?.frameSet(ids) }
    } else if (e.file && graph.get(e.file)) reveal(e.file)
    else { const ids = (e.related as number[]).filter((x) => graph.get(x)); if (ids.length) { engine.u?.emphasize(new Set(ids), 0.12); engine.u?.frameSet(ids) } }
    setTimeout(() => lightFor(e), 500)
  }
  async function clear() {
    if (await ask('Clear the activity list?', 'Only the list is cleared. Your documents, connections and timeline are kept.', 'Clear')) { await run('activity.clear'); st.events = [] }
  }
</script>
<div class="glass b" use:lens={{ depth: 34, blur: 12 }}>
  <div class="hd"><div class="seg">{#each [['activity', 'Activity'], ['terminal', 'Terminal'], ['tasks', 'Tasks']] as [k, n]}<button class:on={st.bottomTab === k} onclick={() => (st.bottomTab = k as any)}>{n}</button>{/each}</div>
    {#if st.bottomTab === 'activity'}<div class="cats">{#each CATS as [k, n]}<button class="tag" class:on={!off.includes(k)} onclick={() => (off = off.includes(k) ? off.filter((x) => x !== k) : [...off, k])}>{n}</button>{/each}</div><span class="grow"></span><button class="ib sm" title="Clear the list" aria-label="Clear the list" onclick={clear}><Trash2 size={14} /></button>{/if}
    {#if st.bottomTab !== 'activity'}<span class="grow"></span>{/if}
    <button class="ib sm" aria-label="Close the panel" onclick={() => (st.panels.bottom = false)}><X size={15} /></button></div>
  {#if st.bottomTab === 'activity'}
    <div class="scroll grow ls">
      {#each list.slice(0, 300) as e (e.id)}<button class="ev" onclick={() => go(e)}><span class="faint num tm" title={date(e.ts)}>{time(e.ts)}</span><span class="dot" style:--c={SIGNAL(e)}></span><span class="cut grow">{told(e.text)}</span>{#if e.status === 'pending'}<span class="tag">Waiting</span>{/if}<span class="faint src">{source(e.source)}</span></button>
      {:else}<div class="empty">Activity appears here as your knowledge changes.</div>{/each}
    </div>
  {:else if st.bottomTab === 'terminal'}<Term />
  {:else}
    <div class="scroll grow ls">{#each [...st.tasks].reverse() as t (t.id)}<div class="ev tk"><span style:color={t.status === 'error' ? 'var(--bad)' : t.status === 'ok' ? 'var(--good)' : 'var(--accent)'} class:spin={t.status === 'running'}>{#if t.status === 'ok'}<CircleCheck size={15} />{:else if t.status === 'error'}<CircleAlert size={15} />{:else}<LoaderCircle size={15} />{/if}</span><span class="col grow"><span class="cut">{told(t.title)}</span><span class="faint cut">{t.status === 'running' ? `${num(t.done)} of ${num(t.total)}` : told(t.text)}</span></span>{#if t.status === 'running'}<progress value={t.done} max={Math.max(1, t.total)}></progress>{/if}<span class="faint num">{time(t.started)}</span></div>{:else}<div class="empty">Long jobs such as imports and backups show their progress here.</div>{/each}</div>
  {/if}
</div>
<style>
  .b { height: 100%; display: flex; flex-direction: column; overflow: hidden } .hd { display: flex; align-items: center; gap: 10px; padding: 8px 8px 6px 10px; flex: none } .cats { display: flex; gap: 4px; overflow: auto } .cats::-webkit-scrollbar { display: none }
  .ls { padding: 0 8px 8px } .ev { display: flex; align-items: center; gap: 11px; width: 100%; min-height: 29px; padding: 3px 10px; border-radius: 8px; content-visibility: auto; contain-intrinsic-size: 29px } .ev:hover { background: var(--fill) } .tm { width: 38px } .src { font-size: .9em; white-space: nowrap } .tk { padding: 6px 10px } .spin { display: grid; animation: s 1s linear infinite } @keyframes s { to { transform: rotate(360deg) } }
  progress { width: 160px; height: 5px; appearance: none } progress::-webkit-progress-bar { background: var(--fill2); border-radius: 9px } progress::-webkit-progress-value { background: var(--accent); border-radius: 9px; transition: width .3s }
</style>
