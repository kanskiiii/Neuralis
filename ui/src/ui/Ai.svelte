<script lang="ts">
  import { pop, shade } from '../lib/move'
  import { told } from '../lib/i18n'
  import { Plus, Search, Pin, Trash2, FolderPlus, Settings2, Archive, MessageSquare, SquareTerminal, PanelLeft, Activity, PenLine } from '@lucide/svelte'
  import { on, pick } from '../lib/api'
  import { ask, prompt, run, st, set } from '../lib/state.svelte'
  import { PROVIDER } from '../lib/ai'
  import { base, time, when } from '../lib/format'
  import Chat from './Chat.svelte'
  let list: any[] = $state([]), projects: any[] = $state([])
  let q = $state(''), archived = $state(false), proj = $state(0), edit: any = $state(null)
  let side = $state(st.s.ui.aiSide ?? true), log: any[] = $state([]), showLog = $state(st.s.ui.aiLog ?? false)
  let t = 0
  const load = () => { clearTimeout(t); t = window.setTimeout(async () => { list = (await run('chat.list', { q, archived })) ?? []; projects = (await run('project.list')) ?? [] }, 80) }
  $effect(() => { q; archived; load() })
  $effect(() => on('conversations', load))
  $effect(() => { void run('ai.log', { limit: 120 }).then((l) => (log = l ?? [])); return on('ai_log', (e) => { log.unshift({ id: Math.random(), ...e }); if (log.length > 200) log.length = 200 }) })
  const shown = $derived(list.filter((c) => c.kind === 'chat' && (!proj || c.project === proj)))
  const cur = $derived(list.find((c) => c.id === st.conv))
  async function fresh() {
    if (!proj) return void (st.conv = 0)
    const r = await run('chat.save', { kind: 'chat', project: proj })
    if (r) st.conv = r.id
  }
