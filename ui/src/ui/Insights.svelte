<script lang="ts">
  import { swap } from '../lib/move'
  import { Check, X, Sparkles, Link2, Plus, Trash2, PenLine, FileQuestion } from '@lucide/svelte'
  import { ask, graph, newNote, open, prompt, reveal, run, st, startChat, toast } from '../lib/state.svelte'
  import { clusterColor } from '../lib/looks.svelte'
  import { dirOf, num, size, when } from '../lib/format'
  import { on, rpc } from '../lib/api'
  import Diff from './Diff.svelte'
  const tab = $derived(st.insTab)
  let gaps: any = $state(null), dups: any = $state(null), sug: any[] = $state([]), props: any[] = $state([]), gone: any[] = $state([])
  let peek: Record<number, any> = $state({})
  async function load() {
    ;[sug, props] = await Promise.all([run('edge.suggestions').then((x) => x ?? []), run('proposals').then((x) => x ?? [])])
    st.proposals = sug.length + props.length
    if (tab === 'gaps' || !gaps) gaps = await run('gaps')
    if (tab === 'dups') dups = await run('duplicates')
    if (tab === 'gone') gone = (await run('file.deleted')) ?? []
  }
  $effect(() => { st.gv; tab; void load() })
  $effect(() => on('proposals', load))
  const decide = async (id: number, yes: boolean) => { if (await run('proposal.decide', { id, yes })) toast(yes ? 'Applied' : 'Rejected', 'ok'); void load() }
  const TASKS = [['Find missing connections', 'Look through my vault for documents that are clearly related but not connected. Read the most promising ones, then use suggest_connection for each real relationship, with a short explanation and an honest confidence. Aim for up to 15 good suggestions rather than many weak ones.'], ['Suggest a better folder structure', 'Study my folder structure and suggest a clearer one. Explain it briefly, then use organize_notes with the moves so I can review them. Do not move anything without my approval.'], ['Tag untagged documents', 'Find documents without tags (search is:untagged) and propose a few useful tags for the most important ones, reusing tags that already exist.'], ['Find outdated information', 'Look for notes that contradict each other or look outdated. List them with the reason, and link the documents.'], ['Summarize important documents', 'Find the 10 most connected documents that have no summary yet, read them and store a two sentence summary for each with set_summary.'], ['Spot inconsistent names', 'Look for inconsistent file naming in my vault and propose better names with rename_note, so I can review each.']]
