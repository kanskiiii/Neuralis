// Everything the interface shares: settings, selection, panels, open documents, live activity.
import { speak, told } from './i18n'
import { connect, on, onDrop, rpc, win } from './api'
import { GraphStore } from './graph'
import { num } from './format'
import { hash01, type Universe } from '../engine/universe'
import { plot } from '../engine/plot'
import { pathBetween } from './path'
import { FOLDS, FORM, reshape, shuffled, type Form } from './shape'
import { arrangeOf, MODES, clusterColor, THEMES, type Look } from './looks.svelte'

export type View = 'home' | 'universe' | 'graph' | 'spine' | 'library' | 'doc' | 'timeline' | 'insights' | 'import' | 'ai' | 'code' | 'settings'
export interface Tab { id: number; name: string; dirty: boolean }
export interface Group { id: number; parent: number | null; name: string; color: string; icon: string; note: string; sort: number; pinned: number; hidden: number; spine: number; favorite: number; visible: number; rules: { type: string; value: string }[]; files: number[] }
export interface Ev { id: number; ts: number; type: string; cat: string; file: number | null; name: string; related: any[]; source: string; text: string; status: string; n: number }

export const graph = new GraphStore()
export const engine: { u: Universe | null } = { u: null }

class State {
  booted = $state(false)
  ready = $state(false)
  info: any = $state({})
  s: any = $state({})
  view: View = $state('home')
  back: View = 'home' // where a document was opened from
  /** The brain or the map fills the window. */
  space = $derived(this.view === 'universe' || this.view === 'graph')
  studio = $state(false)
  sizes = $state({ left: 232, right: 320, bottom: 252 })
  panels = $state({ left: true, right: false, bottom: false, top: true })
  bottomTab: 'activity' | 'terminal' | 'tasks' = $state('activity')
  sel = $state(0)
  multi: number[] = $state([])
  hover = $state({ id: 0, x: 0, y: 0 })
  tabs: Tab[] = $state([])
  tab = $state(0)
  groups: Group[] = $state([])
  lit: string[] = $state([])
  filter: { kinds: string[]; tag: string; folder: string; from: string; to: string; q: string } = $state({ kinds: [], tag: '', folder: '', from: '', to: '', q: '' })
  filterIds: Set<number> | null = $state.raw(null)
  gv = $state(0) // graph version, so components can react to it
  events: Ev[] = $state([])
  tasks: any[] = $state([])
  toasts: { id: number; text: string; kind: string; act?: { label: string; run: () => void } }[] = $state([])
  palette = $state('')
  dialog: any = $state(null)
  /** The heading or block a link leads to, until the note has scrolled there. */
  jump = $state('')
  importing: string[] = $state([])
  /** The import or scan that runs now or ran last, and what came of it. */
  job = $derived(this.tasks.findLast((t: any) => t.job))
  busy = $derived(this.job?.status === 'running')
  outcome: any = $state(null)
  dropping = $state(false)
  settingsTab = $state('general')
  approvals: any[] = $state([])
  proposals = $state(0)
  running: number[] = $state([])
  floating = $state(false)
  conv = $state(0)
  stats = $state({ fps: 0, ms: 0, links: 0, nodes: 0, gpu: '' })
  flat = $state(false)
  collapsed: number[] = $state([])
  dirtyLayout = $state(false)
  insTab = $state('review')
  /** The part of a page left free for the live brain, as space taken on each side. */
  hole: { l: number; t: number; r: number; b: number } | null = $state(null)
  overview: any = $state({ recent: [], modified: [], favorites: [], searches: [], tags: [], roots: [], sources: [] })
  bare = $derived(!this.panels.left && !this.panels.right && !this.panels.bottom && !this.panels.top)
}
export const st = new State()

let tid = 0
export function toast(text: string, kind: 'info' | 'error' | 'ok' = 'info', act?: { label: string; run: () => void }) {
  const id = ++tid
  st.toasts.push({ id, text: told(text), kind, act })
  setTimeout(() => (st.toasts = st.toasts.filter((t) => t.id !== id)), kind === 'error' ? 9000 : act ? 7000 : 3600)
}
/** Runs a command and shows the reason when it fails. Returns undefined on failure. */
export async function run<T = any>(cmd: string, args: any = {}): Promise<T | undefined> {
  try {
    return await rpc<T>(cmd, args)
  } catch (e) {
    toast((e as Error).message, 'error')
  }
}
export const ask = (title: string, text: string, yes = 'Continue', danger = false) => new Promise<boolean>((done) => (st.dialog = { kind: 'confirm', title, text, yes, danger, done }))
export const prompt = (title: string, value = '', hint = '', yes = 'Save') => new Promise<string | null>((done) => (st.dialog = { kind: 'prompt', title, value, hint, yes, done }))