</script>
<div class="glass sheet ai">
  {#if side}<div class="sd">
    <div class="row"><button class="btn go grow" onclick={fresh}><Plus size={15} />New conversation</button></div>
    <div class="fd"><Search size={13} /><input placeholder="Search conversations" bind:value={q} /></div>
    <div class="row pj"><span class="cap grow">Projects</span><button class="ib sm" title="New project" aria-label="New project" onclick={() => (edit = { name: '', instructions: '', dir: '', context: [] })}><FolderPlus size={14} /></button></div>
    <div class="ps"><button class="item" class:on={!proj} onclick={() => (proj = 0)}>All conversations</button>{#each projects as p}<div class="item" class:on={proj === p.id}><span class="dot" style:--c={p.color}></span><button class="cut grow" onclick={() => (proj = proj === p.id ? 0 : p.id)}>{p.name}</button><button class="ib sm" aria-label="Edit {p.name}" onclick={() => (edit = { ...p })}><Settings2 size={13} /></button></div>{/each}</div>
    <div class="cap hh">{archived ? 'Archive' : 'Conversations'}</div>
    <div class="scroll grow">{#each shown as c (c.id)}<div class="cv" class:on={st.conv === c.id}><button class="grow col" onclick={() => (st.conv = c.id)}><span class="cut">{told(c.title)}</span><span class="faint cut">{PROVIDER[c.provider]?.name}, {when(c.updated)}</span></button>{#if c.running}<i></i>{/if}<span class="ops"><button class="ib sm" aria-label="Rename" title="Rename" onclick={async () => { const n = await prompt('Rename conversation', c.title); if (n) await run('chat.save', { id: c.id, title: n }) }}><PenLine size={12} /></button><button class="ib sm" class:on={c.pinned} aria-label="Pin" title="Pin" onclick={() => run('chat.save', { id: c.id, pinned: !c.pinned })}><Pin size={12} /></button><button class="ib sm" aria-label="Archive" title={archived ? 'Move back' : 'Archive'} onclick={() => run('chat.save', { id: c.id, archived: !archived })}><Archive size={12} /></button><button class="ib sm" aria-label="Delete" title="Delete" onclick={async () => { if (await ask('Delete this conversation?', 'It cannot be brought back.', 'Delete', true)) { await run('chat.remove', { id: c.id }); if (st.conv === c.id) st.conv = 0 } }}><Trash2 size={12} /></button></span></div>{:else}<p class="faint nn">{q ? 'Nothing found.' : 'No conversations yet.'}</p>{/each}</div>
    <button class="item ar" onclick={() => (archived = !archived)}><Archive size={13} />{archived ? 'Back to conversations' : 'Archive'}</button>
  </div>{/if}
  <div class="mn"><div class="tp"><button class="ib sm" class:on={side} title="Conversations" aria-label="Show or hide conversations" onclick={() => { side = !side; set({ ui: { aiSide: side } }) }}><PanelLeft size={15} /></button><span class="cut grow">{cur ? told(cur.title) : 'New conversation'}{#if cur?.project}<span class="faint">{' '}in {projects.find((p) => p.id === cur.project)?.name}</span>{/if}</span>
      {#if cur}<select class="field pr" value={String(cur.project ?? '')} aria-label="Project" onchange={(e) => run('chat.save', { id: cur.id, project: e.currentTarget.value ? +e.currentTarget.value : null })}><option value="">No project</option>{#each projects as p}<option value={String(p.id)}>{p.name}</option>{/each}</select>{/if}
      <button class="ib sm" class:on={showLog} title="What AI accessed" aria-label="What AI accessed" onclick={() => { showLog = !showLog; set({ ui: { aiLog: showLog } }) }}><Activity size={15} /></button></div>
    <Chat /></div>
  {#if showLog}<div class="lg"><div class="cap lh">What AI read and changed</div><div class="scroll grow">{#each log as l (l.id)}<div class="ll"><span class="dot" style:--c={!l.ok ? 'var(--bad)' : l.kind === 'read' ? '#7cc4ff' : l.kind === 'delete' ? 'var(--bad)' : '#c59bff'}></span><span class="col grow"><span class="cut">{l.tool.replace(/^mcp__neuralis__/, '').replace(/_/g, ' ')}</span><span class="faint cut mono" title={l.target}>{l.target}</span>{#if l.detail}<span class="faint cut">{l.detail}</span>{/if}</span><span class="faint num">{time(l.ts)}</span></div>{:else}<p class="faint nn">Nothing yet. Every document an AI reads or changes is listed here.</p>{/each}</div></div>{/if}
</div>
{#if edit}<div class="back" role="presentation" transition:shade onpointerdown={(e) => e.target === e.currentTarget && (edit = null)}><div class="glass over dlg" transition:pop={{ y: 16 }}><h3>{edit.id ? 'Project' : 'New project'}</h3><input class="field" placeholder="Name" bind:value={edit.name} /><label class="col"><span class="cap">Instructions the AI follows in this project</span><textarea class="field" rows="6" bind:value={edit.instructions}></textarea></label><label class="col"><span class="cap">Project folder, for coding sessions</span><div class="row"><input class="field" bind:value={edit.dir} /><button class="btn" onclick={async () => { const p = await pick({ folder: true, title: 'Choose the project folder' }); if (p[0]) edit.dir = p[0] }}>Browse</button></div></label>
    <div class="row">{#if edit.id}<button class="btn bad" onclick={async () => { if (await ask(`Remove ${edit.name}?`, 'Its conversations are kept, without a project.', 'Remove', true)) { await run('project.remove', { id: edit.id }); edit = null; proj = 0; load() } }}>Remove</button>{/if}<span class="grow"></span><button class="btn quiet" onclick={() => (edit = null)}>Cancel</button><button class="btn go" disabled={!edit.name?.trim()} onclick={async () => { if (await run('project.save', $state.snapshot(edit))) { edit = null; load() } }}>Save</button></div></div></div>{/if}
<style>
  .ai { flex: 1; display: flex; min-width: 0; overflow: hidden } .sd { width: 250px; flex: none; border-right: 1px solid var(--line); display: flex; flex-direction: column; padding: 12px 8px 8px; gap: 4px } .fd { display: flex; align-items: center; gap: 8px; height: 31px; padding: 0 10px; margin: 6px 0 2px; border-radius: 9px; background: var(--well); color: var(--ink3) } .fd input { flex: 1; min-width: 0; color: var(--ink) } .pj { padding: 6px 2px 0 10px } .ps { max-height: 190px; overflow: auto } .hh { padding: 10px 10px 4px } .nn { padding: 8px 10px } .ar { color: var(--ink3) }
  .cv { position: relative; display: flex; align-items: center; padding: 6px 10px; border-radius: 10px } .cv:hover { background: var(--fill) } .cv.on { background: var(--fill2) } .cv .faint { font-size: .9em } .cv i { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 10px var(--accent) } .ops { position: absolute; right: 4px; display: none; background: rgb(38,43,54); border-radius: 99px } .cv:hover .ops, .cv:focus-within .ops { display: flex }
  .mn { flex: 1; min-width: 0; display: flex; flex-direction: column } .tp { display: flex; align-items: center; gap: 8px; padding: 9px 12px; border-bottom: 1px solid var(--line); font-weight: 540; flex: none } .pr { width: 140px; height: 27px; font-weight: 430; background-position: calc(100% - 15px) 11px, calc(100% - 10px) 11px }
  .lg { width: 262px; flex: none; border-left: 1px solid var(--line); display: flex; flex-direction: column; padding: 14px 6px 6px } .lh { padding: 0 10px 8px } .ll { display: flex; gap: 9px; padding: 6px 10px; align-items: baseline; font-size: .94em } .ll .dot { align-self: center }
  .back { position: fixed; inset: -10px; z-index: 50; display: grid; place-items: center; background: rgba(4,6,12,.42) } .dlg { width: 480px; padding: 20px 22px; display: grid; gap: 12px } h3 { font-size: 1.2em; font-weight: 620 } label { gap: 5px }
</style>
