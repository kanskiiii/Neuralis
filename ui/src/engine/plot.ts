// The scientific arrangement: a real plot of the vault. Across: last change. Up: number of connections. Deep: subject.
import type { GraphStore } from '../lib/graph'
export interface Axes { from: number; to: number; most: number; lanes: number[] }
const DAY = 86400000
export function axesOf(store: GraphStore): Axes {
  const t = store.nodes.filter((n) => n.id > 0 && n.modified > 0).map((n) => n.modified).sort((a, b) => a - b)
  // A few very old dates would squeeze everything else to one side, so the axis starts at the oldest 1%.
  const from = t[Math.floor(t.length * 0.01)] ?? Date.now() - DAY, to = Math.max(t.at(-1) ?? 0, from + DAY)
  return { from, to, most: store.nodes.reduce((a, n) => (n.id > 0 ? Math.max(a, n.degree) : a), 1), lanes: [...store.clusters].sort((a, b) => b.count - a.count).slice(0, 14).map((c) => c.id) }
}
export const X = (a: Axes, t: number) => -1.5 + 3 * Math.min(1, Math.max(0, (t - a.from) / (a.to - a.from)))
export const Y = (a: Axes, d: number) => -0.95 + (1.9 * Math.log1p(d)) / Math.log1p(a.most)
export const Z = (a: Axes, c: number) => { const i = a.lanes.indexOf(c), n = a.lanes.length + 1; return 1.1 - (2.2 * ((i < 0 ? n - 1 : i) + 0.5)) / n }
export function plot(store: GraphStore, flat: boolean, rnd: (x: number) => number): { ids: number[]; pos: Float32Array } {
  const a = axesOf(store), pos = new Float32Array(store.nodes.length * 3)
  store.nodes.forEach((n, i) => pos.set([X(a, n.modified) + (rnd(n.id * 3) - 0.5) * 0.012, Y(a, n.degree) + (rnd(n.id * 5) - 0.5) * 0.05, flat ? 0 : Z(a, n.cluster) + (rnd(n.id * 7) - 0.5) * 0.1], i * 3))
  return { ids: store.nodes.map((n) => n.id), pos }
}