// ---- settings: applied at once, saved shortly after ----------------------------------------------------------
let pending: any = {}
let timer = 0
const merge = (a: any, b: any) => {
  for (const k in b) {
    if (b[k] === null) delete a[k]
    else if (typeof b[k] === 'object' && !Array.isArray(b[k]) && typeof a[k] === 'object' && a[k] && !Array.isArray(a[k])) merge(a[k], b[k])
    else a[k] = b[k]
  }
  return a
}
export function set(patch: any) {
  merge(st.s, $state.snapshot(patch))
  merge(pending, $state.snapshot(patch))
  engine.u?.configure($state.snapshot(st.s))
  look()
  clearTimeout(timer)
  timer = window.setTimeout(flush, 350)
}
export async function flush() {
  clearTimeout(timer)
  if (!Object.keys(pending).length) return
  const p = pending
  pending = {}
  await run('settings.set', { patch: p })
}
/** What has to be on the disk before the window goes. Each answers whether all of it is. */
export const unsaved = new Set<() => Promise<boolean>>()
/** Writes everything that waits. When something could not be saved, the user decides. */
export async function settle() {
  const all = await Promise.all([...unsaved].map((f) => f().catch(() => false)))
  await flush()
  return all.every(Boolean) || ask('Close without saving?', 'Some of your changes are not saved yet. If you close now, they are lost.', 'Close', true)
}
export const setAt = (path: string, v: any) => set(path.split('.').reduceRight((acc: any, k) => ({ [k]: acc }), v))
export const getAt = (path: string) => path.split('.').reduce((o: any, k) => o?.[k], st.s)
export function look() {
  const a = st.s.appearance, r = document.documentElement
  if (!a) return
  r.style.setProperty('--accent', a.accent)
  r.style.setProperty('--blur', `${a.blur}px`)
  r.style.setProperty('--glass', String(a.opacity))
  r.style.setProperty('--fs', `${a.fontSize}px`)
  r.dataset.glass = st.s.performance.lowPower ? 'solid' : a.glass
  r.dataset.still = String(a.reducedMotion || matchMedia('(prefers-reduced-motion: reduce)').matches)
}

// ---- panels --------------------------------------------------------------------------------------------------
export function panel(k: keyof typeof st.panels, v = !st.panels[k]) {
  st.panels[k] = v
  savePanels()
}
let before: any = null
export function bare() {
  if (st.bare) st.panels = before ?? { left: true, right: false, bottom: false, top: true }
  else {
    before = { ...st.panels }
    st.panels = { left: false, right: false, bottom: false, top: false }
    st.studio = false
    if (!st.space) st.view = 'universe'
  }
  savePanels()
}
export const savePanels = () => set({ ui: { panels: $state.snapshot(st.panels) as any, sizes: $state.snapshot(st.sizes) } })

