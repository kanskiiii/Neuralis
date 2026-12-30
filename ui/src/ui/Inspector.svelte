<script lang="ts">
  import { told } from '../lib/i18n'
  import { ExternalLink, FolderOpen, Star, Crosshair, PenLine, Trash2, Link2, Route, X, Check, Plus, ArrowUpRight, ArrowDownLeft, FilePlus2, Sparkles, Layers, Unlink } from '@lucide/svelte'
  import { rpc, fileUrl } from '../lib/api'
  import { EDGE_LABEL, KINDS } from '../lib/graph'
  import { showPath, ask, closeTab, engine, focus, graph, newNote, open, prompt, reveal, run, select, st, toast, loadOverview } from '../lib/state.svelte'
  import { clusterColor, inkColor } from '../lib/looks.svelte'
  import { KIND_ICON } from '../lib/icons'
  import { date, dirOf, num, size, time, when } from '../lib/format'
  import { lens } from '../lib/lens'
  let c: any = $state(null)
  let rel: any = $state({ items: [], broken: [] })
  let versions: any[] = $state([])
  let tab = $state('links')
  let tagIn = $state('')
  let more = $state(40)
  $effect(() => {
    const id = st.sel
    st.gv
    if (!id) return void (c = null)
    void load(id)
  })
  let seen = 0
  async function load(id: number) {
    try {
      const [a, b] = await Promise.all([rpc('node.card', { id }), rpc('node.relations', { id })])
      if (id !== st.sel) return
      if (seen !== id) { more = 40; tab = 'links' }
      seen = id
      c = a; rel = b
      versions = id > 0 ? await rpc('file.versions', { id }) : []
    } catch { c = null }
  }
  const KIND = $derived(c ? c.kind : 'other')
  const shown = $derived(tab === 'back' ? rel.items.filter((r: any) => r.kind === 'link' && !r.out || r.kind === 'reference') : tab === 'like' ? rel.items.filter((r: any) => ['similar', 'name', 'tag', 'project', 'meta'].includes(r.kind)) : rel.items)
  async function rename() {
    const n = await prompt('Rename', c.name, 'Links that point to it are updated', 'Rename')
    if (n && n !== c.name) { const r = await run('file.move', { id: c.id, name: n }); if (r) toast(r.updated ? `Renamed, and ${r.updated} linking notes updated` : 'Renamed', 'ok') }
  }
  async function del(ids: number[]) {
    if (st.s.general.confirmDelete && !(await ask(ids.length > 1 ? `Delete ${ids.length} documents?` : `Delete ${c?.name}?`, 'It moves to the recycle bin, and its last version stays in version history.', 'Delete', true))) return
    if (await run('file.delete', { ids })) { ids.forEach(closeTab); select(0) }
  }
  async function connect() {
    st.palette = 'connect'
  }
  async function tags(list: string[]) { await run('node.tags', { id: c.id, tags: list }); tagIn = ''; void loadOverview() }
  const group = () => (st.dialog = { kind: 'group', group: null, rules: (st.multi.length > 1 ? st.multi : [st.sel]).filter((x) => x > 0).map((id) => ({ type: 'file', id })) })
</script>

