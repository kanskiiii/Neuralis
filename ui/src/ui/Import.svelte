<script lang="ts">
  import { kindColor } from '../lib/looks.svelte'
  import { say } from '../lib/i18n'
  import { FolderPlus, FilePlus2, Globe, RefreshCw, LoaderCircle, X, FolderOpen, Link2, Copy, FolderInput, Unplug, FileUp } from '@lucide/svelte'
  import { pick, desktop } from '../lib/api'
  import { KIND_LABEL } from '../lib/graph'
  import { ask, graph, loadOverview, open, run, set, st, toast, engine } from '../lib/state.svelte'
  import { base, num, size, when } from '../lib/format'
  import Toggle from './Toggle.svelte'
  let paths: string[] = $state([])
  let p: any = $state(null)
  let busy = $state('')
  let mode = $state(st.s.import.mode)
  let dup = $state(st.s.import.skipDuplicates)
  let watch = $state(st.s.import.watch)
  let dest = $state('')
  let only: Set<string> | null = $state(null)
  let result: any = $state(null)
  let url = $state('')
  $effect(() => { if (st.importing.length) { const x = [...st.importing]; st.importing = []; void look(x) } })
  $effect(() => { st.gv; void loadOverview() })
  async function look(x: string[]) {
    if (!x.length) return
    paths = x; result = null; only = null; busy = 'look'
    p = (await run('import.preview', { paths: x })) ?? null
    if (p && !p.folders && !p.already && mode === 'index') mode = 'copy'
    busy = ''
  }
  async function go() {
    if (mode === 'move' && !(await ask(`Move ${num(p.files)} files into the vault?`, 'Each file is copied and checked before its original is removed.', 'Move'))) return
    busy = 'run'
    const r = await run('import.run', { paths, mode, skipDuplicates: dup, watch, dest: dest || undefined, only: mode !== 'index' && only ? [...only] : undefined })
    busy = ''
    if (r) { result = r; p = null; paths = [] }
  }
  const MODES = [['index', Link2, 'Use where they are', 'Files stay in place and are read from there. Changes keep showing up.'], ['copy', Copy, 'Copy into the vault', 'Originals stay untouched. The vault gets its own verified copies.'], ['move', FolderInput, 'Move into the vault', 'Each original is removed only after its copy is verified.']] as const