// ---- the brain -------------------------------------------------------------------------------------------------
export const lookNow = () => (st.flat ? st.s.graph2d : st.s.graph3d)
export const styleNow = () => arrangeOf(lookNow(), st.flat)
/** Places every node. Without arguments it uses the settings; a named arrangement is remembered. */
export async function arrange(name?: string, flat = st.flat, quick = false) {
  const u = engine.u
  if (!u) return
  st.flat = flat
  if (name && name !== styleNow()) set({ [flat ? 'graph2d' : 'graph3d']: { arrange: name } })
  const style = styleNow()
  let r: Places
  const floats = (s: string) => new Float32Array(Uint8Array.from(atob(s), (c) => c.charCodeAt(0)).buffer)
  if (style === 'plot') r = plot(graph, flat, hash01)
  else {
    const x = await run('graph.layout', { style, flat, folds: FOLDS.includes(style.split(':').pop()!) ? (lookNow().form?.folds ?? 1) : 1 })
    if (!x || styleNow() !== style || st.flat !== flat) return
    r = { ids: x.ids, pos: floats(x.pos), lines: floats(x.lines), cord: new Float32Array(x.cord) }
  }
  raw = { ...r, style, flat }
  const { pos, lines, cord } = formed(raw)
  u.configure($state.snapshot(st.s))
  u.arrange(r.ids, pos, style.split(':')[0], flat, quick, lines, cord)
  focus()
}
interface Places { ids: number[]; pos: Float32Array; lines?: Float32Array; cord?: Float32Array }
/** The last arrangement as it came, before it was bent into shape. */
let raw: (Places & { style: string; flat: boolean }) | undefined
function formed(o: NonNullable<typeof raw>) {
  const r = { ids: o.ids, pos: o.pos.slice(), lines: o.lines?.slice(), cord: o.cord?.slice() }, { form, spread = 1 } = lookNow(), saved = st.s.ui.layouts?.[`${o.style}-${o.flat ? 2 : 3}`], pos = r.pos
  if (o.style !== 'plot') { reshape(pos, 3, form, spread, o.flat); if (r.lines) reshape(r.lines, 4, form, spread, o.flat); if (r.cord) reshape(r.cord, 3, { ...form, mirror: 1, scatter: 0, steps: 0 }, spread, o.flat) } // a chart that is bent would show wrong values
  if (saved) {
    const at = new Map<number, number>(r.ids.map((id: number, i: number) => [id, i]))
    for (const [id, x, y, z] of saved) { const i = at.get(id); if (i !== undefined) pos.set([x, y, z], i * 3) }
  }
  collapse(r.ids, pos)
  return r
}
let frame = 0, wait = 0
/** Bends the current constellation while a control is being dragged. */
export function setForm(form: Partial<Form>, spread?: number) {
  set({ [st.flat ? 'graph2d' : 'graph3d']: { form, ...(spread !== undefined && { spread }) } })
  if (form.folds !== undefined && FOLDS.includes(styleNow())) { clearTimeout(wait); wait = window.setTimeout(() => arrange(undefined, st.flat, true), 60); return }
  cancelAnimationFrame(frame)
  frame = requestAnimationFrame(() => {
    if (raw?.style !== styleNow() || raw.flat !== st.flat) return
    const { ids, pos, lines, cord } = formed(raw)
    engine.u?.reshape(ids, pos, lines, cord)
  })
}
const any = <T,>(l: T[]) => l[Math.floor(Math.random() * l.length)]
/** Another shape for the same constellation, or with `all` another constellation and theme too. */
export async function surprise(all: boolean) {
  const form = shuffled(st.flat)
  if (!all) { set({ [st.flat ? 'graph2d' : 'graph3d']: { form } }); return arrange() }
  setTheme(any(Object.keys(THEMES)))
  await setMode(any(Object.keys(MODES).filter((k) => MODES[k].material === 'light' && k !== lookNow().mode)), Math.random() < 0.5 ? form : FORM)
}
/** Changes the look of the current view. Nodes only travel when the look needs another arrangement. */
export async function restyle(patch: any) {
  const before = styleNow()
  set(patch)
  if (styleNow() !== before) await arrange()
}
/** A style brings its own shapes, material and arrangement, and starts unbent. */
export async function setMode(mode: string, form: Form = FORM) {
  const before = styleNow(), bent = JSON.stringify({ ...FORM, ...lookNow().form }) !== JSON.stringify(form)
  await restyle({ [st.flat ? 'graph2d' : 'graph3d']: { mode, arrange: 'auto', shape: 'auto', material: 'auto', cluster: 'auto', form } })
  if (bent && styleNow() === before) await arrange()
}
/** Background, palette and accent together. The style stays as it is. */
export function setTheme(k: string) {
  const t = THEMES[k]
  set({ theme: { brightness: 1, contrast: 1, ...t.theme }, graph: { palette: k, colorBy: 'cluster', linkColor: 'node' }, appearance: { accent: t.accent } })
}
export function useLook(l: Look) {
  const { graph3d, theme, graph } = $state.snapshot(l) as Look
  set({ [st.flat ? 'graph2d' : 'graph3d']: { form: FORM, ...graph3d }, theme, graph, ...(THEMES[graph.palette] && { appearance: { accent: THEMES[graph.palette].accent } }) })
  return arrange()
}
export const full = () => { if (!st.bare) bare(); void win('fullscreen') }
/** Collapsed clusters are drawn as one point at their centre. */
function collapse(ids: number[], pos: Float32Array) {
  if (!st.collapsed.length) return
  const sum = new Map<number, number[]>()
  ids.forEach((id, i) => {
    const c = graph.get(id)?.cluster ?? 0
    if (!st.collapsed.includes(c)) return
    const s = sum.get(c) ?? sum.set(c, [0, 0, 0, 0]).get(c)!
    for (let k = 0; k < 3; k++) s[k] += pos[i * 3 + k]
    s[3]++
  })
  ids.forEach((id, i) => {
    const s = sum.get(graph.get(id)?.cluster ?? 0)
    if (s) for (let k = 0; k < 3; k++) pos[i * 3 + k] = s[k] / s[3]
  })
}
export async function toggleCluster(c: number) {
  st.collapsed = st.collapsed.includes(c) ? st.collapsed.filter((x) => x !== c) : [...st.collapsed, c]
  await arrange()
}

