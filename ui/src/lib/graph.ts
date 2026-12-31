// The interface's copy of the graph, kept in step with small updates from the core.
import { on, rpc } from './api'

export const KINDS = ['note', 'image', 'project', 'research', 'code', 'document', 'data', 'web', 'folder', 'other'] as const
export const EDGES = ['folder', 'link', 'reference', 'tag', 'name', 'similar', 'meta', 'project', 'user', 'ai', 'suggested'] as const
export const EDGE_LABEL: Record<string, string> = { folder: 'Folder', link: 'Link', reference: 'Mention', tag: 'Shared tag', name: 'Similar name', similar: 'Similar text', meta: 'Shared metadata', project: 'Same project', user: 'Added by you', ai: 'AI, approved', suggested: 'AI suggestion' }
export const KIND_LABEL: Record<string, string> = { note: 'Notes', image: 'Images', project: 'Projects', research: 'Research', code: 'Code', document: 'Documents', data: 'Data', web: 'Web pages', folder: 'Folders', other: 'Other' }

export interface GNode { id: number; name: string; kind: number; cluster: number; folder: number; size: number; created: number; modified: number; added: number; degree: number; flags: number; color: string | null; alias: string[] }
export interface GEdge { a: number; b: number; kind: number; w: number }
export interface Cluster { id: number; label: string; count: number }

const node = (r: any[]): GNode => ({ id: r[0], name: r[1], kind: r[2], cluster: r[3], folder: r[4], size: r[5], created: r[6], modified: r[7], added: r[8], degree: r[9], flags: r[10], color: r[11], alias: r[12] ?? [] })
const edge = (r: any[]): GEdge => ({ a: r[0], b: r[1], kind: r[2], w: r[3] })

export class GraphStore {
  nodes: GNode[] = []
  index = new Map<number, number>()
  edges: GEdge[] = []
  clusters: Cluster[] = []
  clusterOf = new Map<number, Cluster>()
  broken = 0
  version = 0
  private near: Map<number, number[]> | null = null
  private subs = new Set<(c: { full: boolean; fresh: Set<number>; edges: GEdge[]; share: number }) => void>()
  private busy = false
  private again = false

  constructor() {
    on('graph', (d) => (d.reload || d.v !== this.version + 1 ? this.load() : this.patch(d)))
  }
  changed(f: (typeof this.subs extends Set<infer F> ? F : never)) {
    this.subs.add(f)
    return () => void this.subs.delete(f)
  }
  async load() {
    if (this.busy) return void (this.again = true)
    this.busy = true
    try {
      const g = await rpc('graph.get')
      const old = new Set(this.index.keys())
      this.nodes = g.nodes.map(node)
      this.edges = g.edges.map(edge)
      this.finish(g)
      const fresh = new Set(this.nodes.filter((n) => old.size && !old.has(n.id)).map((n) => n.id))
      this.subs.forEach((f) => f({ full: true, fresh, edges: [], share: fresh.size / Math.max(1, this.nodes.length) }))
    } finally {
      this.busy = false
    }
    if (this.again) {
      this.again = false
      await this.load()
    }
  }
  private finish(g: any) {
    this.clusters = g.clusters
    this.clusterOf = new Map(this.clusters.map((c) => [c.id, c]))
    this.broken = g.broken
    this.version = g.v
    this.index = new Map(this.nodes.map((n, i) => [n.id, i]))
    this.near = null
  }
  private patch(d: any) {
    const fresh = new Set<number>()
    const gone = new Set<number>(d.gone)
    if (gone.size) this.nodes = this.nodes.filter((n) => !gone.has(n.id))
    const at = gone.size ? new Map(this.nodes.map((n, i) => [n.id, i])) : this.index
    for (const r of d.nodes) {
      const n = node(r)
      const i = at.get(n.id)
      if (i === undefined) {
        this.nodes.push(n)
        fresh.add(n.id)
      } else this.nodes[i] = n
    }
    const key = (e: { a: number; b: number; kind: number }) => `${e.a},${e.b},${e.kind}`
    if (d.lost.length || gone.size) {
      const lost = new Set<string>(d.lost.map((l: number[]) => l.join(',')))
      this.edges = this.edges.filter((e) => !lost.has(key(e)) && !gone.has(e.a) && !gone.has(e.b))
    }
    const added: GEdge[] = d.edges.map(edge)
    this.edges = this.edges.concat(added)
    this.finish(d)
    this.subs.forEach((f) => f({ full: false, fresh, edges: added, share: fresh.size / Math.max(1, this.nodes.length) }))
  }
  get(id: number) {
    const i = this.index.get(id)
    return i === undefined ? undefined : this.nodes[i]
  }
  /** Indices of the edges that touch a node. */
  edgesOf(id: number): GEdge[] {
    if (!this.near) {
      this.near = new Map()
      this.edges.forEach((e, i) => {
        for (const x of [e.a, e.b]) (this.near!.get(x) ?? this.near!.set(x, []).get(x)!).push(i)
      })
    }
    return (this.near.get(id) ?? []).map((i) => this.edges[i])
  }
}
