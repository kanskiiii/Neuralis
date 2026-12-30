// The scientific arrangement: a real plot of the vault. Across: last change. Up: number of connections. Deep: subject.
import type { GraphStore } from '../lib/graph'
export interface Axes { from: number; to: number; least: number; most: number; lanes: number[] }
const DAY = 86400000
export function axesOf(store: GraphStore): Axes {
  const docs = store.nodes.filter((n) => n.id > 0), up = (a: number, b: number) => a - b, at = (l: number[], q: number) => l[Math.floor((l.length - 1) * q)]
  const t = docs.filter((n) => n.modified > 0).map((n) => n.modified).sort(up), d = docs.map((n) => n.degree).sort(up)
  // A few very old dates or lonely files would squeeze everything else together, so each scale leaves out the outermost 1%. They lie on its edge.
  const from = at(t, 0.01) ?? Date.now() - DAY, to = Math.max(t.at(-1) ?? 0, from + DAY), least = at(d, 0.01) ?? 0
  return { from, to, least, most: Math.max(at(d, 0.995) ?? 1, least + 2), lanes: [...store.clusters].sort((a, b) => b.count - a.count).slice(0, 14).map((c) => c.id) }
}
const part = (x: number) => Math.min(1, Math.max(0, x))
export const X = (a: Axes, t: number) => -1.5 + 3 * part((t - a.from) / (a.to - a.from))
export const Y = (a: Axes, d: number) => -0.95 + 1.9 * part(Math.log((d + 1) / (a.least + 1)) / Math.log((a.most + 1) / (a.least + 1)))
export const Z = (a: Axes, c: number) => { const i = a.lanes.indexOf(c), n = a.lanes.length + 1; return 1.1 - (2.2 * ((i < 0 ? n - 1 : i) + 0.5)) / n }
export function plot(store: GraphStore, flat: boolean, rnd: (x: number) => number): { ids: number[]; pos: Float32Array; lines?: Float32Array } {
  const a = axesOf(store), pos = new Float32Array(store.nodes.length * 3), stems: number[] = [], each = Math.ceil(store.nodes.length / 1600)
  store.nodes.forEach((n, i) => {
    const p = [X(a, n.modified) + (rnd(n.id * 3) - 0.5) * 0.012, Y(a, n.degree + (rnd(n.id * 5) - 0.5) * 0.8), // spread between two counts, not on top of each other
      flat ? 0 : Z(a, n.cluster) + (rnd(n.id * 7) - 0.5) * 0.1]
    pos.set(p, i * 3)
    if (!flat && n.id > 0 && i % each === 0) stems.push(...p, i, p[0], -1.02, p[2], i + 0.45) // a stem down to its day
  })
  return { ids: store.nodes.map((n) => n.id), pos, lines: new Float32Array(stems) }
}
