<script lang="ts">
  import { told } from '../lib/i18n'
  import { FolderOpen, Plus, ChevronRight, File, Folder, GitBranch, X, RefreshCw, ArrowUpFromLine, ArrowDownToLine, SquareTerminal, Trash2, Minus, MessagesSquare } from '@lucide/svelte'
  import { onMount } from 'svelte'
  import { on, pick, rpc } from '../lib/api'
  import { ask, run, set, st, toast, unsaved } from '../lib/state.svelte'
  import { PROVIDER } from '../lib/ai'
  import { base, when, num } from '../lib/format'
  import Chat from './Chat.svelte'
  import Editor from './Editor.svelte'
  import Diff from './Diff.svelte'
  import Term from './Term.svelte'
  let dirs: string[] = $state(st.s.ui.codeDirs ?? [])
  let dir = $state(st.s.ui.codeDir ?? '')
  let side: 'files' | 'git' | 'sessions' = $state('files')
  let kids: Record<string, any[]> = $state({}), openDirs: Record<string, boolean> = $state({})
  let tabs: { path: string; text: string; hash: string; dirty: boolean; diff?: string }[] = $state([])
  let cur = $state('')
  let git: any = $state(null), msg = $state('')
  let list: any[] = $state([])
  let term = $state(st.s.ui.codeTerm ?? true), chat = $state(true)
  let wChat = $state(st.s.ui.wChat ?? 430), hTerm = $state(st.s.ui.hTerm ?? 220)
  let ed: any = $state(null)
  let conv = $state(0)
  const tab = $derived(tabs.find((t) => t.path === cur))
  onMount(() => { if (dir) void use(dir); const off = [on('conversations', sessions), on('chat', (e) => { if (e.type === 'state' && !e.running && e.conv === conv) void sync() })]; return () => off.forEach((f) => f()) })
  async function use(d: string) {
    dir = d
    if (!dirs.includes(d)) dirs.push(d)
    set({ ui: { codeDir: d, codeDirs: $state.snapshot(dirs) } })
    kids = {}; openDirs = {}; tabs = []; cur = ''; git = null
    await ls('')
    await Promise.all([status(), sessions()])
    const s = list.find((c) => c.dir === d)
    conv = s?.id ?? 0
    st.conv = conv
  }
  async function ls(p: string) { const r = await run('dev.tree', { dir, path: p }); if (r) kids[p] = r.items }
  async function sessions() { list = ((await run('chat.list')) ?? []).filter((c: any) => c.kind === 'code') }
  const status = async () => { git = dir ? await rpc('git.status', { dir }).catch((e) => ({ error: e.message })) : null }
  async function openFile(p: string) {
    if (!tabs.some((t) => t.path === p)) { const r = await run('dev.read', { dir, path: p }); if (!r) return; tabs.push({ path: p, text: r.text, hash: r.hash, dirty: false }) }
    cur = p
  }
  async function showDiff(p: string, staged: boolean) { const r = await run('git.diff', { dir, file: p, staged }); if (!r) return; const k = `${p} (changes)`; tabs = tabs.filter((t) => t.path !== k); tabs.push({ path: k, text: '', hash: '', dirty: false, diff: r.diff }); cur = k }
  $effect(() => { const all = async () => !tabs.some((t) => t.dirty); unsaved.add(all); return () => void unsaved.delete(all) })
  async function save() {
    const t = tab
    if (!t || t.diff !== undefined || !t.dirty) return
    try { const r = await rpc('dev.write', { dir, path: t.path, text: t.text, base: t.hash }); t.hash = r.hash; t.dirty = false; void status() }
    catch (e) { const m = (e as Error).message; if (m.startsWith('CONFLICT') && (await ask('This file changed on disk', 'An agent or another program changed it since you opened it. Replace it with your version?', 'Replace', true))) { const r = await run('dev.write', { dir, path: t.path, text: t.text }); if (r) { t.hash = r.hash; t.dirty = false } } else if (!m.startsWith('CONFLICT')) toast(m, 'error') }
  }
  /** After an agent worked: refresh the tree, git and every open file without unsaved edits. */
  async function sync() {
    await status()
    for (const p of Object.keys(kids)) if (p === '' || openDirs[p]) await rpc('dev.tree', { dir, path: p }).then((r) => (kids[p] = r.items)).catch(() => {})
    for (const t of tabs) if (t.diff === undefined && !t.dirty) await rpc('dev.read', { dir, path: t.path }).then((r) => { if (r.hash !== t.hash) { t.text = r.text; t.hash = r.hash; if (t.path === cur) ed?.reset(r.text) } }).catch(() => {})
  }
  async function session(provider = 'claude-code') {
    const r = await run('chat.save', { kind: 'code', dir, provider, model: '', mode: 'manual' })
    if (r) { await sessions(); conv = r.id; st.conv = r.id; chat = true }
  }
  const act = async (a: any) => { const r = await run('git.act', { dir, ...a }); if (r) { if (a.act === 'commit') msg = ''; if (['pull', 'push', 'commit'].includes(a.act)) toast(r.output?.trim().split('\n').pop() || 'Done', 'ok') } await status() }
  const cc = $derived(list.find((c) => c.id === conv))
  function resize(e: PointerEvent, k: 'chat' | 'term') {
    const x = e.clientX, y = e.clientY, a = wChat, b = hTerm, m = (e: PointerEvent) => { if (k === 'chat') wChat = Math.min(900, Math.max(320, a - (e.clientX - x))); else hTerm = Math.min(600, Math.max(110, b - (e.clientY - y))) }
    const up = () => { removeEventListener('pointermove', m); removeEventListener('pointerup', up); set({ ui: { wChat, hTerm } }) }
    addEventListener('pointermove', m); addEventListener('pointerup', up)
  }