<div class="glass in" use:lens={{ depth: 36, blur: 12 }}>
  {#if st.multi.length > 1}
    <div class="hd"><b>{num(st.multi.length)} selected</b><span class="grow"></span><button class="ib sm" aria-label="Clear the selection" onclick={() => select(0)}><X size={15} /></button></div>
    <div class="acts"><button class="btn sm" onclick={group}><Layers size={13} />Make a group</button>
      {#if st.multi.length === 2}<button class="btn sm" title="Light up what lies between them" onclick={() => showPath(st.multi[0], st.multi[1])}><Route size={13} />How are they connected?</button><button class="btn sm" onclick={async () => { const [a, b] = st.multi; const l = await prompt('Connect these two', 'relates to', 'How are they related?', 'Connect'); if (l !== null && (await run('edge.add', { a, b, rel: l }))) toast('Connected', 'ok') }}><Link2 size={13} />Connect</button>{/if}
      <button class="btn sm bad" onclick={() => del(st.multi.filter((x) => x > 0))}><Trash2 size={13} />Delete</button></div>
    <div class="scroll grow">{#each st.multi.slice(0, 300) as id}{@const n = graph.get(id)}{#if n}{@const I = KIND_ICON[KINDS[n.kind]]}<div class="item"><span class="ki" style:color={inkColor(n.cluster)}><I size={14} /></span><button class="cut grow" onclick={() => select(id, { fly: true })}>{n.name}</button><button class="ib sm" aria-label="Remove {n.name} from the selection" onclick={() => { st.multi = st.multi.filter((x) => x !== id); st.sel = st.multi[0] ?? 0; focus() }}><X size={13} /></button></div>{/if}{/each}</div>
  {:else if c}
    {@const I = KIND_ICON[KIND] ?? KIND_ICON.other}
    <div class="hd"><span class="ki" style:color={c.color || clusterColor(graph.get(c.id)?.cluster ?? 0)}><I size={18} /></span><span class="grow"></span>
      {#if c.id > 0}<button class="ib sm" class:on={c.favorite} aria-label="Favorite" title="Favorite" onclick={() => run('node.favorite', { id: c.id, on: !c.favorite }).then(() => { c.favorite = !c.favorite; void loadOverview() })}><Star size={15} fill={c.favorite ? 'currentColor' : 'none'} /></button>{/if}
      <button class="ib sm" title="Fly to it" aria-label="Show in the brain" onclick={() => reveal(c.id)}><Crosshair size={15} /></button><button class="ib sm" title="Close" aria-label="Close" onclick={() => select(0)}><X size={15} /></button></div>
    <div class="scroll grow body">
      <h3 class="sel">{c.name}</h3>
      {#if c.title && c.id > 0 && c.title !== c.name.replace(/\.[^.]+$/, '')}<div class="dim">{c.title}</div>{/if}
      <div class="faint path sel" title={c.path}>{dirOf(c.path)}</div>
      {#if c.error}<div class="err">{c.error}</div>{/if}
      {#if c.kind === 'image' && c.size < 3e7}<img src={fileUrl(c.id)} alt={c.name} />{/if}
      <div class="acts">{#if c.id > 0}<button class="btn sm go" onclick={() => open(c.id, c.name)}>Open</button>{/if}<button class="btn sm" onclick={connect}><Link2 size={13} />Connect</button>{#if c.id > 0}<button class="ib sm" title="Rename" aria-label="Rename" onclick={rename}><PenLine size={14} /></button>{/if}
        <button class="ib sm" title={c.id > 0 ? 'New note linked to this' : 'New note here'} aria-label="New note" onclick={() => newNote(c.id > 0 ? { link: c.id } : { dir: c.path })}><FilePlus2 size={14} /></button><button class="ib sm" title="Ask about it" aria-label="Ask the assistant about it" onclick={() => { st.dialog = { kind: 'askabout', id: c.id, name: c.name } }}><Sparkles size={14} /></button>
        <button class="ib sm" title="Show in its folder" aria-label="Show in its folder" onclick={() => run('file.reveal', { id: c.id })}><FolderOpen size={14} /></button>{#if c.id > 0}<button class="ib sm" title="Open with its own app" aria-label="Open with its own app" onclick={() => run('file.open', { id: c.id })}><ExternalLink size={14} /></button><button class="ib sm" title="Delete" aria-label="Delete" onclick={() => del([c.id])}><Trash2 size={14} /></button>{/if}</div>
      {#if c.summary}<div class="sum"><p class="sel">{c.summary}</p><span class="faint">Written by {c.summary_by}</span></div>{:else if c.preview}<p class="pre sel">{c.preview}</p>{/if}
      <div class="tags">{#each c.tags as t}<span class="tag">#{t}{#if c.manual?.includes(t)}<button aria-label="Remove {t}" onclick={() => tags(c.manual.filter((x: string) => x !== t))}><X size={11} /></button>{/if}</span>{/each}
        {#if c.id > 0}<input class="addtag" placeholder="+ tag" bind:value={tagIn} onkeydown={(e) => e.key === 'Enter' && tagIn.trim() && tags([...(c.manual ?? []), tagIn])} />{/if}</div>
      <dl><dt>Created</dt><dd>{date(c.created)}</dd><dt>Changed</dt><dd title={time(c.modified)}>{when(c.modified)}</dd><dt>Size</dt><dd>{size(c.size)}</dd>{#if c.words}<dt>Words</dt><dd>{num(c.words)}</dd>{/if}{#if c.items !== undefined}<dt>Holds</dt><dd>{num(c.items)} items</dd>{/if}{#if c.meta?.width}<dt>Dimensions</dt><dd>{c.meta.width} × {c.meta.height}</dd>{/if}{#if c.cluster}<dt>Subject</dt><dd><button class="lk" onclick={async () => { const id = graph.get(c.id)!.cluster, n = await prompt('Name this subject', c.cluster); if (n) run('cluster.rename', { id, label: n }) }}>{c.cluster}</button></dd>{/if}
        <dt>Colour</dt><dd class="row"><input type="color" value={c.color || clusterColor(graph.get(c.id)?.cluster ?? 0)} onchange={(e) => run('node.color', { id: c.id, color: e.currentTarget.value })} aria-label="Colour of this node" />{#if c.color}<button class="lk" onclick={() => run('node.color', { id: c.id, color: null })}>Reset</button>{/if}</dd></dl>
      <div class="tabs"><button class:on={tab === 'links'} onclick={() => (tab = 'links')}>Connections <span class="faint num">{rel.items.length}</span></button><button class:on={tab === 'back'} onclick={() => (tab = 'back')}>Backlinks</button><button class:on={tab === 'like'} onclick={() => (tab = 'like')}>Related</button>{#if versions.length}<button class:on={tab === 'old'} onclick={() => (tab = 'old')}>Versions</button>{/if}</div>
      {#if tab === 'old'}
        {#each versions as v}<div class="item"><span class="grow col"><span>{date(v.ts)}, {time(v.ts)}</span><span class="faint">{size(v.size)}, before a change by {v.source === 'user' ? 'you' : v.source.replace('ai:', '')}</span></span><button class="btn sm" onclick={() => (st.dialog = { kind: 'version', v, id: c.id, name: c.name })}>View</button></div>{/each}
      {:else}
        {#each shown.slice(0, more) as r (r.id + r.kind)}{@const J = KIND_ICON[r.type] ?? KIND_ICON.other}
          <div class="rel" class:sug={r.status === 'pending'}><span class="ki" style:color={inkColor(graph.get(r.id)?.cluster ?? 0)}><J size={14} /></span>
            <button class="grow col" onclick={() => select(r.id, { fly: true })} ondblclick={() => open(r.id, r.name)}><span class="cut">{r.name}</span><span class="faint why">{r.rel && r.edge ? `${r.rel}. ` : ''}{told(r.why) || EDGE_LABEL[r.kind]}{#if r.provider}<i> Suggested by {r.provider}{r.confidence ? `, ${Math.round(r.confidence * 100)}% sure` : ''}</i>{/if}</span></button>
            {#if r.status === 'pending'}<button class="ib sm" aria-label="Approve" title="Approve" onclick={() => run('edge.review', { id: r.edge, status: 'approved' })}><Check size={14} /></button><button class="ib sm" aria-label="Reject" title="Reject" onclick={() => run('edge.review', { id: r.edge, status: 'rejected' })}><X size={14} /></button>
            {:else if r.edge}<button class="ib sm" aria-label="Remove this connection" title="Remove this connection" onclick={() => run('edge.remove', { id: r.edge })}><Unlink size={13} /></button>
            {:else if r.kind === 'link'}<span class="faint" title={r.out ? 'Links to it' : 'Links here'}>{#if r.out}<ArrowUpRight size={13} />{:else}<ArrowDownLeft size={13} />{/if}</span>{/if}</div>
        {:else}<p class="faint none">{tab === 'back' ? 'Nothing links here yet.' : tab === 'like' ? 'Nothing similar was found.' : 'No connections yet. Link it from another note or connect it here.'}</p>{/each}
        {#if shown.length > more}<button class="btn sm quiet" onclick={() => (more += 100)}>Show more</button>{/if}
        {#if tab === 'links' && rel.broken.length}<div class="cap bk">Broken links</div>{#each rel.broken as b}<div class="item"><span class="cut grow" style="color:var(--bad)">{b}</span><button class="btn sm" onclick={() => newNote({ title: b.split('/').pop() })}><Plus size={12} />Create</button></div>{/each}{/if}
      {/if}
    </div>
  {/if}
</div>
<style>
  .in { height: 100%; display: flex; flex-direction: column; padding: 6px 6px 8px } .hd { display: flex; align-items: center; gap: 3px; height: 38px; padding: 0 6px 0 12px; flex: none } .body { padding: 0 12px 12px } .ki { display: grid; flex: none }
  h3 { font-size: 1.22em; font-weight: 620; line-height: 1.25; letter-spacing: -.01em; overflow-wrap: anywhere } .path { font-size: .88em; margin: 3px 0 10px; overflow-wrap: anywhere; line-height: 1.35 } img { width: 100%; max-height: 190px; object-fit: contain; border-radius: 11px; background: rgba(0,0,0,.28); margin-bottom: 10px }
  .acts { display: flex; flex-wrap: wrap; gap: 3px 5px; align-items: center; margin-bottom: 12px } .in > .acts { padding: 4px 12px } .pre { color: var(--ink2); font-size: .95em; margin-bottom: 11px } .sum { background: rgba(176,123,255,.10); border-radius: 11px; padding: 9px 11px; margin-bottom: 11px; font-size: .95em } .err { color: #ffb4b4; background: rgba(255,110,110,.10); border-radius: 10px; padding: 7px 10px; margin-bottom: 10px; font-size: .93em }
  .tags { display: flex; flex-wrap: wrap; gap: 4px; margin-bottom: 12px } .tag button { display: grid; opacity: .6 } .addtag { width: 74px; height: 22px; padding: 0 9px; border-radius: 99px; box-shadow: inset 0 0 0 1px var(--line); font-size: .9em }
  dl { display: grid; grid-template-columns: 88px 1fr; gap: 4px 8px; margin: 0 0 14px; font-size: .95em } dt { color: var(--ink3) } dd { margin: 0; color: var(--ink2) } .lk { color: var(--ink2); text-decoration: underline; text-decoration-color: var(--line2); text-underline-offset: 3px } .lk:hover { color: #fff } input[type=color] { width: 20px; height: 18px } input[type=color]::-webkit-color-swatch-wrapper { padding: 0 } input[type=color]::-webkit-color-swatch { border: 0; border-radius: 5px }
  .tabs { display: flex; gap: 14px; border-bottom: 1px solid var(--line); margin-bottom: 6px; overflow: auto } .tabs::-webkit-scrollbar { display: none } .tabs button { padding: 7px 0; color: var(--ink3); font-weight: 540; white-space: nowrap; border-bottom: 1.5px solid transparent } .tabs .on { color: var(--ink); border-color: var(--accent) }
  .rel { display: flex; align-items: center; gap: 9px; padding: 6px 4px 6px 8px; margin: 0 -8px; border-radius: 9px } .rel:hover { background: var(--fill) } .why { font-size: .88em; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden } .why i { font-style: normal; color: #b99cf0 } .sug { background: rgba(176,123,255,.08) } .none { padding: 12px 0 } .bk { padding: 12px 0 2px } .item { margin: 0 -8px; width: calc(100% + 16px) }
</style>