</script>
<div class="glass sheet ins"><div class="hd"><h2>Insights</h2><span class="grow"></span><div class="seg">{#each [['review', `To review${st.proposals ? ` (${st.proposals})` : ''}`], ['gaps', 'Gaps'], ['dups', 'Duplicates'], ['ai', 'Ask AI'], ['gone', 'Deleted']] as [k, n]}<button class:on={tab === k} onclick={() => (st.insTab = k)}>{n}</button>{/each}</div></div>
  <div class="scroll grow bd" use:swap={tab}>
    {#if tab === 'review'}
      {#if !sug.length && !props.length}<div class="empty"><Sparkles size={26} strokeWidth={1.4} /><p>Nothing waits for you.<br />Changes and connections that AI suggests appear here before they count.</p><button class="btn" onclick={() => (st.insTab = 'ai')}>Ask AI to look through your vault</button></div>{/if}
      {#if props.length}<div class="row"><h3 class="grow">Proposed changes</h3></div>{#each props as p (p.id)}<div class="c"><div class="row"><b class="grow">{p.client}: {p.tool.replace(/_/g, ' ')}</b><span class="faint">{when(p.ts)}</span><button class="btn sm go" onclick={() => decide(p.id, true)}><Check size={13} />Apply</button><button class="btn sm" onclick={() => decide(p.id, false)}>Reject</button></div>
          {#if p.reason}<p class="dim">{p.reason}</p>{/if}
          {#if p.tool === 'organize_notes'}<div class="mv">{#each (p.args.moves ?? []).slice(0, 60) as m}<div class="row"><span class="cut">{m.note}</span><span class="faint">to</span><b class="cut">{m.folder}</b></div>{/each}</div>
          {:else if peek[p.id]}<div class="scroll df"><Diff a={peek[p.id].old ?? ''} b={peek[p.id].new ?? ''} /></div>{:else if ['update_note', 'create_note'].includes(p.tool)}<button class="btn sm quiet" onclick={async () => (peek[p.id] = await run('proposal.preview', { id: p.id }))}>Show the change</button>
          {:else}<p class="mono faint">{JSON.stringify(p.args)}</p>{/if}</div>{/each}{/if}
      {#if sug.length}<div class="row"><h3 class="grow">Suggested connections</h3><button class="btn sm quiet" onclick={async () => { if (await ask(`Approve all ${sug.length}?`, 'They become part of the graph, marked as AI and approved by you.', 'Approve all')) for (const s of sug) await run('edge.review', { id: s.id, status: 'approved' }) }}>Approve all</button></div>
        {#each sug as s (s.id)}<div class="c"><div class="row"><button class="cut lk" onclick={() => s.aId && reveal(s.aId)}><span class="dot" style:--c={clusterColor(graph.get(s.aId)?.cluster ?? 0)}></span>{s.aName}</button><span class="rl">{s.rel}</span><button class="cut lk" onclick={() => s.bId && reveal(s.bId)}><span class="dot" style:--c={clusterColor(graph.get(s.bId)?.cluster ?? 0)}></span>{s.bName}</button><span class="grow"></span>
              <button class="ib sm" title="Change the wording" aria-label="Change the wording" onclick={async () => { const r = await prompt('How are they related?', s.rel); if (r) await run('edge.review', { id: s.id, status: 'pending', rel: r }) }}><PenLine size={13} /></button><button class="btn sm go" onclick={() => run('edge.review', { id: s.id, status: 'approved' })}><Check size={13} />Approve</button><button class="btn sm" onclick={() => run('edge.review', { id: s.id, status: 'rejected' })}>Reject</button></div>
            <p class="dim">{s.note}</p><span class="faint">{s.provider}{s.confidence !== null ? ` is ${Math.round(s.confidence * 100)}% sure` : ''}, {when(s.created)}. This is a suggestion, not a fact.</span></div>{/each}{/if}
    {:else if tab === 'gaps' && gaps}
      <div class="st"><div><b class="num">{num(gaps.missing.length)}</b><span class="faint">pairs with similar text but no link</span></div><div><b class="num">{num(gaps.isolatedCount)}</b><span class="faint">documents connected only by their folder</span></div><div><b class="num">{num(gaps.brokenCount)}</b><span class="faint">links that lead nowhere</span></div></div>
      {#if gaps.missing.length}<h3>Probably missing links</h3>{#each gaps.missing.slice(0, 60) as m}<div class="ln"><button class="cut" onclick={() => reveal(m.a)}>{m.aName}</button><span class="faint">and</span><button class="cut" onclick={() => reveal(m.b)}>{m.bName}</button><span class="faint cut grow">both about {m.shared.join(', ')}</span><span class="faint num">{Math.round(m.w * 100)}%</span><button class="btn sm" onclick={async () => { if (await run('edge.add', { a: m.a, b: m.b, rel: 'relates to' })) toast('Connected', 'ok') }}><Link2 size={12} />Connect</button></div>{/each}{/if}
      {#if gaps.broken.length}<h3>Broken links</h3>{#each gaps.broken.slice(0, 100) as b}<div class="ln"><button class="cut" onclick={() => open(b.file)}>{b.name}</button><span class="faint">points to</span><span class="cut grow" style="color:var(--bad)">{b.target}</span><button class="btn sm" onclick={() => newNote({ title: b.target.split('/').pop().replace(/\.md$/, '') })}><Plus size={12} />Create it</button></div>{/each}{/if}
      {#if gaps.isolated.length}<h3>Isolated documents</h3>{#each gaps.isolated.slice(0, 150) as n}<div class="ln"><FileQuestion size={14} /><button class="cut" onclick={() => reveal(n.id)}>{n.name}</button><span class="faint cut grow">{dirOf(n.path)}</span><span class="faint">{when(n.modified)}</span></div>{/each}{/if}
    {:else if tab === 'dups' && dups}
      <p class="dim">{dups.same.length ? `${num(dups.same.length)} sets of identical files take up ${size(dups.wasted)} more than needed.` : 'No identical files.'}</p>
      {#each dups.same as g}<div class="c"><span class="faint">{size(g.size)} each</span>{#each g.files as f, i}<div class="row"><button class="cut lk" onclick={() => reveal(f.id)}>{f.name}</button><span class="faint cut grow">{dirOf(f.path)}</span><button class="ib sm" aria-label="Delete this copy" title="Delete this copy" onclick={async () => { if (await ask('Delete this copy?', `${f.path} moves to the recycle bin. ${g.files.length - 1} identical ${g.files.length > 2 ? 'copies stay' : 'copy stays'}.`, 'Delete', true)) await run('file.delete', { id: f.id }) }}><Trash2 size={13} /></button></div>{/each}</div>{/each}
      {#if dups.near.length}<h3>Nearly the same text</h3>{#each dups.near as n}<div class="ln"><button class="cut" onclick={() => reveal(n.a)}>{n.aName}</button><span class="faint">and</span><button class="cut" onclick={() => reveal(n.b)}>{n.bName}</button><span class="grow"></span><span class="faint num">{Math.round(n.w * 100)}% alike</span></div>{/each}{/if}
    {:else if tab === 'ai'}
      <p class="dim">Each of these starts a conversation with your chosen provider. It needs permission to read the vault, and whatever it proposes waits for your review.</p>
      <div class="tk">{#each TASKS as [n, p]}<button onclick={() => { st.view = 'ai'; void startChat(p) }}><b>{n}</b><span class="faint">{p.split('.')[0]}.</span></button>{/each}</div>
    {:else if tab === 'gone'}
      <p class="dim">Text files you deleted here whose last version is still kept.</p>{#each gone as g}<div class="ln"><span class="cut">{g.path.split(/[\\/]/).pop()}</span><span class="faint cut grow">{dirOf(g.path)}</span><span class="faint">{when(g.ts)}</span><button class="btn sm" onclick={async () => { const r = await run('file.restore', { id: g.id }); if (r) { toast('Restored', 'ok'); void load(); open(r.id) } }}>Restore</button></div>{:else}<div class="empty">Nothing here.</div>{/each}
    {/if}
  </div></div>
<style>
  .ins { flex: 1; display: flex; flex-direction: column; min-width: 0 } .hd { display: flex; align-items: center; padding: 14px 16px 10px 20px } h2 { font-size: 1.35em; font-weight: 620 } .bd { padding: 4px 20px 40px; display: flex; flex-direction: column; gap: 8px } h3 { font-size: 1.05em; font-weight: 600; margin: 14px 0 2px }
  .c { padding: 12px 14px; border-radius: 14px; background: var(--fill); display: grid; gap: 6px; flex: none } .c b { font-weight: 570 } .lk { display: inline-flex; align-items: center; gap: 8px; font-weight: 540; max-width: 34% } .lk:hover { text-decoration: underline; text-underline-offset: 3px } .rl { color: #c9a8ff; white-space: nowrap } .df { max-height: 300px; border-radius: 10px; background: var(--well) } .mv { display: grid; gap: 2px; font-size: .95em }
  .st { display: grid; grid-template-columns: repeat(3, 1fr); gap: 22px; padding: 4px 0 8px } .st div { display: grid } .st b { font-size: 1.9em; font-weight: 600; letter-spacing: -.03em } .ln { display: flex; align-items: center; gap: 9px; min-height: 34px; padding: 2px 6px 2px 10px; margin: 0 -10px; border-radius: 9px; flex: none } .ln:hover { background: var(--fill) } .ln > button.cut { max-width: 32%; font-weight: 500 } .ln > button.cut:hover { text-decoration: underline; text-underline-offset: 3px }
  .tk { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 8px } .tk button { display: grid; gap: 4px; padding: 14px 16px; border-radius: 14px; background: var(--fill); align-content: start } .tk button:hover { background: var(--fill2) } .tk b { font-weight: 580 } .empty :global(svg) { margin: 0 auto }
</style>
