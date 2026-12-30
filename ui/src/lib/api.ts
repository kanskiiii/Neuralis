// One door to the Rust core. In the desktop app it is Tauri; in a browser (neuralis-cli serve) it is the local server.
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export const desktop = '__TAURI_INTERNALS__' in window
const token = new URLSearchParams(location.search).get('t') ?? ''

export async function rpc<T = any>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (desktop) {
    try {
      const r = await invoke<any>('rpc', { cmd, args })
      return typeof r === 'string' ? JSON.parse(r) : r
    } catch (e) {
      throw new Error(String(e))
    }
  }
  const r = await fetch('/rpc', { method: 'POST', headers: { Authorization: `Bearer ${token}` }, body: JSON.stringify({ cmd, args }) })
  const v = await r.json()
  if (!r.ok) throw new Error(v.error)
  return v
}

type Handler = (v: any) => void
const handlers = new Map<string, Set<Handler>>()
/** Subscribes to a topic from the core. Returns the unsubscribe function. */
export function on(topic: string, f: Handler) {
  if (!handlers.has(topic)) handlers.set(topic, new Set())
  handlers.get(topic)!.add(f)
  return () => void handlers.get(topic)!.delete(f)
}
const deliver = ([t, v]: [string, any]) => handlers.get(t)?.forEach((f) => f(v))
export async function connect() {
  if (desktop) return void (await listen<[string, any]>('neuralis', (e) => deliver(e.payload)))
  await new Promise<void>((ok) => {
    const es = new EventSource(`/events?t=${token}`)
    es.onmessage = (e) => deliver(JSON.parse(e.data))
    es.onopen = () => ok()
  })
}
export const onDrop = (f: (e: { type: string; paths?: string[]; position?: { x: number; y: number } }) => void) =>
  desktop ? listen<any>('tauri://drag-drop', (e) => f({ type: 'drop', ...e.payload })).then(() => (listen<any>('tauri://drag-enter', (e) => f({ type: 'enter', ...e.payload })), listen('tauri://drag-leave', () => f({ type: 'leave' })))) : undefined

export const fileUrl = (id: number) => (desktop ? convertFileSrc(String(id), 'neuralis') : `/file/${id}?t=${token}`)

/** Native picker in the app; in a browser the path is typed. */
export async function pick(o: { folder?: boolean; many?: boolean; title: string; start?: string }): Promise<string[]> {
  if (desktop) return invoke('pick', { folder: !!o.folder, many: !!o.many, title: o.title, start: o.start ?? null })
  const p = window.prompt(o.title + ' (full path)', o.start ?? '')
  return p ? p.split('|').map((s) => s.trim()) : []
}
export const win = (act: string) => (desktop ? invoke<boolean>('window', { act }) : act === 'fullscreen' ? (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()) : undefined)
export const openUrl = (url: string) => (desktop ? invoke('open_url', { url }) : void window.open(url, '_blank', 'noopener'))