/** What stands out: the selection, else lit groups, else the filter, else everything. */
export function focus() {
  const u = engine.u
  if (!u) return
  u.select(st.sel)
  const dim = st.s.graph.isolateDim
  if (st.multi.length > 1) return u.emphasize(new Set(st.multi), dim)
  if (st.sel) {
    const s = new Set([st.sel])
    for (const e of graph.edgesOf(st.sel)) { s.add(e.a); s.add(e.b) }
    return u.emphasize(s, dim)
  }
  if (st.lit.length) {
    const s = new Set<number>()
    for (const k of st.lit) spineItem(k)?.files.forEach((f) => s.add(f))
    return u.emphasize(s, dim)
  }
  u.emphasize(st.filterIds, 0)
}
export function select(id: number, o: { fly?: boolean; add?: boolean; open?: boolean } = {}) {
  if (o.add && id) {
    st.multi = st.multi.includes(id) ? st.multi.filter((x) => x !== id) : [...(st.multi.length ? st.multi : st.sel ? [st.sel] : []), id]
    st.sel = st.multi.at(-1) ?? 0
  } else {
    st.multi = []
    st.sel = id
  }
  if (id) { st.panels.right = true; st.studio = false }
  focus()
  if (id && o.fly) engine.u?.fly(id)
  if (o.open && id > 0) open(id)
  const n = graph.get(id)
  void rpc('ai.view', { selected: n ? { id, name: n.name } : null, open: st.tabs.find((t) => t.id === st.tab)?.name ?? null, view: st.view }).catch(() => {})
}
/** Shows a document in the brain from anywhere in the app. */
export function reveal(id: number) {
  if (!st.space) st.view = 'universe'
  select(id, { fly: true })
}
export function open(id: number, name = graph.get(id)?.name ?? '', at = '') {
  if (id <= 0) return reveal(id)
  st.jump = at
  if (!st.tabs.some((t) => t.id === id)) st.tabs.push({ id, name, dirty: false })
  if (st.view !== 'doc') st.back = st.view
  st.tab = id
  st.sel = id
  st.view = 'doc'
  focus()
}
export function closeTab(id: number) {
  const i = st.tabs.findIndex((t) => t.id === id)
  st.tabs = st.tabs.filter((t) => t.id !== id)
  if (st.tab === id) st.tab = st.tabs[Math.max(0, i - 1)]?.id ?? 0
  if (!st.tab && st.view === 'doc') st.view = st.back
}
export async function newNote(o: any = {}) {
  const title = o.title ?? (await prompt('New note', '', 'Title', 'Create'))
  if (title === null) return
  const r = await run('file.create', { ...o, title: title || 'Untitled' })
  if (r) {
    if (!graph.get(r.id)) await graph.load()
    open(r.id, r.name)
  }
  return r
}

