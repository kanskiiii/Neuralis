// Keyboard shortcuts. Every one can be changed in Settings; `keys` there overrides the defaults here.
import { win } from './api'
import { bare, daily, engine, focus, full, newNote, panel, picture, select, setAt, st } from './state.svelte'

export interface Action { id: string; label: string; keys: string; run: () => unknown; group: string }
const go = (v: typeof st.view) => () => (st.view = v)
export const ACTIONS: Action[] = [
  { id: 'search', label: 'Search everything', keys: 'Ctrl+K', group: 'Find', run: () => (st.palette = 'search') },
  { id: 'commands', label: 'Command palette', keys: 'Ctrl+Shift+P', group: 'Find', run: () => (st.palette = 'commands') },
  { id: 'new', label: 'New note', keys: 'Ctrl+N', group: 'Create', run: () => newNote() },
  { id: 'daily', label: "Today's note", keys: 'Ctrl+Shift+D', group: 'Create', run: daily },
  { id: 'dash', label: 'Dashboard', keys: 'Ctrl+1', group: 'Go to', run: go('home') },
  { id: 'universe', label: 'Brain', keys: 'Ctrl+2', group: 'Go to', run: go('universe') },
  { id: 'graph', label: 'Graph', keys: 'Ctrl+3', group: 'Go to', run: go('graph') },
  { id: 'spine', label: 'Spine', keys: 'Ctrl+4', group: 'Go to', run: go('spine') },
  { id: 'library', label: 'Files', keys: 'Ctrl+5', group: 'Go to', run: go('library') },
  { id: 'ai', label: 'Assistant', keys: 'Ctrl+6', group: 'Go to', run: go('ai') },
  { id: 'timeline', label: 'Timeline', keys: 'Ctrl+7', group: 'Go to', run: go('timeline') },
  { id: 'insights', label: 'Insights', keys: 'Ctrl+8', group: 'Go to', run: go('insights') },
  { id: 'code', label: 'Workspace', keys: 'Ctrl+9', group: 'Go to', run: go('code') },
  { id: 'import', label: 'Import', keys: 'Ctrl+Shift+I', group: 'Go to', run: go('import') },
  { id: 'settings', label: 'Settings', keys: 'Ctrl+,', group: 'Go to', run: go('settings') },
  { id: 'mode', label: 'Switch between 2D and 3D', keys: 'Ctrl+D', group: 'Brain', run: () => (st.view = st.view === 'universe' ? 'graph' : 'universe') },
  { id: 'home', label: 'Centre the brain', keys: 'Ctrl+0', group: 'Brain', run: () => engine.u?.home() },
  { id: 'fly', label: 'Fly to the selection', keys: 'Ctrl+G', group: 'Brain', run: () => st.sel && (st.space || (st.view = 'universe'), engine.u?.fly(st.sel)) },
  { id: 'look', label: 'Appearance of the brain', keys: 'Ctrl+E', group: 'Brain', run: () => { if (!st.space) st.view = 'universe'; st.studio = !st.studio } },
  { id: 'comets', label: 'Flying lights on or off', keys: 'Ctrl+L', group: 'Brain', run: () => setAt('graph.comets', st.s.graph.comets === false) },
  { id: 'picture', label: 'Save a picture of the brain', keys: 'Ctrl+Shift+S', group: 'Brain', run: picture },
  { id: 'bare', label: 'Hide or show the whole interface', keys: 'Ctrl+H', group: 'Window', run: bare },
  { id: 'left', label: 'Sidebar', keys: 'Ctrl+B', group: 'Window', run: () => panel('left') },
  { id: 'right', label: 'Details', keys: 'Ctrl+I', group: 'Window', run: () => panel('right') },
  { id: 'bottom', label: 'Activity panel', keys: 'Ctrl+J', group: 'Window', run: () => panel('bottom') },
  { id: 'chat', label: 'Floating assistant', keys: 'Ctrl+Space', group: 'Window', run: () => (st.floating = !st.floating) },
  { id: 'brainfull', label: 'Brain in full screen', keys: 'Shift+F11', group: 'Window', run: full },
  { id: 'full', label: 'Full screen', keys: 'F11', group: 'Window', run: () => win('fullscreen') },
]
export const keyOf = (id: string) => st.s.keys?.[id] ?? ACTIONS.find((a) => a.id === id)?.keys ?? ''
export function combo(e: KeyboardEvent) {
  if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return ''
  const k = e.key === ' ' ? 'Space' : e.key.length === 1 ? e.key.toUpperCase() : e.key
  return [e.ctrlKey || e.metaKey ? 'Ctrl' : '', e.altKey ? 'Alt' : '', e.shiftKey ? 'Shift' : '', k].filter(Boolean).join('+')
}
export function shortcut(e: KeyboardEvent) {
  if (!st.booted || !st.ready || e.defaultPrevented) return
  const el = e.target as HTMLElement, typing = el.closest('input, textarea, select, [contenteditable], .cm-editor, .xterm')
  if (e.key === 'Escape') {
    if (st.palette) return void (st.palette = '')
    if (st.dialog || typing) return
    if (st.bare) return bare()
    if (st.view === 'doc') return void (st.view = st.back)
    if (!st.space) return
    if (st.studio) return void (st.studio = false)
    if (st.sel || st.multi.length || st.lit.length) { st.lit = []; select(0); engine.u?.home() }
    return
  }
  const c = combo(e)
  if (!c || (typing && !/^(Ctrl|F\d)/.test(c)) || (el.closest('.xterm') && !['Ctrl+K', 'Ctrl+J'].includes(c))) return
  const a = ACTIONS.find((a) => keyOf(a.id) === c)
  if (!a || (typing && el.closest('.cm-editor') && ['Ctrl+I', 'Ctrl+B', 'Ctrl+D', 'Ctrl+G'].includes(c))) return
  e.preventDefault()
  a.run()
  focus()
}
