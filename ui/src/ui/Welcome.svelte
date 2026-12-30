<script lang="ts">
  import { FolderOpen, ArrowRight, LoaderCircle } from '@lucide/svelte'
  import { pick, win, desktop } from '../lib/api'
  import { engine, graph, run, st } from '../lib/state.svelte'
  import { lens } from '../lib/lens'
  import BrainMark from './BrainMark.svelte'
  let path = $state(st.info.paths?.vault ?? '')
  let busy = $state(false)
  async function start() {
    busy = true
    const r = await run('app.setup', { vault: path })
    busy = false
    if (!r) return
    st.ready = true
    st.info.paths = (await run('app.state')).paths
    await graph.load()
    engine.u?.home()
    st.view = r.added ? 'home' : 'import'
  }
</script>
<div class="w" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && desktop && win('drag')}>
  <div class="glass c" use:lens={{ depth: 60, bezel: 30, blur: 10 }}>
    <span class="mark"><BrainMark size={30} /></span>
    <h1>Where should your brain live?</h1>
    <p>Pick a folder for your vault. An empty one starts fresh; a folder of notes, or an Obsidian vault, is used as it is. Nothing in it is changed or sent anywhere.</p>
    <div class="row"><input class="field" bind:value={path} spellcheck="false" aria-label="Vault folder" /><button class="btn" onclick={async () => { const p = await pick({ folder: true, title: 'Choose your vault folder', start: path }); if (p[0]) path = p[0] }}><FolderOpen size={15} />Browse</button></div>
    <button class="btn go big" disabled={!path || busy} onclick={start}>{#if busy}<span class="spin"><LoaderCircle size={16} /></span>Reading the folder{:else}Begin<ArrowRight size={16} />{/if}</button>
  </div>
</div>
<style>
  .w { position: fixed; inset: 0; display: flex; align-items: center; justify-content: flex-start; padding: 0 0 0 7vw; z-index: 30 } .c { width: min(470px, 88vw); padding: 34px; border-radius: 28px; display: grid; gap: 16px; animation: u .9s var(--ease) .3s backwards } @keyframes u { from { opacity: 0; transform: translateY(24px) } }
  .mark { color: var(--accent) } h1 { font-size: 27px; font-weight: 620; letter-spacing: -.025em; line-height: 1.15 } p { color: var(--ink2); line-height: 1.6 } .big { height: 40px; border-radius: 13px; font-size: 1.05em } .spin { display: grid; animation: s 1s linear infinite } @keyframes s { to { transform: rotate(360deg) } }
</style>
