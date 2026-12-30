<script lang="ts">
  import { CircleAlert, CircleCheck, X } from '@lucide/svelte'
  import { rpc } from '../lib/api'
  import { graph, run, st, toast, open, ask, startChat } from '../lib/state.svelte'
  import { GROUP_ICON } from '../lib/icons'
  import { PALETTES } from '../lib/looks.svelte'
  const PALETTE = PALETTES.spectrum.list
  import { base, date, time } from '../lib/format'
  import Toggle from './Toggle.svelte'
  import Diff from './Diff.svelte'
  const d = $derived(st.dialog)
  let v = $state('')
  let g: any = $state({})
  let rule = $state({ type: 'tag', value: '' })
  let old: any = $state(null)
  $effect(() => {
    const x = st.dialog
    if (!x) return
    v = x.value ?? ''
    if (x.kind === 'group') void group(x)
    if (x.kind === 'version') { old = null; Promise.all([run('file.version', { id: x.v.id }), run('file.read', { id: x.id })]).then(([a, b]) => (old = { a: a?.text ?? null, b: b?.text ?? '' })) }
    if (x.kind === 'askabout') v = 'Summarize this and tell me how it connects to the rest of my notes.'
  })
  async function group(x: any) {
    if (x.group) return void (g = JSON.parse(JSON.stringify(x.group)))
    const rules: any[] = []
    for (const r of x.rules ?? []) rules.push({ type: 'file', value: (await rpc('node.card', { id: r.id })).path })
    if (x.from) rules.push({ type: 'folder', value: (await rpc('node.card', { id: x.from.id })).path })
    g = { name: x.from?.name ?? '', color: PALETTE[st.groups.length % PALETTE.length], icon: 'circle', note: '', rules, parent: null, pinned: 0, hidden: 0, visible: 1, favorite: 0 }
  }
  const close = () => { const x = st.dialog; st.dialog = null; x?.done?.(x.kind === 'confirm' ? false : null) }
  const ok = (r: any) => { const x = st.dialog; st.dialog = null; x.done(r) }
  function addRule() {
    const val = rule.value.trim()
    if (!val) return
    g.rules.push({ type: rule.type, value: rule.type === 'tag' ? val.replace(/^#/, '').toLowerCase() : val })
    rule.value = ''
  }
  async function saveGroup() {
    addRule()
    const { id, name, color, icon, note, rules, parent, pinned, hidden, visible, favorite } = $state.snapshot(g) as any
    if (await run('group.save', { id, name, color, icon, note, rules, parent, pinned: !!pinned, hidden: !!hidden, visible: !!visible, favorite: !!favorite })) { st.dialog = null; toast(id ? 'Group saved' : 'Group created', 'ok') }
  }
  /** Every folder with its real path, for the rule picker. */
  async function folders() {
    const out = await Promise.all(graph.nodes.filter((n) => n.id < 0).slice(0, 400).map((n) => rpc('node.card', { id: n.id }).then((c) => ({ path: c.path as string, label: n.folder ? `${graph.get(n.folder)?.name} / ${n.name}` : n.name })).catch(() => null)))
    return out.filter((x) => x !== null).sort((a, b) => a.path.localeCompare(b.path))
  }
  const auto = (el: HTMLElement) => { el.focus(); if (el instanceof HTMLInputElement) el.select() }
</script>
<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && st.dialog) { e.preventDefault(); close() } }} />
{#if d}
  <div class="back" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && close()}>
    <div class="glass dlg {d.kind}" role="dialog" aria-modal="true" aria-label={d.title ?? d.kind}>
      {#if d.kind === 'confirm'}
        <h3>{d.title}</h3><p class="dim" style="white-space: pre-line; max-height: 46vh; overflow: auto">{d.text}</p>
        <div class="end"><button class="btn quiet" onclick={close}>Cancel</button><button class="btn {d.danger ? 'bad' : 'go'}" use:auto onclick={() => ok(true)}>{d.yes}</button></div>
      {:else if d.kind === 'prompt'}
        <h3>{d.title}</h3><form onsubmit={(e) => { e.preventDefault(); ok(v) }}><label class="col"><span class="cap">{d.hint}</span><input class="field" bind:value={v} use:auto /></label><div class="end"><button type="button" class="btn quiet" onclick={close}>Cancel</button><button class="btn go">{d.yes}</button></div></form>
      {:else if d.kind === 'askabout'}
        <h3>Ask about {d.name}</h3><textarea class="field" rows="3" bind:value={v}></textarea><div class="end"><button class="btn quiet" onclick={close}>Cancel</button><button class="btn go" onclick={() => { const x = d; st.dialog = null; void startChat(v, [{ type: x.id > 0 ? 'file' : 'folder', id: x.id, name: x.name }]) }}>Ask</button></div>
      {:else if d.kind === 'version'}
        <div class="row"><h3 class="grow">{d.name}, {date(d.v.ts)} {time(d.v.ts)}</h3><button class="ib" aria-label="Close" onclick={close}><X size={16} /></button></div>
        {#if old}{#if old.a === null}<p class="dim">This version is not text, so it cannot be shown. You can still restore it.</p>{:else}<div class="scroll df"><Diff a={old.a} b={old.b} /></div><p class="faint">Red lines are only in this older version, green lines only in the current one.</p>{/if}
          <div class="end"><button class="btn go" onclick={async () => { const x = d; if (await run('file.restore', { id: x.v.id })) { st.dialog = null; toast('Restored. The version you had is kept too.', 'ok'); st.gv++; open(x.id, x.name) } }}>Restore this version</button></div>{/if}
      {:else if d.kind === 'group'}
        <h3>{g.id ? 'Edit group' : 'New group'}</h3>
        <div class="row"><input class="field grow" placeholder="Name" bind:value={g.name} use:auto /><input type="color" bind:value={g.color} aria-label="Colour" /></div>
        <div class="sw">{#each PALETTE as c}<button style:background={c} class:on={g.color === c} aria-label="Colour {c}" onclick={() => (g.color = c)}></button>{/each}</div>
        <div class="ics">{#each Object.entries(GROUP_ICON) as [k, I]}<button class="ib" class:on={g.icon === k} aria-label={k} onclick={() => (g.icon = k)}><I size={16} /></button>{/each}</div>
        <textarea class="field" rows="2" placeholder="What it holds (optional)" bind:value={g.note}></textarea>
        <div class="cap">Includes everything that matches</div>
        <div class="rules">{#each g.rules ?? [] as r, i}<span class="tag"><span class="faint">{r.type}</span><span class="cut" title={r.value}>{r.type === 'cluster' ? (graph.clusterOf.get(+r.value)?.label ?? r.value) : r.type === 'tag' ? '#' + r.value : base(r.value)}</span><button aria-label="Remove" onclick={() => g.rules.splice(i, 1)}><X size={11} /></button></span>{:else}<span class="faint">Nothing yet. Add a tag, a folder or a subject.</span>{/each}</div>
        <div class="row"><select class="field" style="width:110px" bind:value={rule.type} onchange={() => (rule.value = '')}><option value="tag">Tag</option><option value="folder">Folder</option><option value="cluster">Subject</option></select>
          {#if rule.type === 'cluster'}<select class="field grow" bind:value={rule.value} onchange={addRule}><option value="">Choose a subject</option>{#each graph.clusters as c}<option value={String(c.id)}>{c.label}</option>{/each}</select>
          {:else if rule.type === 'folder'}<select class="field grow" bind:value={rule.value} onchange={addRule}><option value="">Choose a folder</option>{#await folders() then f}{#each f as x}<option value={x.path}>{x.label}</option>{/each}{/await}</select>
          {:else}<input class="field grow" list="alltags" placeholder="Tag" bind:value={rule.value} onkeydown={(e) => e.key === 'Enter' && addRule()} /><datalist id="alltags">{#each st.overview.tags as t}<option value={t.tag}></option>{/each}</datalist><button class="btn" onclick={addRule}>Add</button>{/if}</div>
        <div class="row"><span class="grow">Inside</span><select class="field" style="width:220px" value={g.parent === null || g.parent === undefined ? '' : String(g.parent)} onchange={(e) => (g.parent = e.currentTarget.value ? +e.currentTarget.value : null)}><option value="">The spine itself</option>{#each st.groups.filter((x) => x.id !== g.id) as x}<option value={String(x.id)}>{x.name}</option>{/each}</select></div>
        <div class="row"><span class="grow">Pinned to the top</span><Toggle on={!!g.pinned} label="Pinned" set={(x) => (g.pinned = +x)} /></div>
        <div class="row"><span class="grow">Colours its documents in the brain</span><Toggle on={!!g.visible} label="Colours documents" set={(x) => (g.visible = +x)} /></div>
        <div class="row"><span class="grow">Hidden from the spine</span><Toggle on={!!g.hidden} label="Hidden" set={(x) => (g.hidden = +x)} /></div>
        <div class="end">{#if g.id}<button class="btn bad" onclick={async () => { const x = $state.snapshot(g) as any; if (await ask(`Remove the group ${x.name}?`, 'Only the group goes away. Its documents stay where they are.', 'Remove', true)) await run('group.remove', { id: x.id }) }}>Remove</button><span class="grow"></span>{/if}<button class="btn quiet" onclick={close}>Cancel</button><button class="btn go" disabled={!g.name?.trim()} onclick={saveGroup}>{g.id ? 'Save' : 'Create'}</button></div>
      {/if}
    </div>
  </div>
{/if}
<div class="toasts" aria-live="polite">{#each st.toasts as t (t.id)}<div class="glass t {t.kind}">{#if t.kind === 'error'}<CircleAlert size={16} />{:else if t.kind === 'ok'}<CircleCheck size={16} />{/if}<span class="sel">{t.text}</span>{#if t.act}<button class="btn sm" onclick={() => { t.act!.run(); st.toasts = st.toasts.filter((x) => x.id !== t.id) }}>{t.act.label}</button>{/if}<button class="ib sm" aria-label="Dismiss" onclick={() => (st.toasts = st.toasts.filter((x) => x.id !== t.id))}><X size={13} /></button></div>{/each}</div>
<style>
  .back { position: fixed; inset: 0; z-index: 90; display: grid; place-items: center; background: rgba(4,6,12,.42); animation: f .18s; padding: 20px } @keyframes f { from { opacity: 0 } }
  .dlg { width: min(430px, 100%); max-height: 90vh; overflow: auto; padding: 20px 22px; display: grid; gap: 12px; background: rgba(17,22,35,.88); border-radius: 22px; animation: p .3s var(--ease) } @keyframes p { from { opacity: 0; transform: scale(.95) translateY(8px) } } .dlg.group { width: min(500px, 100%) } .dlg.version { width: min(880px, 100%) }
  h3 { font-size: 1.2em; font-weight: 620 } form { display: grid; gap: 14px } label.col { gap: 5px } .end { display: flex; justify-content: flex-end; gap: 8px; padding-top: 4px } .df { max-height: 60vh; border-radius: 12px; background: rgba(3,6,13,.45) }
  .sw { display: flex; gap: 7px; flex-wrap: wrap } .sw button { width: 20px; height: 20px; border-radius: 50% } .sw .on { box-shadow: 0 0 0 2px #151a28, 0 0 0 4px #fff } .ics { display: flex; flex-wrap: wrap; gap: 2px } .rules { display: flex; flex-wrap: wrap; gap: 5px } .rules .tag { max-width: 220px } .rules button { display: grid }
  input[type=color] { width: 32px; height: 32px } input[type=color]::-webkit-color-swatch-wrapper { padding: 0 } input[type=color]::-webkit-color-swatch { border: 0; border-radius: 9px }
  .toasts { position: fixed; bottom: 20px; left: 50%; translate: -50% 0; z-index: 95; display: grid; gap: 8px; justify-items: center } .t { display: flex; align-items: center; gap: 10px; padding: 9px 9px 9px 15px; border-radius: 14px; max-width: 560px; background: rgba(20,26,40,.86); animation: p .3s var(--ease) } .t.error { color: #ffc2c2 } .t.ok :global(svg:first-child) { color: var(--good) }
</style>