</script>
{#snippet branch(p: string, depth: number)}{#each kids[p] ?? [] as f (f.name)}{@const full = p ? `${p}/${f.name}` : f.name}
  <button class="fl" class:on={cur === full} style:--d={depth} onclick={async () => { if (f.dir) { openDirs[full] = !openDirs[full]; if (openDirs[full]) await ls(full) } else void openFile(full) }}><span class="cr" class:o={openDirs[full]}>{#if f.dir}<ChevronRight size={12} />{/if}</span>{#if f.dir}<Folder size={14} />{:else}<File size={13} />{/if}<span class="cut">{f.name}</span></button>
  {#if f.dir && openDirs[full]}{@render branch(full, depth + 1)}{/if}{/each}{/snippet}
{#if !dir}
  <div class="glass sheet mt"><div class="empty"><SquareTerminal size={32} strokeWidth={1.3} /><h2>Open a project</h2><p>Work on code with Claude Code or Codex, with files, git and terminals beside it.</p><button class="btn go" onclick={async () => { const p = await pick({ folder: true, title: 'Choose a project folder' }); if (p[0]) void use(p[0]) }}><FolderOpen size={15} />Choose a folder</button>{#each dirs as d}<button class="btn quiet" onclick={() => use(d)}>{d}</button>{/each}</div></div>
{:else}
<div class="ws">
  <div class="glass sheet sd"><div class="row top"><select class="field grow" value={dir} aria-label="Project" onchange={async (e) => { if (e.currentTarget.value === '+') { const p = await pick({ folder: true, title: 'Choose a project folder' }); if (p[0]) void use(p[0]); else e.currentTarget.value = dir } else void use(e.currentTarget.value) }}>{#each dirs as d}<option value={d}>{base(d)}</option>{/each}<option value="+">Open another folder…</option></select></div>
    <div class="seg"><button class:on={side === 'files'} onclick={() => (side = 'files')}>Files</button><button class:on={side === 'git'} onclick={() => { side = 'git'; void status() }}>Git{#if git?.files?.length}<span class="num gn">{git.files.length}</span>{/if}</button><button class:on={side === 'sessions'} onclick={() => (side = 'sessions')}>Sessions</button></div>
    <div class="scroll grow">
      {#if side === 'files'}{@render branch('', 0)}
      {:else if side === 'git'}{#if git?.error}<p class="faint pd">{told(git.error)}</p>{:else if git && !git.repo}<div class="pd col g8"><span class="faint">This folder is not a git repository.</span><button class="btn sm" onclick={() => act({ act: 'init' })}>Create one</button></div>{:else if git}
          <div class="row br"><GitBranch size={14} /><span class="cut grow" title={git.remote}>{git.branch}</span><button class="ib sm" title="Pull" aria-label="Pull" onclick={() => act({ act: 'pull' })}><ArrowDownToLine size={13} /></button><button class="ib sm" title="Push" aria-label="Push" onclick={async () => { if (await ask('Push to the remote?', `Your commits are sent to ${git.remote || 'the remote'}.`, 'Push')) void act({ act: 'push' }) }}><ArrowUpFromLine size={13} /></button><button class="ib sm" title="Refresh" aria-label="Refresh" onclick={status}><RefreshCw size={13} /></button></div>
          {#each [['Staged', git.files.filter((f: any) => f.staged), true], ['Changes', git.files.filter((f: any) => f.changed), false]] as [n, l, sg]}{#if l.length}<div class="row cap gh"><span class="grow">{n}</span><button class="ib sm" title={sg ? 'Unstage all' : 'Stage all'} aria-label={sg ? 'Unstage all' : 'Stage all'} onclick={() => act({ act: sg ? 'unstage' : 'stage' })}>{#if sg}<Minus size={13} />{:else}<Plus size={13} />{/if}</button></div>{#each l as f}<div class="fl gf"><button class="cut grow" title={f.path} onclick={() => showDiff(f.path, sg)}>{base(f.path)}</button><span class="s {f.state}">{f.state[0].toUpperCase()}</span><button class="ib sm" aria-label={sg ? 'Unstage' : 'Stage'} onclick={() => act({ act: sg ? 'unstage' : 'stage', file: f.path })}>{#if sg}<Minus size={12} />{:else}<Plus size={12} />{/if}</button></div>{/each}{/if}{/each}
          {#if git.files.some((f: any) => f.staged)}<div class="pd col g8"><textarea class="field" rows="2" placeholder="Commit message" bind:value={msg}></textarea><button class="btn sm go" disabled={!msg.trim()} onclick={() => act({ act: 'commit', message: msg })}>Commit</button></div>{:else if !git.files.length}<p class="faint pd">No changes.</p>{/if}
          {#if git.log.length}<div class="cap gh">History</div>{#each git.log as c}<button class="fl col lg" onclick={async () => { const r = await run('git.diff', { dir, commit: c.hash }); if (r) { const k = `${c.hash} ${c.subject}`; if (!tabs.some((t) => t.path === k)) tabs.push({ path: k, text: '', hash: '', dirty: false, diff: r.diff }); cur = k } }}><span class="cut">{c.subject}</span><span class="faint">{c.hash}, {c.author}, {when(c.ts)}</span></button>{/each}{/if}{/if}
      {:else}<div class="pd col g8"><button class="btn sm go" onclick={() => session()}><Plus size={13} />Claude Code session</button><button class="btn sm" onclick={() => session('codex')}><Plus size={13} />Codex session</button></div>
        {#each list as c (c.id)}<div class="fl ss" class:on={conv === c.id}><button class="grow col" onclick={async () => { if (c.dir && c.dir !== dir) await use(c.dir); conv = c.id; st.conv = c.id; chat = true }}><span class="cut">{c.title}</span><span class="faint cut">{PROVIDER[c.provider].name}, {base(c.dir ?? '')}, {when(c.updated)}</span></button>{#if c.running}<i></i>{/if}<button class="ib sm x" aria-label="Delete session" onclick={async () => { if (await ask('Delete this session?', 'The conversation is removed. The project files are not touched.', 'Delete', true)) { await run('chat.remove', { id: c.id }); if (conv === c.id) conv = st.conv = 0 } }}><Trash2 size={12} /></button></div>{/each}{/if}
    </div></div>
  <div class="mid"><div class="glass sheet ed2"><div class="tabs">{#each tabs as t (t.path)}<div class="tb" class:on={cur === t.path}><button class="cut" title={t.path} onclick={() => (cur = t.path)}>{t.diff !== undefined ? t.path : base(t.path)}{t.dirty ? ' •' : ''}</button><button aria-label="Close" onclick={async () => { if (t.dirty && !(await ask('Close without saving?', `${t.path} has unsaved changes.`, 'Close', true))) return; tabs = tabs.filter((x) => x.path !== t.path); if (cur === t.path) cur = tabs.at(-1)?.path ?? '' }}><X size={11} /></button></div>{/each}<span class="grow"></span><button class="ib sm" class:on={term} title="Terminal" aria-label="Terminal" onclick={() => { term = !term; set({ ui: { codeTerm: term } }) }}><SquareTerminal size={15} /></button><button class="ib sm" class:on={chat} title="Agent" aria-label="Agent" onclick={() => (chat = !chat)}><MessagesSquare size={15} /></button></div>
      <div class="bd">{#if tab}{#key tab.path}{#if tab.diff !== undefined}<div class="scroll" style="height:100%"><Diff unified={tab.diff || ' No changes'} /></div>{:else}<Editor bind:this={ed} text={tab.text} name={base(tab.path) + (tab.path.endsWith('.md') ? '.txt' : '')} change={(x) => { tab.text = x; tab.dirty = true }} {save} />{/if}{/key}{:else}<div class="empty">Choose a file, or start a session and describe what you need.</div>{/if}</div></div>
    {#if term}<!-- svelte-ignore a11y_no_static_element_interactions --><div class="hs" onpointerdown={(e) => resize(e, 'term')}></div><div class="glass sheet tm" style:height={`${hTerm}px`}>{#key dir}<Term {dir} />{/key}</div>{/if}</div>
  {#if chat}<!-- svelte-ignore a11y_no_static_element_interactions --><div class="vs" onpointerdown={(e) => resize(e, 'chat')}></div><div class="glass sheet ct" style:width={`${wChat}px`}>
      {#if conv && cc}<div class="row hd"><b class="cut grow">{told(cc.title) === 'New conversation' ? 'New session' : cc.title}</b><select class="field md2" value={cc.mode} aria-label="Permission" onchange={(e) => run('chat.save', { id: cc.id, mode: e.currentTarget.value })}>{#if cc.provider === 'codex'}<option value="manual">Read only</option><option value="acceptEdits">May edit files</option>{:else}<option value="manual">Ask first</option><option value="acceptEdits">Accept edits</option><option value="plan">Plan only</option>{/if}</select>{#if cc.tokens_out}<span class="faint num" title="Tokens written">{num(cc.tokens_out)}</span>{/if}<button class="ib sm" title="New session" aria-label="New session" onclick={() => session(cc.provider)}><Plus size={15} /></button></div><Chat />
      {:else}<div class="empty"><h2>Start a coding session</h2><p>The agent works in <b>{base(dir)}</b>. It asks before it changes files or runs commands.</p><button class="btn go" onclick={() => session()}>Claude Code</button><button class="btn" onclick={() => session('codex')}>Codex</button></div>{/if}</div>{/if}
</div>{/if}
<style>
  .gn { margin-left: 6px; opacity: .7 } .mt { flex: 1; display: grid; place-items: center } .empty h2 { color: var(--ink); font-size: 1.4em; font-weight: 620 } .ws { flex: 1; display: flex; min-width: 0; min-height: 0 } .sd { width: 236px; flex: none; margin-right: 8px; display: flex; flex-direction: column; padding: 10px 6px 6px; gap: 8px } .top { padding: 0 4px } .seg { margin: 0 4px } .seg button { flex: 1; text-align: center; padding: 0 6px } .pd { padding: 8px 10px } .g8 { gap: 7px }
  .fl { display: flex; align-items: center; gap: 6px; width: 100%; min-height: 26px; padding: 0 8px 0 calc(4px + var(--d, 0) * 13px); border-radius: 7px; color: var(--ink2); font-size: .96em } .fl:hover { background: var(--fill) } .fl.on { background: var(--fill2); color: #fff } .fl :global(svg) { flex: none } .cr { width: 14px; display: grid; color: var(--ink3); transition: transform .15s; flex: none } .cr.o { transform: rotate(90deg) } .br { padding: 2px 6px 4px 10px } .gh { padding: 8px 4px 2px 10px } .gf { padding-left: 10px } .s { font: 600 11px var(--mono) } .s.new, .s.added { color: var(--good) } .s.modified, .s.renamed { color: var(--warn) } .s.deleted { color: var(--bad) } .lg { align-items: flex-start; gap: 0; padding: 5px 10px } .lg .faint { font-size: .9em } .lg .cut { max-width: 100% } .ss { padding: 5px 4px 5px 10px } .ss i { width: 8px; height: 8px; border-radius: 50%; background: var(--accent) } .x { opacity: 0 } .ss:hover .x { opacity: 1 } .ss .faint { font-size: .9em }
  .mid { flex: 1; min-width: 0; display: flex; flex-direction: column } .ed2 { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden } .tabs { display: flex; gap: 3px; padding: 7px 8px 5px; align-items: center; flex: none; min-width: 0 } .tb { display: flex; align-items: center; gap: 5px; height: 28px; padding: 0 7px 0 12px; border-radius: 8px; color: var(--ink3); max-width: 200px; min-width: 0 } .tb.on { background: var(--fill2); color: var(--ink) } .tb > button:last-child { display: grid; opacity: .6 } .bd { flex: 1; min-height: 0 } .bd .empty { height: 100% } .tm { flex: none; display: flex; padding-top: 7px; overflow: hidden } .hs { height: 8px; cursor: ns-resize; flex: none } .vs { width: 8px; cursor: ew-resize; flex: none } .ct { flex: none; display: flex; flex-direction: column; min-width: 0; overflow: hidden } .hd { padding: 8px 8px 7px 16px; border-bottom: 1px solid var(--line); flex: none } .hd b { font-weight: 570 } .md2 { width: 128px; height: 27px; background-position: calc(100% - 15px) 11px, calc(100% - 10px) 11px } .ct .empty { height: 100% }
  .ct :global(.cx) { display: none } .ct :global(.md) { --doc: 14px } .ct :global(.ms) { padding: 16px 16px 6px } .ct :global(.cp) { padding: 4px 10px 10px }
</style>
