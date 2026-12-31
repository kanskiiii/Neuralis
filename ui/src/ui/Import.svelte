<script lang="ts">
  import { kindColor } from '../lib/looks.svelte'
  import { say, told } from '../lib/i18n'
  import { fold, pop } from '../lib/move'
  import { FolderPlus, FilePlus2, Globe, RefreshCw, LoaderCircle, X, FolderOpen, Link2, Copy, FolderInput, FolderSync, Unplug, FileUp, Check, CircleCheck, CircleAlert } from '@lucide/svelte'
  import { pick, desktop } from '../lib/api'
  import { KIND_LABEL } from '../lib/graph'
  import { ask, importFiles, loadOverview, open, run, scanAll, st, toast, engine } from '../lib/state.svelte'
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
  let url = $state('')
  $effect(() => { if (st.importing.length) { const x = [...st.importing]; st.importing = []; void look(x) } })
  $effect(() => { st.gv; void loadOverview() })
  async function look(x: string[]) {
    if (!x.length) return
    paths = x; st.outcome = null; only = null; busy = 'look'
    p = (await run('import.preview', { paths: x })) ?? null
    if (p && !p.folders && !p.already && mode === 'index') mode = 'copy'
    busy = ''
  }
  async function go() {
    if (mode === 'move' && !(await ask(`Move ${num(p.files)} files into the vault?`, 'Each file is copied and checked before its original is removed.', 'Move'))) return
    const was = p, from = paths
    p = null
    if (!(await importFiles({ paths, mode, skipDuplicates: dup, watch, dest: dest || undefined, only: mode !== 'index' && only ? [...only] : undefined }))) { p = was; paths = from }
  }
  const j = $derived(st.job)
  const o = $derived(st.outcome)
  const STEPS: Record<string, [string, string]> = { look: ['Look', 'Looking for files'], copy: ['Copy', 'Copying into the vault'], read: ['Read', 'Reading the contents'], connect: ['Connect', 'Finding connections'] }
  const steps = $derived(['look', ...(/copy|move/.test(j?.job) ? ['copy'] : []), 'read', 'connect'])
  /** How much is done. Copying counts bytes, because one film can be larger than a thousand notes. */
  const share = $derived(j?.part ?? (j?.total ? j.done / j.total : 0))
  /** Time left, once there is enough to tell. */
  const left = $derived.by(() => { const t = Date.now() - (j?.since ?? 0); return share && t > 3000 ? Math.ceil(((t / share) * (1 - share)) / 1000) : 0 })
  const MODES = [['index', Link2, 'Use where they are', 'Files stay in place and are read from there. Changes keep showing up.'], ['copy', Copy, 'Copy into the vault', 'Originals stay untouched. The vault gets its own verified copies.'], ['move', FolderInput, 'Move into the vault', 'Each original is removed only after its copy is verified.']] as const