const inFolder = (name: string) => graph.nodes.filter((n) => n.id > 0 && graph.get(n.folder)?.name === name)
export const templates = () => inFolder('Templates')
/** The text of a template with its blanks filled in. */
async function filled(id: number, title: string) {
  const d = new Date(), text: string = (await run('file.read', { id }))?.text ?? ''
  const put: Record<string, string> = { title, date: today(d), time: d.toTimeString().slice(0, 5) }
  return text.replace(/\{\{\s*(title|date|time)\s*\}\}/gi, (_, k) => put[k.toLowerCase()])
}
const today = (d = new Date()) => [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((x) => String(x).padStart(2, '0')).join('-')
export async function fromTemplate(id: number) {
  const title = await prompt('New note', '', 'Title', 'Create')
  if (title === null) return
  return newNote({ title: title || 'Untitled', content: await filled(id, title || 'Untitled') })
}
/** Today's note, from the template "Daily" when there is one. */
export async function daily() {
  const title = today(), has = inFolder('Daily').find((n) => n.name === `${title}.md`)
  if (has) return open(has.id, has.name)
  const t = templates().find((n) => n.name === 'Daily.md')
  await newNote({ title, dir: 'Daily', ...(t && { content: await filled(t.id, title) }) })
}
/** Lights up how two documents are connected. Folders count only when nothing else joins them. */
export function showPath(a: number, b: number) {
  const way = [graph.edges.filter((e) => e.kind !== 0), graph.edges].map((l) => pathBetween(l, a, b)).find((w) => w.length)
  if (!way) return toast('Nothing connects these two yet')
  if (!st.space) st.view = 'universe'
  st.multi = way
  st.sel = 0 // or the other links of that document would light up too
  st.panels.right = true
  focus()
  engine.u?.frameSet(way)
  for (let k = 0; k < way.length * 4; k++) if (k % way.length < way.length - 1) engine.u?.pulse(way[k % way.length], way[(k % way.length) + 1], '#ffffff', 0.8 + k * 0.45)
}
/** Saves what the brain looks like right now, without the panels around it. */
export async function picture() {
  if (!st.space) { st.view = 'universe'; await new Promise((r) => setTimeout(r, 1500)) }
  const url = URL.createObjectURL(await engine.u!.picture())
  Object.assign(document.createElement('a'), { href: url, download: `Neuralis ${today()} ${new Date().toTimeString().slice(0, 8).replaceAll(':', '.')}.png` }).click()
  setTimeout(() => URL.revokeObjectURL(url), 20000)
  toast('The picture is in your Downloads folder', 'ok')
}

// ---- spine: groups first, then the top folders ------------------------------------------------------------------
export interface Section { key: string; id: number; name: string; color: string; files: number[]; group?: Group; depth: number; kids: boolean }
export function spineItem(key: string): { files: number[] } | undefined {
  const [t, id] = [key[0], +key.slice(1)]
  if (t === 'g') return st.groups.find((g) => g.id === id)
  if (t === 'c') return { files: graph.nodes.filter((n) => n.cluster === id).map((n) => n.id) }
  const out: number[] = [], todo = [id], kids = new Map<number, number[]>()
  graph.nodes.forEach((n) => (kids.get(n.folder) ?? kids.set(n.folder, []).get(n.folder)!).push(n.id))
  while (todo.length) { const x = todo.pop()!; out.push(x); kids.get(x)?.forEach((k) => (k < 0 ? todo.push(k) : out.push(k))) }
  return { files: out }
}
export function sections(): Section[] {
  st.gv
  const out: Section[] = [], hide: string[] = st.s.spine?.hidden ?? []
  const walk = (parent: number | null, depth: number) => {
    for (const g of st.groups.filter((g) => (g.parent ?? null) === parent && !g.hidden)) {
      out.push({ key: 'g' + g.id, id: g.id, name: g.name, color: g.color, files: g.files, group: g, depth, kids: st.groups.some((x) => x.parent === g.id) })
      if (depth < 8) walk(g.id, depth + 1)
    }
  }
  walk(null, 0)
  if (st.s.spine?.autoFolders) {
    const roots = graph.nodes.filter((n) => n.id < 0 && n.folder === 0)
    const top = roots.length === 1 ? graph.nodes.filter((n) => n.id < 0 && n.folder === roots[0].id) : roots.flatMap((r) => { const k = graph.nodes.filter((n) => n.id < 0 && n.folder === r.id); return k.length > 1 && k.length < 9 ? k : [r] })
    for (const f of top) {
      const key = 'f' + f.id
      if (!hide.includes(key)) out.push({ key, id: f.id, name: f.name, color: f.color ?? '', files: spineItem(key)!.files, depth: 0, kids: false })
    }
  }
  return out
}
export function light(key: string, add = false) {
  const on = st.lit.includes(key)
  st.lit = add ? (on ? st.lit.filter((k) => k !== key) : [...st.lit, key]) : on && st.lit.length === 1 ? [] : [key]
  st.sel = 0
  st.multi = []
  focus()
  const f = st.lit.flatMap((k) => spineItem(k)?.files ?? [])
  if (st.space) f.length ? engine.u?.frameSet(f) : engine.u?.home()
}
export function folderColor(id: number) {
  const n = graph.get(id)
  return n?.color || (n && n.cluster > 0 ? clusterColor(n.cluster) : '#7f9fd8')
}

export async function loadGroups() {
  st.groups = (await run('groups')) ?? []
  paintGroups()
  if (st.lit.length) focus()
}
function paintGroups() {
  const m = new Map<number, string>()
  for (const g of [...st.groups].reverse()) if (g.visible) g.files.forEach((f) => m.set(f, g.color))
  if (engine.u) engine.u.paint(m)
}
export async function loadOverview() {
  st.overview = (await run('overview')) ?? st.overview
}

/** Looks for changes in every connected and copied folder. The import page shows the outcome, elsewhere a message does. */
export async function scanAll() {
  if (st.busy) return
  st.outcome = null
  const r = await run<any[]>('root.scan')
  if (!r) return
  const n = (k: string) => r.reduce((s, x) => s + (x[k] ?? 0), 0)
  finished({ scan: true, added: n('added'), changed: n('changed'), moved: n('moved'), removed: n('removed'), failed: n('failed'), notes: r.flatMap((x) => x.error ?? []) })
}
export async function importFiles(args: any) {
  st.outcome = null
  const r = await run('import.run', args)
  if (r) finished(r)
  return !!r
}
function finished(o: any) {
  st.outcome = o
  void loadOverview()
  if (st.view === 'import') return
  const see = { label: 'Details', run: () => (st.view = 'import') }
  if (o.scan && o.notes.length) toast(o.notes[0], 'error', see)
  else toast(o.scan && !(o.added + o.changed + o.moved + o.removed) ? 'Everything is up to date' : `${num(o.added)} added, ${num(o.changed)} updated`, 'ok', see)
}

// ---- neural activity: real events become light -------------------------------------------------------------------
const queue: (() => void)[] = []
let pump = 0
/** Spreads bursts over time, so a thousand files never mean a thousand flashes at once. */
function later(f: () => void) {
  if (queue.length > 500) return
  queue.push(f)
  if (!pump) pump = window.setInterval(() => {
    const n = Math.max(1, Math.ceil(queue.length / 24))
    queue.splice(0, n).forEach((f) => f())
    if (!queue.length) { clearInterval(pump); pump = 0 }
  }, 60)
}
export function lightFor(e: { type: string; cat: string; file?: number | null; related?: any[]; source?: string; status?: string }) {
  const a = st.s.activity, u = engine.u
  if (!a?.enabled || !u || st.s.performance.lowPower && Math.random() > 0.4 || a.categories[e.cat] === false) return
  const c = a.colors, ai = e.source?.startsWith('ai:')
  const color = e.status === 'error' ? c.error : e.cat === 'connections' ? (ai ? c.ai : c.connected) : e.cat === 'ai' || ai ? c.ai : e.cat === 'imports' ? c.imported : e.cat === 'indexing' ? c.indexed : e.cat === 'groups' ? c.connected : c.modified
  const pairs = (e.related ?? []).filter(Array.isArray)
  const many = Math.max(4, Math.round(24 * a.frequency))
  if (pairs.length) return pairs.slice(0, many * 2).forEach(([x, y]) => later(() => { u.pulse(x, y, color, 0.5); u.flash(y, color, 0.6) }))
  const ids = [...new Set([e.file, ...(e.related ?? [])].filter((x): x is number => typeof x === 'number' && x > 0))]
  ids.slice(0, many).forEach((id, i) => later(() => {
    u.flash(id, color, i ? 0.55 : 1)
    graph.edgesOf(id).filter((x) => x.kind !== 0 || ids.length > 1).slice(0, ids.length > 3 ? 2 : Math.round(9 * a.frequency)).forEach((x) => u.pulse(id, x.a === id ? x.b : x.a, color, 0.15))
  }))
}
export const SIGNAL = (e: Ev) => {
  const c = st.s.activity?.colors ?? {}
  return e.status === 'error' ? c.error : e.source.startsWith('ai:') || e.cat === 'ai' ? c.ai : ({ connections: c.connected, imports: c.imported, indexing: c.indexed, groups: c.connected, errors: c.error } as any)[e.cat] ?? c.modified
}

export async function boot(ready: () => void) {
  await connect()
  const a = await rpc('app.state')
  st.info = a
  st.s = a.settings
  speak(st.s.general.language)
  st.ready = a.ready
  st.tasks = a.tasks
  st.sizes = { ...st.sizes, ...a.settings.ui.sizes }
  if (a.settings.ui.panels) st.panels = { ...st.panels, ...a.settings.ui.panels }
  look()
  ready()
  graph.changed((c) => {
    st.gv++
    engine.u?.sync(c.fresh, c.edges)
    // Fixed places never move. Computed arrangements are redone only when a lot is new.
    if (c.full || ['brain', 'plot'].includes(styleNow()) ? c.fresh.size || c.full : c.share > 0.12) void arrange()
    else focus()
    clearTimeout(gt)
    gt = window.setTimeout(() => { void loadGroups(); void loadOverview() }, 500)
  })
  let gt = 0
  on('groups', () => void loadGroups())
  on('event', (e: Ev) => {
    st.events.unshift(e)
    if (st.events.length > 600) st.events.length = 600
    setTimeout(() => lightFor(e), 350) // the graph update that belongs to it arrives first
    if (e.status === 'error' && e.cat === 'errors' && e.n === 1 && e.type !== 'index_error') toast(e.text, 'error')
  })
  on('burst', (b: any) => lightFor({ type: b.type, cat: b.type === 'imported' ? 'imports' : 'indexing', related: b.ids }))
  on('task', (t: any) => {
    const i = st.tasks.findIndex((x) => x.id === t.id)
    if (i < 0) st.tasks.push(t)
    else st.tasks[i] = t
  })
  on('settings', (s: any) => { if (!Object.keys(pending).length) { st.s = s; look() } })
  on('approval', (a: any) => { st.approvals.push(a); if (st.conv !== a.conv || !(st.view === 'ai' || st.view === 'code' || st.floating)) toast('An AI session is waiting for your approval', 'info', { label: 'Review', run: () => { st.conv = a.conv; st.view = 'ai' } }) })
  on('approval_done', (a: any) => (st.approvals = st.approvals.filter((x) => x.id !== a.id)))
  on('chat', (c: any) => { if (c.type === 'state') st.running = c.running ? [...st.running.filter((x) => x !== c.conv), c.conv] : st.running.filter((x) => x !== c.conv) })
  const count = async () => (st.proposals = ((await run('proposals'))?.length ?? 0) + ((await run('edge.suggestions'))?.length ?? 0))
  on('proposals', count)
  onDrop((e) => {
    st.dropping = e.type === 'enter'
    if (e.type === 'drop' && e.paths?.length) { st.importing = e.paths; st.view = 'import' }
  })
  st.events = ((await run('activity', { limit: 200 })) ?? []) as Ev[]
  const ai = await rpc('ai.status').catch(() => null)
  if (ai) { st.approvals = ai.approvals; st.running = ai.running }
  await graph.load()
  await loadGroups()
  await loadOverview()
  void count()
  if (a.settings.lastNotice) { toast(a.settings.lastNotice); set({ lastNotice: null }) }
  st.view = !st.ready ? 'universe' : ((a.settings.general.startView || 'home') as View)
  if (st.view === 'graph') await arrange(undefined, true, true)
  st.booted = true
}

/** Opens the floating assistant on a new conversation with some context and sends the first message. */
export async function startChat(text: string, context: any[] = [], o: any = {}) {
  const c = await run('chat.save', { kind: 'chat', context, ...o })
  if (!c) return
  st.conv = c.id
  if (st.view !== 'ai') st.floating = true
  await new Promise((r) => setTimeout(r, 60))
  await run('chat.send', { conv: c.id, text })
}
