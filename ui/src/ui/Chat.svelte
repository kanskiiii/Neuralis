<script lang="ts">
  import { pop as grown } from '../lib/move'
  import { untrack } from 'svelte'
  import { say, told } from '../lib/i18n'
  import { ArrowUp, Square, Paperclip, X, ChevronDown, Copy, RefreshCw, PenLine, Lock, LockOpen, Check, Plus, Maximize2, Brain, Terminal, FileText, Wrench, CircleAlert, ChevronRight, Gauge, Zap } from '@lucide/svelte'
  import { on, pick, rpc } from '../lib/api'
  import { ask, graph, open, run, st, toast, set, setAt } from '../lib/state.svelte'
  import { live, md } from '../lib/md'
  import { base, num, size, time } from '../lib/format'
  import Approval from './Approval.svelte'
  import { canFast, EFFORT, efforts, isLocal, KNOWN, nice, PROVIDER, usual } from '../lib/ai'
  import Toggle from './Toggle.svelte'
  let { compact = false }: { compact?: boolean } = $props()
  let c: any = $state(null)
  let text = $state('')
  let files: any[] = $state([])
  let live_: { id: number; text: string; think: string; tool: string } = $state({ id: 0, text: '', think: '', tool: '' })
  let models: Record<string, any[]> = $state({})
  let pop = $state('')
  let editing = $state(0)
  let box: HTMLDivElement | undefined = $state()
  let area: HTMLTextAreaElement | undefined = $state()
  let stick = true
  let started = $state(0), tick = $state(0)
  const running = $derived(!!c && st.running.includes(c.id))
  const waiting = $derived(st.approvals.filter((a) => a.conv === c?.id))
  const shares = $derived.by(() => { const p = st.s.ai.providers[c?.provider ?? st.s.ai.defaultProvider]; return p?.vault ?? isLocal(p?.base ?? '') })

  $effect(() => { const id = st.conv; void load(id) })
  async function load(id: number) {
    if (!id) return void (c = null)
    if (id === untrack(() => c?.id)) return // just made here: reading it again would undo what is being chosen
    const r = await rpc('chat.get', { id }).catch(() => null)
    if (id !== st.conv) return
    c = r
    live_ = { id: 0, text: '', think: '', tool: '' }
    stick = true
    down()
  }
  $effect(() => on('chat', (e) => {
    if (!c || e.conv !== c.id) return
    if (e.type === 'message') {
      const i = c.messages.findIndex((m: any) => m.id === e.message.id)
      if (i < 0) c.messages.push(e.message)
      else c.messages[i] = { ...c.messages[i], ...e.message }
      // Text that has been saved is no longer shown from the stream.
      if (e.message.id === live_.id || e.message.role === 'user') live_ = { id: 0, text: '', think: '', tool: '' }
    } else if (e.type === 'gone') c.messages = c.messages.filter((m: any) => m.id !== e.id)
    else if (e.type === 'delta') {
      if (live_.id !== e.id) live_ = { id: e.id, text: '', think: '', tool: '' }
      if (e.kind === 'text') live_.text += e.text
      else if (e.kind === 'thinking') live_.think += e.text
      else live_.tool = e.text
    } else if (e.type === 'state') {
      if (e.running) started = Date.now()
      else void rpc('chat.get', { id: c.id }).then((r) => r.id === c?.id && (c = r)).catch(() => {})
    }
    down()
  }))
  $effect(() => { if (!running) return; const t = setInterval(() => tick++, 1000); return () => clearInterval(t) })
  $effect(() => { waiting.length; down() })
  let raf = 0
  function down() { if (stick) { cancelAnimationFrame(raf); raf = requestAnimationFrame(() => box && (box.scrollTop = box.scrollHeight)) } }

  async function ensure() {
    if (c) return c
    const r = await run('chat.save', { kind: 'chat' })
    if (!r) return
    c = await rpc('chat.get', { id: r.id })
    st.conv = r.id
    return c
  }
  async function send() {
    const t = text.trim()
    if (!t && !files.length || running) return
    const x = await ensure()
    if (!x) return
    const f = $state.snapshot(files), e = editing
    text = ''; files = []; editing = 0; stick = true
    if (e) c.messages = c.messages.filter((m: any) => m.id < e)
    grow()
    const r = await run('chat.send', { conv: x.id, text: t, files: f, ...(e ? { edit: e } : {}) })
    if (!r) { text = t; files = f }
  }
  async function retry() {
    const i = c.messages.findLastIndex((m: any) => m.role === 'user' && !m.meta?.auto)
    c.messages = c.messages.slice(0, i)
    await run('chat.send', { conv: c.id, retry: true })
  }
  const grow = () => requestAnimationFrame(() => { if (area) { area.style.height = '0'; area.style.height = `${Math.min(220, area.scrollHeight)}px` } })
  async function choose() {
    pop = pop === 'model' ? '' : 'model'
    if (pop) await Promise.all(Object.keys(PROVIDER).filter((p) => !KNOWN[p] && st.s.ai.providers[p].enabled && !models[p]).map((p) => rpc('ai.models', { provider: p }).then((m) => (models[p] = m)).catch((e) => (models[p] = [{ error: e.message }]))))
  }
  async function use(provider: string, model: string) {
    pop = ''
    const x = await ensure()
    if (!x) return
    // What the new model does not know is left to its own default.
    const o = { provider, model, effort: efforts(provider, model).includes(x.effort) ? x.effort : '', fast: !!x.fast && canFast(provider, model) }
    if (!(await run('chat.save', { id: x.id, ...o }))) return
    Object.assign(x, o)
    set({ ai: { defaultProvider: provider, defaultModel: model, defaultEffort: o.effort } })
  }
  async function change(o: { effort?: string; fast?: boolean }) {
    const x = await ensure()
    if (!x || !(await run('chat.save', { id: x.id, ...o }))) return
    Object.assign(x, o)
    if (o.effort !== undefined) set({ ai: { defaultEffort: o.effort } })
  }
  async function share() {
    const p = c?.provider ?? st.s.ai.defaultProvider
    if (!shares && !(await ask(`Let ${PROVIDER[p].name} read your vault?`, isLocal(st.s.ai.providers[p].base ?? '') ? 'This provider runs on your computer, so your documents do not leave it.' : `Parts of your documents that fit a question will be sent to ${PROVIDER[p].who}. You can turn this off at any time, and the activity log shows what was used.`, 'Allow'))) return
    setAt(`ai.providers.${p}.vault`, !shares)
  }
  async function attach() {
    pop = ''
    for (const p of await pick({ many: true, title: 'Attach files' })) files.push({ path: p, name: base(p) })
  }
  async function pin(x: any) {
    const y = await ensure()
    if (!y) return
    y.context = [...y.context.filter((k: any) => !(k.type === x.type && k.id === x.id)), x]
    await run('chat.save', { id: y.id, context: $state.snapshot(y.context) })
    pop = ''
  }
  const unpin = async (x: any) => { c.context = c.context.filter((k: any) => k !== x); await run('chat.save', { id: c.id, context: $state.snapshot(c.context) }) }
  // Tool calls and their results are shown together, under the message that made them.
  const turns = $derived.by(() => {
    const out: any[] = [], res = new Map<string, any>()
    for (const m of c?.messages ?? []) if (m.meta?.auto) for (const b of m.blocks) if (b.type === 'tool_result') res.set(b.tool_use_id, b)
    for (const m of c?.messages ?? []) {
      if (m.meta?.auto) continue
      const last = out.at(-1)
      if (m.role === 'assistant' && last?.role === 'assistant') { last.blocks.push(...m.blocks); last.ids.push(m.id); last.meta = { ...last.meta, ...m.meta, sources: last.meta.sources?.length ? last.meta.sources : m.meta.sources } }
      else out.push({ ...m, blocks: [...m.blocks], ids: [m.id] })
    }
    return { out, res }
  })
  const short = (b: any) => { const i = b.input ?? {}; return i.command ?? i.file_path ?? i.path ?? i.note ?? i.query ?? i.title ?? i.pattern ?? i.url ?? i.description ?? i.name ?? i.source ?? (i.changes ? i.changes.map((c: any) => base(c.path)).join(', ') : '') }
  const label = (n: string) => n.replace(/^mcp__neuralis__/, '').replace(/^mcp__(.+?)__/, '$1: ').replace(/^custom__/, '').replace(/_/g, ' ')
  const icon = (n: string) => (/bash|shell|command/i.test(n) ? Terminal : /write|edit|read|file|note/i.test(n) ? FileText : Wrench)
  const copy = (t: string) => { void navigator.clipboard.writeText(t); toast('Copied', 'ok') }
  const plain = (t: any) => t.blocks.filter((b: any) => b.type === 'text').map((b: any) => b.text).join('\n\n')
  const prov = $derived(c?.provider ?? st.s.ai.defaultProvider)
  const mod = $derived(c?.model || st.s.ai.providers[prov]?.model || '')
  const eff = $derived(c ? (c.effort ?? '') : (st.s.ai.defaultEffort ?? ''))
  const levels = $derived(efforts(prov, mod)), normal = $derived(usual(prov, mod))
  let other = $state('')
  let dropq = $state('')
  const found = $derived(dropq.trim().length < 2 ? [] : graph.nodes.filter((n) => n.name.toLowerCase().includes(dropq.toLowerCase())).slice(0, 8))