</script>
<div class="glass sheet im"><div class="scroll grow"><div class="in">
  <h2>Import</h2>
  {#if st.busy}<div class="job" role="status" in:pop={{ y: 14 }}>
    <div class="row"><span class="spin"><LoaderCircle size={20} /></span><b class="grow">{j.job === 'scan' && j.step === 'look' ? `Scanning ${j.file}` : STEPS[j.step]?.[1]}</b>{#if j.total}<b class="num pc">{Math.floor(share * 100)}%</b>{/if}</div>
    <div class="track" class:any={!j.total} role="progressbar" aria-label="Progress" aria-valuenow={j.total ? Math.floor(share * 100) : undefined}><i style:width={j.total ? `${share * 100}%` : null}></i></div>
    <div class="row dim info">{#if j.total}<span class="num">{num(j.done)} of {num(j.total)} files</span><span class="cut grow faint">{j.file}</span>{#if left}<span class="num">{left < 60 ? `about ${left} s left` : `about ${Math.ceil(left / 60)} min left`}</span>{/if}{:else}<span>{j.step === 'connect' ? 'Links, tags and similar texts' : 'This takes a moment in large folders'}</span>{/if}</div>
    <ol>{#each steps as s, i}{@const at = steps.indexOf(j.step)}<li class:past={i < at} class:now={i === at} aria-current={i === at ? 'step' : undefined}><span>{#if i < at}<Check size={12} strokeWidth={3} />{:else}{i + 1}{/if}</span>{STEPS[s][0]}</li>{/each}</ol>
    <p class="faint">You can go on working. The sidebar shows how far it is.</p>
  </div>
  {:else if busy === 'look'}<div class="drop"><span class="spin"><LoaderCircle size={26} /></span><b>Looking through {paths.map(base).join(', ')}</b><span class="dim">Counting files and checking which ones you already have</span></div>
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
    <div class="row end"><button class="btn go big" onclick={go}>Import {num(only ? only.size : p.files)} files</button></div>
  {:else}
    <div class="drop"><FileUp size={30} strokeWidth={1.4} /><b>{desktop ? 'Drop files or folders anywhere in the window' : 'Choose files or folders'}</b><span class="dim">Notes, documents, spreadsheets, images, code. Folder structure and file names are kept.</span>
      <div class="row"><button class="btn go" onclick={async () => look(await pick({ folder: true, many: true, title: 'Choose folders to import' }))}><FolderPlus size={15} />Choose folders</button><button class="btn" onclick={async () => look(await pick({ many: true, title: 'Choose files to import' }))}><FilePlus2 size={15} />Choose files</button></div></div>
    <form class="row web" onsubmit={async (e) => { e.preventDefault(); busy = 'web'; const r = await run('import.web', { url }); busy = ''; if (r) { url = ''; toast('Page saved as a note', 'ok', { label: 'Open', run: () => open(r.id, r.name) }) } }}><Globe size={16} /><input class="field grow" placeholder="https:// address of a page to keep as a note" bind:value={url} /><button class="btn" disabled={!url || busy === 'web'}>{busy === 'web' ? 'Saving' : 'Save page'}</button></form>
  {/if}
  {#if o && !st.busy}{@const bad = (o.scan && o.notes.length) || o.copyFailed}<div class="done" class:bad role="status" transition:fold>
    <div class="row wide">{#if bad}<CircleAlert size={18} />{:else}<CircleCheck size={18} />{/if}<b class="grow">{bad ? 'Finished, with problems' : o.scan && !(o.added + o.changed + o.moved + o.removed) ? 'Everything is up to date' : o.scan ? 'Scan finished' : 'Import finished'}</b><button class="ib sm" aria-label="Dismiss" onclick={() => (st.outcome = null)}><X size={14} /></button></div>
    <div class="nums">{#each [['added', 'New'], ['changed', 'Updated'], ['moved', 'Moved'], ['removed', 'Removed'], ['duplicates', 'Already here'], ['copyFailed', 'Not copied']] as [k, n]}{#if o[k] || k === 'added'}<span><b class="num">{num(o[k] ?? 0)}</b>{n}</span>{/if}{/each}</div>
    {#if o.failed}<span class="dim">{num(o.failed)} could only be read in part. They are in the brain with their details.</span>{/if}
    {#each o.notes ?? [] as n}<span class="dim sel">{told(n)}</span>{/each}
    {#if o.added}<button class="btn sm go" onclick={() => { st.view = 'universe'; engine.u?.home() }}>See them in the brain</button>{/if}
  </div>{/if}
  <div class="row sect"><h3 class="grow">Connected folders</h3><button class="btn sm" disabled={st.busy} onclick={scanAll}><span class="spin" class:rest={!(st.busy && j.job === 'scan')}><RefreshCw size={13} /></span>{st.busy && j.job === 'scan' ? 'Scanning' : 'Scan all'}</button></div>
  {#each st.overview.roots as r}<div class="root"><FolderOpen size={17} /><span class="col grow"><b class="cut">{r.name}{#if r.kind === 'vault'}<span class="faint">{' '}your vault</span>{/if}</b><span class="faint cut sel">{r.path}</span></span><span class="faint num">{num(r.files)} files, scanned {r.last_scan ? when(r.last_scan) : 'never'}</span><span class="faint">Watch</span><Toggle on={!!r.watch} label="Watch {r.name}" set={async (v) => { await run('root.watch', { id: r.id, on: v }); void loadOverview() }} />
      {#if r.kind !== 'vault'}<button class="ib sm" title="Disconnect" aria-label="Disconnect {r.name}" onclick={async () => { if (await ask(`Disconnect ${r.name}?`, 'Its documents leave the brain. The files on disk are not touched.', 'Disconnect', true)) { await run('root.disconnect', { id: r.id }); void loadOverview() } }}><Unplug size={14} /></button>{/if}</div>{/each}
  {#if st.overview.sources?.length}<div class="sect"><h3>Copied folders</h3><p class="faint">Scan all brings in what is new or changed in them. A copy that you edited here is never overwritten.</p></div>
    {#each st.overview.sources as r}<div class="root"><FolderSync size={17} /><span class="col grow"><b class="cut">{base(r.path)}</b><span class="faint cut sel">{r.path}</span></span><span class="faint num">scanned {r.last_scan ? when(r.last_scan) : 'never'}</span><button class="ib sm" title="Stop following" aria-label="Stop following {base(r.path)}" onclick={async () => { if (await ask(`Stop following ${base(r.path)}?`, 'New files in this folder will no longer come into the vault. The copies you have stay.', 'Stop following')) { await run('source.forget', { path: r.path }); void loadOverview() } }}><Unplug size={14} /></button></div>{/each}{/if}
</div></div></div>
<style>
  .im { flex: 1; display: flex; min-width: 0 } .in { max-width: 760px; margin: 0 auto; padding: 26px 26px 50px; display: grid; gap: 14px } h2 { font-size: 1.6em; font-weight: 640; letter-spacing: -.02em } h3 { font-size: 1.08em; font-weight: 600 }
  .drop { display: grid; justify-items: center; gap: 9px; padding: 44px 20px; border-radius: 20px; background: var(--well); box-shadow: inset 0 0 0 1.5px var(--line2); text-align: center } .drop b { font-size: 1.1em; font-weight: 580 } .drop .row { padding-top: 8px } .spin { display: grid; animation: s 1s linear infinite } .rest { animation: none } @keyframes s { to { transform: rotate(360deg) } }
  .hd b { font-size: 1.15em } .kinds { display: flex; flex-wrap: wrap; gap: 5px } .modes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px } .modes button { display: grid; gap: 5px; padding: 14px; border-radius: 14px; background: var(--fill); align-content: start; transition: .2s } .modes button:hover { background: var(--fill2) } .modes .on { background: color-mix(in srgb, var(--accent) 17%, transparent); box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--accent) 70%, transparent) } .modes button:disabled { opacity: .35 } .modes .faint { font-size: .92em; line-height: 1.4 }
  .opt { min-height: 36px } .files { max-height: 210px; padding: 8px 4px; font-size: .93em; display: grid; gap: 4px } details summary { color: var(--ink2); cursor: default } .end { justify-content: flex-end } .big { height: 38px; padding: 0 20px; border-radius: 12px } .done { --c: var(--good); display: grid; gap: 9px; padding: 15px 16px; border-radius: 16px; background: color-mix(in srgb, var(--c) 10%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--c) 28%, transparent); justify-items: start } .done.bad { --c: var(--warn) } .wide { width: 100% } .wide > :global(svg) { color: var(--c) } .wide b { font-size: 1.08em; font-weight: 600 }
  .nums { display: flex; flex-wrap: wrap; gap: 6px 22px } .nums span { display: flex; align-items: baseline; gap: 6px; color: var(--ink2) } .nums b { font-size: 1.5em; font-weight: 620; color: var(--ink) }
  .job { display: grid; gap: 13px; padding: 22px 22px 18px; border-radius: 20px; background: var(--well); box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--accent) 38%, transparent) } .job > .row > b { font-size: 1.22em; font-weight: 600 } .job .spin { color: var(--accent) } .info { min-height: 20px; gap: 14px }
  .track { height: 9px; border-radius: 9px; background: var(--fill2); overflow: hidden; position: relative } .track i { position: absolute; inset: 0 auto 0 0; border-radius: 9px; background: linear-gradient(90deg, color-mix(in srgb, var(--accent) 65%, transparent), var(--accent)); box-shadow: 0 0 14px color-mix(in srgb, var(--accent) 60%, transparent); transition: width .25s linear } .any i { width: 32%; animation: go 1.5s var(--ease) infinite alternate } @keyframes go { from { left: 0 } to { left: 68% } }
  ol { display: flex; gap: 8px; list-style: none; padding: 0; margin: 0 } li { flex: 1; display: flex; align-items: center; gap: 8px; color: var(--ink3); padding: 8px 10px; border-radius: 11px; transition: background .3s, color .3s } li span { width: 20px; height: 20px; flex: none; display: grid; place-items: center; border-radius: 50%; background: var(--fill2); font-size: 11px; font-weight: 650 } .now { background: var(--fill); color: var(--ink) } .now span { background: var(--accent); color: #061019 } .past { color: var(--ink2) } .past span { background: color-mix(in srgb, var(--good) 30%, transparent); color: var(--good) } .web { color: var(--ink3) } .sect { padding-top: 12px }
  .root { display: flex; align-items: center; gap: 11px; padding: 10px 12px; border-radius: 12px; background: var(--fill); min-width: 0 } .root b { font-weight: 560 } .root .num { white-space: nowrap }
</style>