</script>
<div class="glass sheet im"><div class="scroll grow"><div class="in">
  <h2>Import</h2>
  {#if busy === 'look'}<div class="drop"><span class="spin"><LoaderCircle size={26} /></span><b>Looking through {paths.map(base).join(', ')}</b></div>
  {:else if p}
    <div class="row hd"><b class="cut grow">{paths.map(base).join(', ')}</b><button class="ib sm" aria-label="Cancel" onclick={() => { p = null; paths = [] }}><X size={15} /></button></div>
    <p class="dim">{num(p.files)} files, {size(p.size)}{p.obsidian ? '. This is an Obsidian vault: its links, tags and frontmatter are understood.' : ''}</p>
    <div class="kinds">{#each Object.entries(p.kinds) as [k, n]}<span class="tag"><span class="dot" style:--c={kindColor(st.s.graph, k)}></span>{KIND_LABEL[k]} <b class="num">{num(n as number)}</b></span>{/each}</div>
    <div class="modes">{#each MODES as [k, I, n, d]}<button class:on={mode === k} disabled={k === 'index' && !p.folders && !p.already} onclick={() => (mode = k)}><I size={19} strokeWidth={1.7} /><b>{n}</b><span class="faint">{d}</span></button>{/each}</div>
    {#if mode === 'index'}<div class="row opt"><span class="grow">Watch these folders for changes</span><Toggle on={watch} label="Watch for changes" set={(v) => (watch = v)} /></div>
    {:else}<div class="row opt"><span class="grow">Skip files the vault already has{#if p.duplicates}<span class="faint">{' '}({num(p.duplicates)} found)</span>{/if}</span><Toggle on={dup} label="Skip duplicates" set={(v) => (dup = v)} /></div>
      <div class="row opt"><span class="grow">Destination<br /><span class="faint sel">{dest || st.info.paths.imports}</span></span><button class="btn sm" onclick={async () => { const x = await pick({ folder: true, title: 'Choose a folder inside your vault', start: st.info.paths.vault }); if (x[0]) dest = x[0] }}><FolderOpen size={13} />Change</button></div>
      <details><summary>Choose individual files</summary><div class="scroll files">{#each p.sample as f}<label class="row"><input type="checkbox" checked={!only || only.has(f)} onchange={(e) => { const s = new Set<string>(only ?? p.sample); e.currentTarget.checked ? s.add(f) : s.delete(f); only = s }} /><span class="cut" title={f}>{f}</span></label>{/each}</div>{#if p.files > p.sample.length}<p class="faint">Only the first {p.sample.length} files are listed. Choosing individually imports just the ticked ones.</p>{/if}</details>{/if}
    {#if p.ignoredCount}<details><summary>{num(p.ignoredCount)} folders are left out by your ignore list</summary><div class="scroll files">{#each p.ignored as x}<div class="cut faint">{x}</div>{/each}</div><button class="btn sm" onclick={() => { st.settingsTab = 'indexing'; st.view = 'settings' }}>Change the ignore list</button></details>{/if}
    <div class="row end"><button class="btn go big" disabled={busy === 'run'} onclick={go}>{#if busy === 'run'}<span class="spin"><LoaderCircle size={15} /></span>Importing{:else}Import {num(only ? only.size : p.files)} files{/if}</button></div>
  {:else}
    <div class="drop"><FileUp size={30} strokeWidth={1.4} /><b>{desktop ? 'Drop files or folders anywhere in the window' : 'Choose files or folders'}</b><span class="dim">Notes, documents, spreadsheets, images, code. Folder structure and file names are kept.</span>
      <div class="row"><button class="btn go" onclick={async () => look(await pick({ folder: true, many: true, title: 'Choose folders to import' }))}><FolderPlus size={15} />Choose folders</button><button class="btn" onclick={async () => look(await pick({ many: true, title: 'Choose files to import' }))}><FilePlus2 size={15} />Choose files</button></div></div>
    {#if result}<div class="done"><b>{say(result.added, 'document', 'documents')} added</b>{#if result.duplicates}<span class="dim">{num(result.duplicates)} {result.duplicates === 1 ? 'duplicate' : 'duplicates'} skipped</span>{/if}{#if result.failed}<span class="dim">{num(result.failed)} could only be read in part. They are in the brain with their details.</span>{/if}{#each result.notes ?? [] as n}<span class="dim">{n}</span>{/each}<button class="btn sm go" onclick={() => { st.view = 'universe'; engine.u?.home() }}>See them in the brain</button></div>{/if}
    <form class="row web" onsubmit={async (e) => { e.preventDefault(); busy = 'web'; const r = await run('import.web', { url }); busy = ''; if (r) { url = ''; toast('Page saved as a note', 'ok', { label: 'Open', run: () => open(r.id, r.name) }) } }}><Globe size={16} /><input class="field grow" placeholder="https:// address of a page to keep as a note" bind:value={url} /><button class="btn" disabled={!url || busy === 'web'}>{busy === 'web' ? 'Saving' : 'Save page'}</button></form>
  {/if}
  <div class="row sect"><h3 class="grow">Connected folders</h3><button class="btn sm quiet" disabled={busy === 'scan'} onclick={async () => { busy = 'scan'; const r = await run('root.scan'); busy = ''; if (r) { const a = r.reduce((s: number, x: any) => s + (x.added ?? 0) + (x.changed ?? 0) + (x.removed ?? 0), 0); toast(a ? `${num(a)} changes found` : 'Everything is up to date', 'ok') } }}><RefreshCw size={13} />Scan all</button></div>
  {#each st.overview.roots as r}<div class="root"><FolderOpen size={17} /><span class="col grow"><b class="cut">{r.name}{#if r.kind === 'vault'}<span class="faint">{' '}your vault</span>{/if}</b><span class="faint cut sel">{r.path}</span></span><span class="faint num">{num(r.files)} files, scanned {r.last_scan ? when(r.last_scan) : 'never'}</span><span class="faint">Watch</span><Toggle on={!!r.watch} label="Watch {r.name}" set={async (v) => { await run('root.watch', { id: r.id, on: v }); void loadOverview() }} />
      {#if r.kind !== 'vault'}<button class="ib sm" title="Disconnect" aria-label="Disconnect {r.name}" onclick={async () => { if (await ask(`Disconnect ${r.name}?`, 'Its documents leave the brain. The files on disk are not touched.', 'Disconnect', true)) { await run('root.disconnect', { id: r.id }); void loadOverview() } }}><Unplug size={14} /></button>{/if}</div>{/each}
</div></div></div>
<style>
  .im { flex: 1; display: flex; min-width: 0 } .in { max-width: 760px; margin: 0 auto; padding: 26px 26px 50px; display: grid; gap: 14px } h2 { font-size: 1.6em; font-weight: 640; letter-spacing: -.02em } h3 { font-size: 1.08em; font-weight: 600 }
  .drop { display: grid; justify-items: center; gap: 9px; padding: 44px 20px; border-radius: 20px; background: var(--well); box-shadow: inset 0 0 0 1.5px var(--line2); text-align: center } .drop b { font-size: 1.1em; font-weight: 580 } .drop .row { padding-top: 8px } .spin { display: grid; animation: s 1s linear infinite } @keyframes s { to { transform: rotate(360deg) } }
  .hd b { font-size: 1.15em } .kinds { display: flex; flex-wrap: wrap; gap: 5px } .modes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px } .modes button { display: grid; gap: 5px; padding: 14px; border-radius: 14px; background: var(--fill); align-content: start; transition: .2s } .modes button:hover { background: var(--fill2) } .modes .on { background: color-mix(in srgb, var(--accent) 17%, transparent); box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--accent) 70%, transparent) } .modes button:disabled { opacity: .35 } .modes .faint { font-size: .92em; line-height: 1.4 }
  .opt { min-height: 36px } .files { max-height: 210px; padding: 8px 4px; font-size: .93em; display: grid; gap: 4px } details summary { color: var(--ink2); cursor: default } .end { justify-content: flex-end } .big { height: 38px; padding: 0 20px; border-radius: 12px } .done { display: grid; gap: 4px; padding: 14px 16px; border-radius: 14px; background: rgba(111,220,160,.10); justify-items: start } .web { color: var(--ink3) } .sect { padding-top: 12px }
  .root { display: flex; align-items: center; gap: 11px; padding: 10px 12px; border-radius: 12px; background: var(--fill); min-width: 0 } .root b { font-weight: 560 } .root .num { white-space: nowrap }
</style>