</script>
<svelte:window onclick={(e) => { if (pop && !(e.target as HTMLElement).closest('.pw')) pop = '' }} />
<div class="chat" class:compact>
  {#if compact}<div class="ch"><b class="cut grow">{c?.title ?? 'Assistant'}</b><button class="ib sm" title="New conversation" aria-label="New conversation" onclick={() => (st.conv = 0)}><Plus size={15} /></button><button class="ib sm" title="Open the workspace" aria-label="Open the workspace" onclick={() => { st.floating = false; st.view = 'ai' }}><Maximize2 size={14} /></button><button class="ib sm" aria-label="Close" onclick={() => (st.floating = false)}><X size={15} /></button></div>{/if}
  <div class="scroll ms" bind:this={box} onscroll={() => { if (box) stick = box.scrollHeight - box.scrollTop - box.clientHeight < 60 }}>
    <div class="col2">
    {#if !c?.messages?.length && !running}
      <div class="hello"><span><Brain size={30} strokeWidth={1.4} /></span><h2>{shares ? 'Ask your knowledge anything' : 'What are you working on?'}</h2><p class="dim">{shares ? `${PROVIDER[prov].name} can search and read your vault while it answers.` : `Your vault is private. ${PROVIDER[prov].name} sees only what you write or attach.`}</p>
        <div class="sg">{#each shares ? ['What have I been learning about lately?', 'Which of my notes should be connected but are not?', 'Give me an overview of my largest subject'] : ['Explain how a buffer overflow works', 'Write a lesson plan about password security', 'Help me outline a new project'] as s}<button class="tag" onclick={() => { text = s; void send() }}>{s}</button>{/each}</div></div>
    {/if}
    {#each turns.out as t, i (t.id)}
      {#if t.role === 'user'}
        <div class="u"><div class="ub sel">{#each t.blocks as b}{#if b.type === 'text'}{#if b.text}<div style="white-space:pre-wrap">{b.text}</div>{/if}{:else if b.type === 'image'}<img src={`data:${b.mime};base64,${b.data}`} alt={b.name} />{:else}<span class="tag"><FileText size={12} />{b.name}</span>{/if}{/each}</div>
          <div class="ua"><button class="ib sm" title="Copy" aria-label="Copy" onclick={() => copy(plain(t))}><Copy size={13} /></button>{#if !running}<button class="ib sm" title="Edit and send again" aria-label="Edit" onclick={() => { editing = t.id; text = plain(t); files = t.blocks.filter((b: any) => b.path).map((b: any) => ({ id: b.id, path: b.path, name: b.name })); grow(); area?.focus() }}><PenLine size={13} /></button>{/if}</div></div>
      {:else}
        <div class="a">
          {#if t.meta?.sources?.length}<details class="src"><summary><ChevronRight size={12} />Used {say(t.meta.sources.length, 'document from your vault', 'documents from your vault')}</summary><div>{#each t.meta.sources as s}<button class="tag" onclick={() => open(s.id, s.name)}><FileText size={12} />{s.name}{#if s.why === 'pinned'}<span class="faint">pinned</span>{/if}</button>{/each}</div></details>{/if}
          {#each t.blocks as b}
            {#if b.type === 'text'}<div class="md" use:live>{@html md(b.text)}</div>
            {:else if b.type === 'thinking'}<details class="src"><summary><ChevronRight size={12} />Reasoning</summary><p class="dim th sel">{b.text}</p></details>
            {:else if b.type === 'tool_use'}{@const r = turns.res.get(b.id)}{@const I = icon(b.name)}
              <details class="tool" class:sub={b.sub}><summary><span class={r ? (r.is_error ? 'bad' : 'ok') : b.done ? 'ok' : running && i === turns.out.length - 1 ? 'wait' : ''}><I size={14} /></span><b>{label(b.name)}</b><span class="faint cut grow mono">{short(b)}</span></summary>
                <div class="io sel"><pre>{b.input?.command ?? JSON.stringify(b.input, null, 2)}</pre>{#if r}<pre class:bad={r.is_error}>{r.content || '(no output)'}</pre>{/if}</div></details>{/if}
          {/each}
          {#if t.meta?.error}<div class="er"><CircleAlert size={16} /><span class="sel grow">{told(t.meta.error)}</span>{#if /key|provider|not found|Install|Sign in/i.test(t.meta.error)}<button class="btn sm" onclick={() => { st.settingsTab = 'providers'; st.view = 'settings' }}>Settings</button>{/if}</div>{/if}
          {#if i < turns.out.length - 1 || !running}<div class="ma"><button class="ib sm" title="Copy" aria-label="Copy the answer" onclick={() => copy(plain(t))}><Copy size={13} /></button>{#if i === turns.out.length - 1}<button class="ib sm" title="Answer again" aria-label="Answer again" onclick={retry}><RefreshCw size={13} /></button>{/if}<span class="faint num">{nice(t.meta?.model ?? '')}{t.meta?.effort ? `, ${'Effort'.toLowerCase()} ${EFFORT[t.meta.effort].name.toLowerCase()}` : ''}{t.meta?.fast ? `, ${'Fast'.toLowerCase()}` : ''}{t.meta?.output ? `, ${num(t.meta.input)} in, ${num(t.meta.output)} out` : ''}{t.meta?.cost ? `, $${t.meta.cost.toFixed(3)}` : ''}{t.meta?.ms ? `, ${(t.meta.ms / 1000).toFixed(1)} s` : ''}{t.meta?.stop === 'stopped' ? ', stopped' : /max_tokens|length/.test(t.meta?.stop ?? '') ? ', cut at the length limit' : ''}</span></div>{/if}
        </div>
      {/if}
    {/each}
    {#if live_.id && (live_.text || live_.think)}<div class="a">{#if live_.think && !live_.text}<p class="dim th">{live_.think.slice(-600)}</p>{/if}{#if live_.text}<div class="md" data-streaming use:live>{@html md(live_.text)}</div>{/if}</div>{/if}
    {#each waiting as a (a.id)}<Approval {a} />{/each}
    {#if running && !waiting.length}<div class="wk"><i></i><span class="dim">{live_.tool ? `Using ${label(live_.tool)}` : live_.text ? 'Writing' : 'Thinking'}</span><span class="faint num">{started ? Math.floor((Date.now() - started) / 1000) + 0 * tick : 0} s</span></div>{/if}
    </div>
  </div>
  <div class="cp"><div class="glass bx">
    {#if editing}<div class="row ed"><PenLine size={13} /><span class="grow">Editing. What came after this message is replaced.</span><button class="ib sm" aria-label="Cancel editing" onclick={() => { editing = 0; text = ''; files = [] }}><X size={13} /></button></div>{/if}
    {#if files.length || c?.context?.length}<div class="at">{#each c?.context ?? [] as x}<span class="tag on" title="Always in context">{x.name}<button aria-label="Remove {x.name}" onclick={() => unpin(x)}><X size={11} /></button></span>{/each}{#each files as f, i}<span class="tag"><Paperclip size={11} />{f.name}<button aria-label="Remove {f.name}" onclick={() => files.splice(i, 1)}><X size={11} /></button></span>{/each}</div>{/if}
    <textarea bind:this={area} bind:value={text} rows="1" placeholder={c?.kind === 'code' ? 'Describe what to build, fix or explain' : 'Write a message'} oninput={grow} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); void send() } }}></textarea>
    <div class="row tl">
      <div class="pw"><button class="ib sm" title="Add context" aria-label="Add context" onclick={() => { pop = pop === 'add' ? '' : 'add'; dropq = '' }}><Plus size={16} /></button>
        {#if pop === 'add'}<div class="glass over pp" transition:grown={{ y: 10, ms: 240 }}><button class="item" onclick={attach}><Paperclip size={14} />Attach files</button>{#if st.tab}{@const t = st.tabs.find((x) => x.id === st.tab)}{#if t}<button class="item" onclick={() => pin({ type: 'file', id: t.id, name: t.name })}><FileText size={14} /><span class="cut">Open document: {t.name}</span></button>{/if}{/if}{#if st.sel && st.sel !== st.tab}{@const n = graph.get(st.sel)}{#if n}<button class="item" onclick={() => pin({ type: n.id > 0 ? 'file' : 'folder', id: n.id, name: n.name })}><Brain size={14} /><span class="cut">Selected: {n.name}</span></button>{/if}{/if}
            <input class="field" placeholder="Find a document or folder" bind:value={dropq} />{#each found as n}<button class="item" onclick={() => pin({ type: n.id > 0 ? 'file' : 'folder', id: n.id, name: n.name })}><span class="cut">{n.name}</span></button>{/each}
            {#if !dropq}{#each st.groups.slice(0, 5) as g}<button class="item" onclick={() => pin({ type: 'group', id: g.id, name: g.name })}><span class="dot" style:--c={g.color}></span>{g.name}</button>{/each}{/if}</div>{/if}</div>
      <div class="pw"><button class="pick" onclick={choose} title="Choose the model"><Brain size={13} /><span class="cut">{nice(mod) || `${PROVIDER[prov].name}, default`}</span><ChevronDown size={13} /></button>
        {#if pop === 'model'}<div class="glass over pp wide scroll" transition:grown={{ y: 10, ms: 240 }}>{#each Object.entries(PROVIDER).filter(([k]) => st.s.ai.providers[k].enabled) as [k, p]}<div class="cap">{p.name}</div>
              {#if KNOWN[k]}{#each KNOWN[k] as m}<button class="item" class:on={prov === k && mod === m.id} onclick={() => use(k, m.id)}><span class="grow cut">{m.name}</span>{#if m.note}<span class="faint">{m.note}</span>{/if}{#if prov === k && mod === m.id}<Check size={13} />{/if}</button>{/each}
              {:else if models[k]?.[0]?.error}<p class="faint">{models[k][0].error}</p>
              {:else}{#each models[k] ?? [] as m}<button class="item" class:on={prov === k && mod === m.id} onclick={() => use(k, m.id)}><span class="grow cut">{m.name}</span>{#if m.context}<span class="faint num">{Math.round(m.context / 1000)}k</span>{/if}</button>{:else}<p class="faint">Loading</p>{/each}{/if}{/each}
              <form onsubmit={(e) => { e.preventDefault(); if (other.trim()) void use(prov, other.trim()); other = '' }}><input class="field" placeholder="Another model of {PROVIDER[prov].name}" aria-label="Name of another model" bind:value={other} /></form></div>{/if}</div>
      {#if levels.length}<div class="pw"><button class="pick" onclick={() => (pop = pop === 'effort' ? '' : 'effort')} title="How hard the model works on an answer"><Gauge size={13} /><span class="cut">{EFFORT[eff]?.name ?? (normal ? `Automatic, ${EFFORT[normal].name.toLowerCase()}` : 'Automatic')}</span><ChevronDown size={13} /></button>
        {#if pop === 'effort'}<div class="glass over pp wide ef" transition:grown={{ y: 10, ms: 240 }}><div class="cap">Effort</div><div class="steps" role="radiogroup" aria-label="Effort">{#each levels as l, i}<button role="radio" aria-checked={(eff || normal) === l} aria-label={EFFORT[l].name} class:fill={i <= levels.indexOf(eff || normal)} onclick={() => change({ effort: l })}></button>{/each}</div>
          {#each levels as l}<button class="item" class:on={eff === l} onclick={() => change({ effort: l })}><span class="grow"><b>{EFFORT[l].name}</b><span class="faint">{EFFORT[l].about}</span></span>{#if eff === l}<Check size={13} />{/if}</button>{/each}
          <button class="item" class:on={!eff} onclick={() => change({ effort: '' })}><span class="grow"><b>Automatic</b><span class="faint">{normal ? `What this model does by itself: ${EFFORT[normal].name.toLowerCase()}` : 'What the model does by itself'}</span></span>{#if !eff}<Check size={13} />{/if}</button></div>{/if}</div>{/if}
      {#if canFast(prov, mod)}<div class="pick fast" title="Up to 2.5 times quicker for about twice the price. With a Claude subscription it is paid from usage credits."><Zap size={13} />Fast<Toggle on={!!c?.fast} label="Fast mode" set={(v) => change({ fast: v })} /></div>{/if}
      <button class="pick" class:open={shares} onclick={share} title={shares ? 'This provider may read your vault. Click to make it private.' : 'Your vault is private. Click to let this provider read it.'}>{#if shares}<LockOpen size={13} />Vault shared{:else}<Lock size={13} />Vault private{/if}</button>
      <span class="grow"></span>
      {#if c?.ctx}<span class="faint num cx" title="Context in use{c.cost ? `, $${c.cost.toFixed(3)} so far` : ''}">{#if c.ctx_max}<svg viewBox="0 0 20 20" width="15"><circle cx="10" cy="10" r="8" /><circle class="f" cx="10" cy="10" r="8" style:stroke-dasharray={`${(c.ctx / c.ctx_max) * 50.3} 60`} /></svg>{/if}{c.ctx > 999 ? `${Math.round(c.ctx / 1000)}k` : c.ctx}{c.ctx_max ? ` of ${Math.round(c.ctx_max / 1000)}k` : ''}</span>{/if}
      {#if running}<button class="snd stop" aria-label="Stop" title="Stop" onclick={() => run('chat.stop', { id: c.id })}><Square size={12} fill="currentColor" /></button>{:else}<button class="snd" aria-label="Send" disabled={!text.trim() && !files.length} onclick={send}><ArrowUp size={17} /></button>{/if}
    </div></div></div>
</div>
<style>
  .chat { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column } .ch { display: flex; align-items: center; gap: 3px; padding: 9px 9px 7px 16px; border-bottom: 1px solid var(--line) } .ch b { font-weight: 580 } .ms { flex: 1; min-height: 0; padding: 22px 22px 8px } .compact .ms { padding: 14px 16px 6px } .col2 { max-width: 780px; margin: 0 auto; display: flex; flex-direction: column; gap: 18px } .compact .md { --doc: 14px }
  .hello { display: grid; justify-items: center; text-align: center; gap: 10px; padding: 13vh 10px 30px } .compact .hello { padding-top: 70px } .hello span { color: var(--accent) } .hello h2 { font-size: 1.7em; font-weight: 620; letter-spacing: -.02em } .sg { display: flex; flex-wrap: wrap; gap: 7px; justify-content: center; padding-top: 12px } .sg .tag { height: 30px; padding: 0 14px }
  .u { align-self: flex-end; max-width: 82%; display: grid; justify-items: end; gap: 2px } .ub { background: rgba(160,196,255,.15); border-radius: 18px 18px 5px 18px; padding: 10px 15px; line-height: 1.55; display: grid; gap: 7px; overflow-wrap: anywhere } .ub img { max-width: 280px; max-height: 220px; border-radius: 10px } .ua, .ma { display: flex; align-items: center; gap: 2px; opacity: 0; transition: opacity .2s; font-size: .9em } .u:hover .ua, .a:hover .ma, .ua:focus-within, .ma:focus-within { opacity: 1 } .a { display: grid; gap: 9px; min-width: 0 } .ma .faint { margin-left: 6px }
  .src summary, .tool summary { list-style: none; display: flex; align-items: center; gap: 7px } .src summary { color: var(--ink3); font-size: .93em } .src :global(svg) { transition: transform .2s } .src[open] summary :global(svg) { transform: rotate(90deg) } .src > div { display: flex; flex-wrap: wrap; gap: 5px; padding: 8px 0 2px } .th { white-space: pre-wrap; font-size: .93em; border-left: 2px solid var(--line2); padding-left: 12px; margin-top: 6px }
  .tool { border-radius: 11px; background: var(--well); box-shadow: inset 0 0 0 1px var(--line); min-width: 0; overflow: hidden } .tool.sub { margin-left: 18px } .tool summary { padding: 7px 12px } .tool summary:hover { background: var(--fill) } .tool b { font-weight: 540; white-space: nowrap } .tool summary > span:first-child { display: grid; color: var(--ink3) } .tool .ok { color: var(--good) } .bad { color: var(--bad) !important } .tool .wait { color: var(--accent); animation: bl 1.1s infinite alternate } @keyframes bl { to { opacity: .3 } } .io { padding: 0 12px 10px; display: grid; gap: 6px } .io pre { margin: 0; font: 12px/1.5 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; max-height: 260px; overflow: auto; color: var(--ink2); background: var(--well); border-radius: 8px; padding: 8px 10px }
  .er { display: flex; gap: 10px; align-items: center; padding: 11px 14px; border-radius: 13px; background: rgba(255,110,110,.11); color: #ffc4c4; line-height: 1.45 } .wk { display: flex; align-items: center; gap: 10px } .wk i { width: 9px; height: 9px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 14px var(--accent); animation: bl .8s infinite alternate }
  .cp { padding: 6px 22px 16px; flex: none } .compact .cp { padding: 4px 10px 10px } .bx { max-width: 780px; margin: 0 auto; border-radius: 20px; padding: 10px 10px 8px; backdrop-filter: none } textarea { width: 100%; resize: none; line-height: 1.5; padding: 3px 8px; min-height: 26px; font-size: 1.05em; user-select: text } .tl { gap: 4px; padding-top: 4px } .at { display: flex; flex-wrap: wrap; gap: 5px; padding: 0 4px 6px } .at button { display: grid } .ed { color: var(--warn); font-size: .92em; padding: 0 4px 6px 8px }
  .pick { display: flex; align-items: center; gap: 5px; height: 26px; padding: 0 9px; border-radius: 8px; color: var(--ink2); font-size: .94em; max-width: 230px; white-space: nowrap } .pick:hover { background: var(--fill2) } .pick.open { color: #8fe3b4 } .snd { width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: #06121d; flex: none; transition: .2s } .snd:disabled { background: var(--fill2); color: var(--ink3) } .stop { background: #fff } .cx { display: flex; align-items: center; gap: 5px; font-size: .9em; margin-right: 6px; white-space: nowrap } .cx circle { fill: none; stroke: var(--fill2); stroke-width: 3 } .cx .f { stroke: var(--accent); transform: rotate(-90deg); transform-origin: center }
  .pw { position: relative; min-width: 0 } .pp { transform-origin: 30px 100%; position: absolute; bottom: 36px; left: -4px; width: 280px; padding: 7px; border-radius: 15px; z-index: 9; display: grid; gap: 2px } .pp.wide { width: 300px; max-height: 420px } .pp .cap { padding: 7px 10px 3px } .pp p { padding: 3px 10px 6px; font-size: .92em } .pp .field { margin: 4px 0 }
  .tl { flex-wrap: wrap } .pp form { padding: 6px 2px 2px } .pp form .field { width: 100%; margin: 0 } .item b { font-weight: 560; display: block } .pp.ef { max-height: none } .ef .item { height: auto; padding: 7px 10px; text-align: left } .ef .item .faint { font-size: .92em; line-height: 1.35; white-space: normal }
  .steps { display: flex; gap: 4px; padding: 4px 10px 8px } .steps button { flex: 1; height: 8px; border-radius: 4px; background: var(--fill2); transition: background .2s } .steps button.fill { background: var(--accent) } .fast { gap: 6px } .fast:hover { background: none } .fast :global(button) { transform: scale(.72); margin: 0 -6px }
  .a .ma { opacity: 1 } .a .ma button { opacity: 0; transition: opacity .2s } .a:hover .ma button, .a .ma button:focus-visible { opacity: 1 }
  .compact .cx { display: none }
</style>
