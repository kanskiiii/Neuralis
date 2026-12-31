// Draws Mermaid diagrams as SVG: flowcharts, states, classes, mind maps, sequences and pies. No library: the app stays small and works offline.
const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
const tidy = (s: string) => s.trim().replace(/^"(.*)"$/s, '$1').replace(/#(\w+);/g, (m, k) => ({ quot: '"', amp: '&', lt: '<', gt: '>' } as Record<string, string>)[k] ?? (/^\d+$/.test(k) ? String.fromCodePoint(+k) : m)).replace(/<br\s*\/?>/gi, '\n').replace(/<[^>]+>|\*\*|`/g, '')
const FS = 13.5, LH = 18
let pen: CanvasRenderingContext2D | null | undefined
const wide = (s: string, bold = false) => { pen ??= typeof document === 'undefined' ? null : document.createElement('canvas').getContext('2d'); if (!pen) return s.length * 7.4; pen.font = `${bold ? 620 : 480} ${FS}px "Geist Variable", system-ui`; return pen.measureText(s).width }
/** Long labels are broken into lines. */
const wrap = (s: string, max = 200) => s.split('\n').flatMap((l) => { const out: string[] = []; let c = ''; for (const w of l.split(' ')) { if (c && wide(`${c} ${w}`) > max) { out.push(c); c = w } else c = c ? `${c} ${w}` : w } return [...out, c] })
const words = (l: string[], x: number, y: number, more = '') => l.map((t, i) => `<text x="${x.toFixed(1)}" y="${(y + (i - (l.length - 1) / 2) * LH).toFixed(1)}" text-anchor="middle" dominant-baseline="central"${more}>${esc(t)}</text>`).join('')
const picture = (w: number, h: number, body: string, name: string) => `<svg class="dg" viewBox="0 0 ${Math.ceil(w)} ${Math.ceil(h)}" width="${Math.ceil(w)}" height="${Math.ceil(h)}" role="img" aria-label="${esc(name)}">${body}</svg>`
let uid = 0
const heads = (id: string) => `<defs>${[['a', 'M0 0L9 4.5L0 9z', 8.4, 'ln'], ['o', 'M4.5 .8a3.7 3.7 0 1 0 .01 0z', 8.4, 'ln'], ['x', 'M1 1L8 8M8 1L1 8', 4.5, 'ls'], ['t', 'M1 .6L9 4.8L1 9z', 9, 'hl'], ['d', 'M0 4.5L6 1L12 4.5L6 8z', 12, 'hl'], ['c', 'M0 4.5L6 1L12 4.5L6 8z', 12, 'ln']].map(([k, d, r, c]) => `<marker id="${id}${k}" viewBox="-1 -1 14 11" refX="${r}" refY="4.5" markerWidth="13" markerHeight="10" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path d="${d}" class="${c}"></path></marker>`).join('')}</defs>`

type Shape = 'box' | 'round' | 'pill' | 'circle' | 'double' | 'rhombus' | 'hex' | 'slant' | 'back' | 'trap' | 'drum' | 'sub' | 'flag' | 'start' | 'end' | 'bar' | 'class'
interface N { id: string; label: string; shape: Shape; group?: string; style?: string; rows?: string[][]; w: number; h: number; x: number; y: number; r: number }
interface E { a: string; b: string; label?: string; dash?: boolean; thick?: boolean; from?: string; to?: string; hidden?: boolean; len: number; near?: string; far?: string }
interface G { id: string; label: string; up?: string }

class Chart {
  nodes = new Map<string, N>()
  edges: E[] = []
  groups = new Map<string, G>()
  dir = 'TB'
  node(id: string, label?: string, shape?: Shape, group?: string) {
    let n = this.nodes.get(id)
    if (!n) this.nodes.set(id, (n = { id, label: id, shape: 'box', w: 0, h: 0, x: 0, y: 0, r: 0 }))
    if (label !== undefined) n.label = tidy(label)
    if (shape) n.shape = shape
    if (group && !n.group) n.group = group
    return n
  }
  /** Rows from top to bottom, long lines bent around what is between, few crossings, then the picture. */
  draw(name: string) {
    this.nodes.forEach((n) => { let g = n.group; while (g) { this.nodes.delete(g); g = this.groups.get(g)?.up } }) // an arrow to a group is not a box of its own
    const flat = /LR|RL/.test(this.dir), all = [...this.nodes.values()], id = `dg${++uid}`
    if (!all.length) throw new Error('This diagram is empty')
    if (all.length > 600 || this.edges.length > 1500) throw new Error('This diagram is too large to draw')
    for (const n of all) {
      if (n.rows) { const l = [n.label, ...n.rows.flat()]; n.w = Math.max(90, ...l.map((t, i) => wide(t, !i) + 28)); n.h = 30 + n.rows.reduce((s, r) => s + r.length * LH + 12, 0); continue }
      const l = wrap(n.label), w = Math.max(...l.map((t) => wide(t))), h = l.length * LH
      ;[n.w, n.h] = n.shape === 'start' || n.shape === 'end' ? [18, 18] : n.shape === 'bar' ? (flat ? [6, 60] : [60, 6]) : n.shape === 'circle' || n.shape === 'double' ? [Math.max(w, h) + 28, Math.max(w, h) + 28] : n.shape === 'rhombus' ? [w * 1.25 + h + 34, h * 1.5 + w * 0.22 + 24] : [w + (/hex|slant|back|trap|flag|sub/.test(n.shape) ? 50 : 34), h + (n.shape === 'drum' ? 34 : 22)]
    }
    // An arrow to a group points at the first thing in it.
    const real = (k: string): string => (this.groups.has(k) ? all.find((n) => { let g = n.group; while (g && g !== k) g = this.groups.get(g)?.up; return g === k })?.id ?? this.node(k).id : k)
    const E = this.edges.map((e) => ({ ...e, a: real(e.a), b: real(e.b) })), out = new Map<string, E[]>()
    E.forEach((e) => (out.get(e.a) ?? out.set(e.a, []).get(e.a)!).push(e))
    // Arrows that go back up would make a circle: they are turned around while the rows are made.
    const seen = new Map<string, number>(), back = new Set<E>()
    const visit = (s: string) => { const stack: [string, number][] = [[s, 0]]; seen.set(s, 1); while (stack.length) { const top = stack[stack.length - 1], e = out.get(top[0])?.[top[1]++]; if (!e) { seen.set(top[0], 2); stack.pop() } else if (seen.get(e.b) === 1) back.add(e); else if (!seen.has(e.b)) { seen.set(e.b, 1); stack.push([e.b, 0]) } } }
    const into = new Set(E.map((e) => e.b))
    ;[...this.nodes.keys()].sort((a, b) => +into.has(a) - +into.has(b)).forEach((k) => seen.has(k) || visit(k))
    const down = E.filter((e) => e.a !== e.b).map((e) => ({ e, a: back.has(e) ? e.b : e.a, b: back.has(e) ? e.a : e.b })), deg = new Map<string, number>(), next = new Map<string, typeof down>()
    down.forEach((d) => { deg.set(d.b, (deg.get(d.b) ?? 0) + 1); (next.get(d.a) ?? next.set(d.a, []).get(d.a)!).push(d) })
    const todo = [...this.nodes.values()].filter((n) => !deg.get(n.id))
    for (let i = 0; i < todo.length; i++) for (const d of next.get(todo[i].id) ?? []) { const t = this.nodes.get(d.b)!; t.r = Math.max(t.r, todo[i].r + d.e.len); deg.set(d.b, deg.get(d.b)! - 1); if (!deg.get(d.b)) todo.push(t) }
    // What only leads somewhere stands right before it, not far above.
    for (let i = todo.length - 1; i >= 0; i--) { const n = next.get(todo[i].id); if (n && !down.some((d) => d.b === todo[i].id)) todo[i].r = Math.min(...n.map((d) => this.nodes.get(d.b)!.r - d.e.len)) }
    type P = { n?: N; w: number; h: number; r: number; x: number; k: number; up: P[]; dn: P[]; g: string; label?: string }
    const P = new Map<string, P>(), rows: P[][] = [], put = (p: P) => ((rows[p.r] ??= []).push(p), p)
    const low = Math.min(...all.map((n) => n.r)), side = (n: { w: number; h: number }) => (flat ? n.h : n.w)
    for (const n of this.nodes.values()) { n.r -= low; P.set(n.id, put({ n, w: side(n), h: flat ? n.w : n.h, r: n.r, x: 0, k: 0, up: [], dn: [], g: n.group ?? '' })) }
    const ways = new Map<E, P[]>()
    for (const { e, a, b } of down) {
      const A = P.get(a)!, B = P.get(b)!, l = e.label ? wrap(tidy(e.label), 150) : [], mid = Math.floor((A.r + B.r) / 2)
      let p = A
      const way = [A]
      for (let r = A.r + 1; r < B.r; r++) { const q = put({ w: 10, h: 0, r, x: 0, k: 0, up: [p], dn: [], g: A.g === B.g ? A.g : '' }); if (r === mid && l.length) { q.w = flat ? l.length * LH + 8 : Math.max(...l.map((t) => wide(t))) + 16 } p.dn.push(q); way.push(q); p = q }
      p.dn.push(B); B.up.push(p); way.push(B)
      ways.set(e, back.has(e) ? way.reverse() : way)
    }
    const R = rows.filter(Boolean), path = (g: string): string => (g ? path(this.groups.get(g)?.up ?? '') + '/' + g : '')
    R.forEach((r) => r.forEach((p, i) => (p.k = i)))
    const cross = () => R.reduce((s, r) => { const e = r.flatMap((p) => p.dn.map((q) => [p.k, q.k])); let c = 0; for (let i = 0; i < e.length; i++) for (let j = i + 1; j < e.length; j++) if ((e[i][0] - e[j][0]) * (e[i][1] - e[j][1]) < 0) c++; return s + c }, 0)
    const light = E.length < 200, mean = (l: P[], d: number) => (l.length ? l.reduce((s, q) => s + q.k, 0) / l.length : d)
    let best = Infinity, kept = R.map((r) => [...r])
    for (let t = 0; t < (light ? 14 : 4); t++) {
      for (const r of t % 2 ? [...R].reverse() : R) {
        const m = new Map(r.map((p) => [p, mean(t % 2 ? p.dn : p.up, p.k)])), gm = new Map<string, number[]>()
        r.forEach((p) => { let g = p.g; while (g) { (gm.get(g) ?? gm.set(g, []).get(g)!).push(m.get(p)!); g = this.groups.get(g)?.up ?? '' } })
        // Things of one group stay next to each other.
        const key = (p: P) => [...path(p.g).split('/').filter(Boolean).map((g) => gm.get(g)!.reduce((a, b) => a + b, 0) / gm.get(g)!.length), m.get(p)!]
        const keys = new Map(r.map((p) => [p, key(p)]))
        r.sort((a, b) => { const x = keys.get(a)!, y = keys.get(b)!; for (let i = 0; i < Math.max(x.length, y.length); i++) { const d = (x[i] ?? x[x.length - 1]) - (y[i] ?? y[y.length - 1]); if (Math.abs(d) > 1e-6) return d } return a.k - b.k }).forEach((p, i) => (p.k = i))
      }
      const c = light ? cross() : t ? 1 : 2
      if (c < best) { best = c; kept = R.map((r) => [...r]) }
      if (!c) break
    }
    kept.forEach((r, i) => { R[i] = r; r.forEach((p, k) => (p.k = k)) })
    // Everything moves towards the middle of its neighbours, as far as the row allows.
    const gap = (a: P, b: P) => (a.w + b.w) / 2 + (a.n && b.n ? 34 : 18) + (a.g !== b.g ? 26 : 0)
    R.forEach((r) => { let x = 0; r.forEach((p, i) => { x = i ? x + gap(r[i - 1], p) : 0; p.x = x }); const m = (r[0].x + x) / 2; r.forEach((p) => (p.x -= m)) })
    for (let t = 0; t < 24; t++) for (const r of t % 2 ? [...R].reverse() : R) {
      const want = r.map((p) => { const l = t > 15 ? [...p.up, ...p.dn] : t % 2 ? p.dn : p.up, s = l.map((q) => q.x).sort((a, b) => a - b), m = s.length >> 1; return s.length ? (s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2) : p.x })
      const a = [...want], b = [...want]
      for (let i = 1; i < r.length; i++) a[i] = Math.max(a[i], a[i - 1] + gap(r[i - 1], r[i]))
      for (let i = r.length - 2; i >= 0; i--) b[i] = Math.min(b[i], b[i + 1] - gap(r[i], r[i + 1]))
      r.forEach((p, i) => (p.x = (a[i] + b[i]) / 2))
    }
    // A frame keeps everything out that does not belong to it: what overlaps is moved aside, the innermost groups first.
    type Block = { ps: P[]; lo: number; hi: number; r0: number; r1: number }
    const pack = (up: string): Block[] => {
      const list: Block[] = [...P.values(), ...[...ways.values()].flat()].filter((p, i, a) => p.g === up && a.indexOf(p) === i).map((p) => ({ ps: [p], lo: p.x - p.w / 2, hi: p.x + p.w / 2, r0: p.r, r1: p.r }))
      for (const g of this.groups.values()) if ((g.up ?? '') === up) {
        const b = pack(g.id)
        if (!b.length) continue
        const f = { ps: b.flatMap((k) => k.ps), lo: Math.min(...b.map((k) => k.lo)) - (flat ? 30 : 14), hi: Math.max(...b.map((k) => k.hi)) + 14, r0: Math.min(...b.map((k) => k.r0)), r1: Math.max(...b.map((k) => k.r1)) }, more = flat ? 0 : Math.max(0, wide(g.label) + 24 - f.hi + f.lo) / 2
        list.push({ ...f, lo: f.lo - more, hi: f.hi + more })
      }
      list.sort((a, b) => a.lo + a.hi - b.lo - b.hi).forEach((b, i) => {
        for (let k = 0; k < i; k++) { const a = list[k], d = a.hi + 18 - b.lo; if (d > 0 && a.r1 >= b.r0 && b.r1 >= a.r0) { b.ps.forEach((p) => (p.x += d)); b.lo += d; b.hi += d; k = -1 } }
      })
      return list
    }
    if (this.groups.size) pack('')
    let y = 0
    const Y: number[] = [], labels = new Set(E.filter((e) => e.label && ways.get(e)?.length === 2).map((e) => Math.min(ways.get(e)![0].r, ways.get(e)![1].r))), flatLabel = (r: number) => Math.max(0, ...E.filter((e) => e.label && ways.get(e)?.length === 2 && Math.min(ways.get(e)![0].r, ways.get(e)![1].r) === r).map((e) => (flat ? Math.max(...wrap(tidy(e.label!), 150).map((t) => wide(t))) : wrap(tidy(e.label!), 150).length * LH)))
    R.forEach((r, i) => { const h = Math.max(10, ...r.map((p) => p.h)); Y[i] = y + h / 2; y += h + 46 + (labels.has(r[0].r) ? flatLabel(r[0].r) : 0) + (this.groups.size ? 16 : 0) })
    const at = new Map<number, number>(); R.forEach((r, i) => r.forEach((p) => at.set(p.r, Y[i])))
    const turn = this.dir === 'BT' || this.dir === 'RL' ? -1 : 1, xy = (p: P): [number, number] => (flat ? [turn * at.get(p.r)!, p.x] : [p.x, turn * at.get(p.r)!])
    for (const p of P.values()) [p.n!.x, p.n!.y] = xy(p)
    let x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9
    const cover = (a: number, b: number, c: number, d: number) => { x0 = Math.min(x0, a); y0 = Math.min(y0, b); x1 = Math.max(x1, c); y1 = Math.max(y1, d) }
    this.nodes.forEach((n) => cover(n.x - n.w / 2, n.y - n.h / 2, n.x + n.w / 2, n.y + n.h / 2))
    // Groups: a frame around everything inside.
    const frames: string[] = [], boxes = new Map<string, number[]>(), level = (g?: string): number => (g ? 1 + level(this.groups.get(g)?.up) : 0)
    for (const g of [...this.groups.values()].sort((a, b) => level(b.id) - level(a.id))) {
      const m = [...all.filter((n) => n.group === g.id).map((n) => [n.x - n.w / 2, n.y - n.h / 2, n.x + n.w / 2, n.y + n.h / 2]), ...[...this.groups.values()].filter((k) => k.up === g.id && boxes.has(k.id)).map((k) => boxes.get(k.id)!)]
      if (!m.length) continue
      const b = [Math.min(...m.map((v) => v[0])) - 14, Math.min(...m.map((v) => v[1])) - 30, Math.max(...m.map((v) => v[2])) + 14, Math.max(...m.map((v) => v[3])) + 14], w = wide(g.label) + 24
      if (b[2] - b[0] < w) { const d = (w - b[2] + b[0]) / 2; b[0] -= d; b[2] += d }
      boxes.set(g.id, b); cover(b[0], b[1], b[2], b[3])
      frames.unshift(`<rect class="gp" x="${b[0]}" y="${b[1]}" width="${b[2] - b[0]}" height="${b[3] - b[1]}" rx="12"></rect><text class="gt" x="${(b[0] + b[2]) / 2}" y="${b[1] + 16}" text-anchor="middle" dominant-baseline="central">${esc(g.label)}</text>`)
    }
    const lines: string[] = [], tags: string[] = [], same = new Map<string, number>(), tag = (e: E) => (e.label ? (flat ? wrap(tidy(e.label), 150).length * LH : Math.max(...wrap(tidy(e.label), 150).map((t) => wide(t)))) + 14 : 0)
    for (const e of E) {
      if (e.hidden) continue
      const A = this.nodes.get(e.a)!, B = this.nodes.get(e.b)!, cls = `ed${e.dash ? ' ds' : ''}${e.thick ? ' tk' : ''}`, mk = `${e.from ? ` marker-start="url(#${id}${e.from})"` : ''}${e.to ? ` marker-end="url(#${id}${e.to})"` : ''}`
      let d = '', m: [number, number]
      if (e.a === e.b) { const x = A.x + A.w / 2, h = Math.min(14, A.h / 3); d = `M${x} ${A.y - h}C${x + 38} ${A.y - h - 10} ${x + 38} ${A.y + h + 10} ${x + 2} ${A.y + h}`; m = [x + 34 + (e.label ? wide(tidy(e.label)) / 2 : 0), A.y]; cover(A.x, A.y, x + 40, A.y) }
      else {
        const pts = ways.get(e)!.map(xy), k = `${[e.a, e.b].sort()}`, nth = same.get(k) ?? 0, room = Math.max(34, ...E.filter((o) => `${[o.a, o.b].sort()}` === k).map(tag))
        same.set(k, nth + 1)
        const bend = pts.length === 2 && nth ? (nth % 2 ? 1 : -1) * Math.ceil(nth / 2) * room : 0
        if (bend) pts.splice(1, 0, flat ? [(pts[0][0] + pts[1][0]) / 2, (pts[0][1] + pts[1][1]) / 2 + bend] : [(pts[0][0] + pts[1][0]) / 2 + bend, (pts[0][1] + pts[1][1]) / 2])
        const last = pts.length - 1
        pts[0] = edge(A, pts[1]); pts[last] = edge(B, pts[last - 1])
        d = `M${pts[0].map(f1).join(' ')}`
        for (let i = 1; i <= last; i++) { const [px, py] = pts[i - 1], [qx, qy] = pts[i], h = flat ? (qx - px) / 2 : (qy - py) / 2; d += flat ? `C${f1(px + h)} ${f1(py)} ${f1(qx - h)} ${f1(qy)} ${f1(qx)} ${f1(qy)}` : `C${f1(px)} ${f1(py + h)} ${f1(qx)} ${f1(qy - h)} ${f1(qx)} ${f1(qy)}` }
        const c = Math.floor(last / 2)
        m = last % 2 ? [(pts[c][0] + pts[c + 1][0]) / 2, (pts[c][1] + pts[c + 1][1]) / 2] : pts[c]
        pts.forEach(([x, y]) => cover(x, y, x, y))
        for (const [t, p, q] of [[e.near, pts[0], pts[1]], [e.far, pts[last], pts[last - 1]]] as const) if (t) tags.push(`<text class="el" x="${f1(p[0] + Math.sign(q[0] - p[0] || 1) * 14)}" y="${f1(p[1] + Math.sign(q[1] - p[1] || 1) * 13)}" text-anchor="middle" dominant-baseline="central">${esc(tidy(t))}</text>`)
      }
      lines.push(`<path class="${cls}" d="${d}"${mk}></path>`)
      if (e.label) { const l = wrap(tidy(e.label), 150), w = Math.max(...l.map((t) => wide(t))) + 10, h = l.length * LH; tags.push(`<rect class="lb" x="${f1(m[0] - w / 2)}" y="${f1(m[1] - h / 2)}" width="${f1(w)}" height="${h}" rx="6"></rect>${words(l, m[0], m[1], ' class="el"')}`); cover(m[0] - w / 2, m[1] - h / 2, m[0] + w / 2, m[1] + h / 2) }
    }
    const pad = 10
    return picture(x1 - x0 + pad * 2, y1 - y0 + pad * 2, `${heads(id)}<g transform="translate(${f1(pad - x0)} ${f1(pad - y0)})">${frames.join('')}${lines.join('')}${[...this.nodes.values()].map(shape).join('')}${tags.join('')}</g>`, name)
  }
}
const f1 = (n: number) => +n.toFixed(1)
/** Where a line towards `q` leaves the outline. */
function edge(n: N, q: [number, number]): [number, number] {
  const dx = q[0] - n.x || 0.001, dy = q[1] - n.y || 0.001, w = n.w / 2 + 1, h = n.h / 2 + 1
  const k = /circle|double|start|end/.test(n.shape) ? w / Math.hypot(dx, dy) : n.shape === 'rhombus' ? 1 / (Math.abs(dx) / w + Math.abs(dy) / h) : Math.min(w / Math.abs(dx), h / Math.abs(dy))
  return [n.x + dx * k, n.y + dy * k]
}
function shape(n: N) {
  const w = n.w / 2, h = n.h / 2, { x, y } = n, st = n.style ? ` style="${esc(n.style)}"` : '', poly = (...p: number[]) => `<polygon class="nd"${st} points="${p.map((v, i) => f1(v + (i % 2 ? y : x))).join(' ')}"></polygon>`, rect = (r: number) => `<rect class="nd"${st} x="${f1(x - w)}" y="${f1(y - h)}" width="${f1(n.w)}" height="${f1(n.h)}" rx="${r}"></rect>`
  const ink = /color:\s*([#\w]+)/.exec(n.style ?? '')?.[1], text = words(wrap(n.label), x, y + (n.shape === 'drum' ? 5 : 0), ink ? ` style="fill:${ink}"` : '')
  switch (n.shape) {
    case 'start': return `<circle class="ln" cx="${x}" cy="${y}" r="8"></circle>`
    case 'end': return `<circle class="hl" cx="${x}" cy="${y}" r="8.5"></circle><circle class="ln" cx="${x}" cy="${y}" r="4.5"></circle>`
    case 'bar': return `<rect class="ln" x="${x - w}" y="${y - h}" width="${n.w}" height="${n.h}" rx="3"></rect>`
    case 'round': return rect(11) + text
    case 'pill': return rect(h) + text
    case 'circle': case 'double': return `<circle class="nd"${st} cx="${f1(x)}" cy="${f1(y)}" r="${f1(w)}"></circle>${n.shape === 'double' ? `<circle class="nd" fill-opacity="0" cx="${f1(x)}" cy="${f1(y)}" r="${f1(w - 4)}"></circle>` : ''}${text}`
    case 'rhombus': return poly(0, -h, w, 0, 0, h, -w, 0) + text
    case 'hex': return poly(-w + 14, -h, w - 14, -h, w, 0, w - 14, h, -w + 14, h, -w, 0) + text
    case 'slant': return poly(-w + 16, -h, w, -h, w - 16, h, -w, h) + text
    case 'back': return poly(-w, -h, w - 16, -h, w, h, -w + 16, h) + text
    case 'trap': return poly(-w + 16, -h, w - 16, -h, w, h, -w, h) + text
    case 'flag': return poly(-w, -h, w, -h, w, h, -w, h, -w + 14, 0) + text
    case 'sub': return `${rect(4)}<path class="ls" d="M${f1(x - w + 9)} ${f1(y - h)}v${n.h}M${f1(x + w - 9)} ${f1(y - h)}v${n.h}"></path>${text}`
    case 'drum': return `<path class="nd"${st} d="M${f1(x - w)} ${f1(y - h + 7)}a${f1(w)} 7 0 0 1 ${f1(n.w)} 0v${f1(n.h - 14)}a${f1(w)} 7 0 0 1 ${f1(-n.w)} 0z"></path><path class="ls" d="M${f1(x - w)} ${f1(y - h + 7)}a${f1(w)} 7 0 0 0 ${f1(n.w)} 0"></path>${text}`
    case 'class': {
      let t = y - h + 30
      return `${rect(9)}<text class="b" x="${f1(x)}" y="${f1(y - h + 15)}" text-anchor="middle" dominant-baseline="central">${esc(n.label)}</text>${n.rows!.map((r) => { const s = `<path class="ls" d="M${f1(x - w)} ${f1(t)}h${f1(n.w)}"></path>${r.map((l, i) => `<text x="${f1(x - w + 12)}" y="${f1(t + 6 + LH / 2 + i * LH)}" dominant-baseline="central">${esc(l)}</text>`).join('')}`; t += r.length * LH + 12; return s }).join('')}`
    }
  }
  return rect(6) + text
}

const SHAPES: [RegExp, Shape][] = [[/^\(\(\((.*)\)\)\)$/s, 'double'], [/^\(\((.*)\)\)$/s, 'circle'], [/^\(\[(.*)\]\)$/s, 'pill'], [/^\[\((.*)\)\]$/s, 'drum'], [/^\[\[(.*)\]\]$/s, 'sub'], [/^\{\{(.*)\}\}$/s, 'hex'], [/^\[\/(.*)\/\]$/s, 'slant'], [/^\[\\(.*)\\\]$/s, 'back'], [/^\[\/(.*)\\\]$/s, 'trap'], [/^\[\\(.*)\/\]$/s, 'trap'], [/^>(.*)\]$/s, 'flag'], [/^\{(.*)\}$/s, 'rhombus'], [/^\((.*)\)$/s, 'round'], [/^\[(.*)\]$/s, 'box']]
const paint = (s: string) => s.split(/[,;]/).map((x) => x.trim()).filter((x) => /^(fill|stroke|color|stroke-width|stroke-dasharray)\s*:\s*[#\w. ()%-]+$/.test(x) && !/url/i.test(x)).join(';')

function flow(lines: string[]) {
  const c = new Chart(), stack: string[] = [], kinds = new Map<string, string>()
  c.dir = /^(?:graph|flowchart)\s+(TB|TD|BT|LR|RL)/.exec(lines[0])?.[1] ?? 'TB'
  const rest = lines[0].replace(/^(graph|flowchart)(\s+(TB|TD|BT|LR|RL))?\s*;?/, '')
  for (let l of [rest, ...lines.slice(1)].flatMap(parts)) {
    l = l.trim()
    let m: RegExpExecArray | null
    if (!l || /^(direction|click|linkStyle|accTitle|accDescr)\b/.test(l)) continue
    if ((m = /^subgraph\s*(.*)$/.exec(l))) { const [, k, t] = /^([\w-]+)\s*\[(.*)\]$/.exec(m[1]) ?? [, m[1] || `g${c.groups.size}`, m[1]]; c.groups.set(k!, { id: k!, label: tidy(t ?? ''), up: stack.at(-1) }); stack.push(k!); continue }
    if (/^end$/.test(l)) { stack.pop(); continue }
    if ((m = /^classDef\s+(\S+)\s+(.*)$/.exec(l))) { m[1].split(',').forEach((k) => kinds.set(k, paint(m![2]))); continue }
    if ((m = /^class\s+(\S+)\s+(\S+)$/.exec(l))) { m[1].split(',').forEach((k) => (c.node(k).style = `@${m![2]}`)); continue }
    if ((m = /^style\s+(\S+)\s+(.*)$/.exec(l))) { c.node(m[1]).style = paint(m[2]); continue }
    let at = 0
    const some = () => { // A & B[text]:::kind
      const ids: string[] = []
      for (;;) {
        const n = /^\s*([\p{L}\p{N}_](?:[\p{L}\p{N}_.]|-(?![-.=]))*)/u.exec(l.slice(at))
        if (!n) throw new Error(`This line cannot be read: ${l}`)
        at += n[0].length
        let label: string | undefined, form: Shape | undefined
        if (/[[({>]/.test(l[at] ?? '')) {
          let d = 0, q = false, i = at
          for (; i < l.length; i++) { const ch = l[i]; if (ch === '"') q = !q; else if (q) continue; else if (/[[({]/.test(ch) || (ch === '>' && i === at)) d++; else if (/[\])}]/.test(ch) && --d === 0) { i++; break } }
          const body = l.slice(at, i)
          for (const [re, s] of SHAPES) { const b = re.exec(body); if (b) { label = b[1]; form = s; break } }
          at = i
        }
        const node = c.node(n[1], label, form, stack.at(-1)), k = /^:::([\w-]+)/.exec(l.slice(at))
        if (k) { node.style = `@${k[1]}`; at += k[0].length }
        ids.push(n[1])
        const and = /^\s*&/.exec(l.slice(at))
        if (!and) return ids
        at += and[0].length
      }
    }
    let from = some()
    while (l.slice(at).trim()) {
      const s = l.slice(at)
      // A --> B, A -- text --> B, A -->|text| B, A -.-> B, A ==> B, A o--o B, A ~~~ B
      const e = /^\s*([<ox](?=[-=]))?(--+|==+|-\.+-?|~~~+)(?:([>ox])(?=\s|\||[\p{L}\p{N}])|(?=\s*\|))?(?:\s*\|([^|]*)\|)?/u.exec(s), t = /^\s*([<ox](?=[-=]))?(--|==|-\.)\s*([^\s>|.=-](?:.*?[^\s.=-])??|".*?")\s*(--+|==+|\.+-|-)([>ox])?(?=\s|[\p{L}\p{N}])/u.exec(s)
      const ends: Record<string, string> = { '>': 'a', '<': 'a', o: 'o', x: 'x' }
      let link: Omit<E, 'a' | 'b'>
      if (t && !(e && (e[3] || e[4] !== undefined))) { at += t[0].length; link = { label: t[3], from: ends[t[1]], to: ends[t[5]], dash: t[2] === '-.', thick: t[2] === '==', len: Math.max(1, t[4].replace(/[^-=.]/g, '').length - 1) } }
      else if (e) { at += e[0].length; const k = e[2].length; link = { label: e[4], from: ends[e[1]], to: ends[e[3]], dash: e[2][1] === '.', thick: e[2][0] === '=', hidden: e[2][0] === '~', len: e[2][1] === '.' ? Math.max(1, k - 2) : Math.max(1, k - (e[3] ? 1 : 2)) } }
      else throw new Error(`This line cannot be read: ${l}`)
      const to = some()
      for (const a of from) for (const b of to) c.edges.push({ a, b, ...link })
      from = to
    }
  }
  for (const n of c.nodes.values()) if (n.style?.[0] === '@') n.style = kinds.get(n.style.slice(1))
  return c
}
/** Several statements can share a line, separated by a semicolon that is not inside quotes or an entity. */
const parts = (l: string) => l.match(/(?:"[^"]*"|#\w+;|[^;])+/g) ?? []

function state(lines: string[]) {
  const c = new Chart(), stack: string[] = []
  let note = false
  const id = (k: string, end: boolean) => { if (k !== '[*]') { if (!c.groups.has(k)) { const n = c.node(k, undefined, undefined, stack.at(-1)); if (n.shape === 'box') n.shape = 'round' } return k } const s = `${end ? 'end' : 'start'} ${stack.join('/')}`; c.node(s, '', end ? 'end' : 'start', stack.at(-1)); return s }
  for (const l of lines.slice(1).map((l) => l.trim())) {
    let m: RegExpExecArray | null
    if (note) { note = !/^end note$/.test(l); continue }
    if (!l || /^(classDef|class|--|hide|scale)\b/.test(l) || l === '--') continue
    if ((m = /^direction\s+(\w+)/.exec(l))) { if (!stack.length) c.dir = m[1]; continue }
    if (/^note\b/.test(l)) { note = !l.includes(':'); continue }
    if (l === '}') { stack.pop(); continue }
    if ((m = /^state\s+"(.*)"\s+as\s+(\S+?)\s*(\{)?$/.exec(l) ?? /^state\s+()(\S+?)\s*(\{)$/.exec(l))) { if (m[3]) { c.nodes.delete(m[2]); c.groups.set(m[2], { id: m[2], label: m[1] || m[2], up: stack.at(-1) }); stack.push(m[2]) } else c.node(id(m[2], false), m[1]); continue }
    if ((m = /^state\s+(\S+)\s+<<(\w+)>>$/.exec(l))) { c.node(m[1], '', m[2] === 'choice' ? 'rhombus' : 'bar', stack.at(-1)); continue }
    if ((m = /^(\S+)\s*-->\s*([^\s:]+)\s*(?::\s*(.*))?$/.exec(l))) { c.edges.push({ a: id(m[1], false), b: id(m[2], true), label: m[3], to: 'a', len: 1 }); continue }
    if ((m = /^([^\s:]+)\s*:\s*(.*)$/.exec(l))) { c.node(id(m[1], false), m[2]); continue }
    if (/^\S+$/.test(l)) id(l, false)
    else throw new Error(`This line cannot be read: ${l}`)
  }
  return c
}

function classes(lines: string[]) {
  const c = new Chart(), of = (k: string) => { const g = /~(.+)~/.exec(k), name = k.replace(/~.+~|["`]/g, ''), n = c.node(name); n.shape = 'class'; n.rows ??= [[], []]; if (g) n.label = `${name}<${g[1]}>`; return n }
  const add = (n: N, t: string) => { t = t.trim(); if (/^<<.*>>$/.test(t)) n.label = `${t.replace(/<<(.*)>>/, '«$1»')} ${n.label}`; else if (t) n.rows![/\(/.test(t) ? 1 : 0].push(t.replace(/~([^~]+)~/g, '<$1>').replace(/[*$]$/, '')) }
  let open: N | null = null
  for (const l of lines.slice(1).map((l) => l.trim())) {
    let m: RegExpExecArray | null
    if (open) { if (l === '}') open = null; else add(open, l); continue }
    if (!l || l === '}' || /^(note|namespace|click|style|classDef|cssClass|link|callback)\b/.test(l)) continue
    if ((m = /^direction\s+(\w+)/.exec(l))) { c.dir = m[1]; continue }
    if ((m = /^class\s+([^\s{[]+)(?:\["(.*)"\])?\s*(\{)?\s*(\})?$/.exec(l))) { const n = of(m[1]); if (m[2]) n.label = m[2]; if (m[3] && !m[4]) open = n; continue }
    if ((m = /^(<<.*>>)\s+(\S+)$/.exec(l))) { add(of(m[2]), m[1]); continue }
    if ((m = /^(\S+)\s*(?:"([^"]*)")?\s*(<\||\*|o|<)?(--|\.\.)(\|>|\*|o|>)?\s*(?:"([^"]*)")?\s*([^\s:]+)\s*(?::\s*(.*))?$/.exec(l))) { const e: Record<string, string> = { '<|': 't', '|>': 't', '*': 'c', o: 'd', '<': 'a', '>': 'a' }; c.edges.push({ a: of(m[1]).id, b: of(m[7]).id, near: m[2], far: m[6], from: e[m[3]], to: e[m[5]], dash: m[4] === '..', label: m[8], len: 1 }); continue }
    if ((m = /^(\S+)\s*:\s*(.*)$/.exec(l))) { add(of(m[1]), m[2]); continue }
    throw new Error(`This line cannot be read: ${l}`)
  }
  c.nodes.forEach((n) => (n.rows = n.rows!.filter((r) => r.length)))
  return c
}

function mind(lines: string[]) {
  const c = new Chart(), stack: [number, string][] = []
  c.dir = 'LR'
  lines.slice(1).filter((l) => l.trim() && !/^\s*::/.test(l)).forEach((l, i) => {
    const deep = /^\s*/.exec(l)![0].replace(/\t/g, '    ').length, t = l.trim().replace(/:::.*$/, ''), b = /^[^[({]*?([[({].*)$/s.exec(t)
    let label = t, form: Shape = 'round'
    if (b) for (const [re, s] of SHAPES) { const x = re.exec(b[1]); if (x) { label = x[1]; form = s; break } }
    while (stack.length && stack.at(-1)![0] >= deep) stack.pop()
    c.node(`m${i}`, label, stack.length ? form : 'pill')
    if (stack.length) c.edges.push({ a: stack.at(-1)![1], b: `m${i}`, len: 1 })
    stack.push([deep, `m${i}`])
  })
  return c
}

function sequence(lines: string[]) {
  type Who = { id: string; label: string; actor: boolean; x: number; w: number; on: number[] }
  type Step = { k: 'msg' | 'note' | 'open' | 'else' | 'close'; a?: Who; b?: Who; text: string; dash?: boolean; head?: string; side?: string; kind?: string; n?: number }
  const who = new Map<string, Who>(), steps: Step[] = [], bars: [Who, number, number, number][] = []
  let auto = false, count = 0
  const of = (k: string, label?: string, actor = false) => { k = k.trim(); let w = who.get(k); if (!w) who.set(k, (w = { id: k, label: tidy(label ?? k), actor, x: 0, w: 0, on: [] })); return w }
  const acts: [number, Who, boolean][] = []
  for (const l of lines.slice(1).map((l) => l.trim())) {
    let m: RegExpExecArray | null
    if (!l || /^(title|box|link|links|accTitle|accDescr|create|destroy)\b/.test(l)) continue
    if (/^autonumber/.test(l)) { auto = true; continue }
    if ((m = /^(participant|actor)\s+(.+?)(?:\s+as\s+(.*))?$/.exec(l))) { of(m[2], m[3], m[1] === 'actor'); continue }
    if ((m = /^(de)?activate\s+(.+)$/.exec(l))) { acts.push([steps.length - 1, of(m[2]), !m[1]]); continue }
    if ((m = /^note\s+(left of|right of|over)\s+([^:]+):\s*(.*)$/i.exec(l))) { const [a, b] = m[2].split(',').map((x) => of(x)); steps.push({ k: 'note', a, b: b ?? a, side: m[1].toLowerCase(), text: m[3] }); continue }
    if ((m = /^(loop|alt|opt|par|critical|break|rect)\b\s*(.*)$/.exec(l))) { steps.push({ k: 'open', kind: m[1], text: m[1] === 'rect' ? '' : m[2] }); continue }
    if ((m = /^(else|and|option)\b\s*(.*)$/.exec(l))) { steps.push({ k: 'else', text: m[2] }); continue }
    if (/^end$/.test(l)) { steps.push({ k: 'close', text: '' }); continue }
    if ((m = /^(.+?)\s*(<<)?(--?)(>>|>|x|\))\s*([+-])?\s*([^:]+?)\s*:\s*(.*)$/.exec(l))) {
      const a = of(m[1]), b = of(m[6])
      steps.push({ k: 'msg', a, b, dash: m[3] === '--', head: m[4] === '>' ? '' : m[4] === 'x' ? 'x' : 'a', text: m[7], n: auto ? ++count : undefined })
      if (m[5] === '+') acts.push([steps.length - 1, b, true])
      if (m[5] === '-') acts.push([steps.length - 1, a, false])
      continue
    }
    throw new Error(`This line cannot be read: ${l}`)
  }
  const W = [...who.values()], id = `dg${++uid}`
  if (!W.length) throw new Error('This diagram is empty')
  if (steps.length > 1500) throw new Error('This diagram is too large to draw')
  W.forEach((w) => (w.w = Math.max(76, ...wrap(w.label, 150).map((t) => wide(t) + 30))))
  // Columns stand far enough apart for the longest message between them.
  const at = new Map(W.map((w, i) => [w, i])), need = W.map((w, i) => (i ? (W[i - 1].w + w.w) / 2 + 34 : 0)), text = (s: Step) => wrap(tidy(s.text), 260)
  for (const s of steps) if (s.k === 'msg') { const [i, j] = [at.get(s.a!)!, at.get(s.b!)!].sort((a, b) => a - b), w = Math.max(...text(s).map((t) => wide(t))) + 46, have = need.slice(i + 1, j + 1).reduce((a, b) => a + b, 0); if (i === j) { if (need[i + 1] !== undefined) need[i + 1] = Math.max(need[i + 1], w + 50) } else if (have < w) for (let k = i + 1; k <= j; k++) need[k] += (w - have) / (j - i) } else if (s.k === 'note' && s.side !== 'over') { const i = at.get(s.a!)! + (s.side === 'left of' ? 0 : 1); if (need[i]) need[i] = Math.max(need[i], Math.max(...text(s).map((t) => wide(t))) + 50) }
  let x = W[0].w / 2
  W.forEach((w, i) => (w.x = x += need[i]))
  const top = Math.max(...W.map((w) => wrap(w.label, 150).length)) * LH + 20 + (W.some((w) => w.actor) ? 26 : 0)
  let y = top + 20, x0 = 0, x1 = x + W[W.length - 1].w / 2
  const body: string[] = [], back: string[] = [], frames: { y: number; kind: string; text: string; cut: [number, string][]; a: number; b: number; d: number }[] = []
  const reach = (a: number, b: number) => { frames.forEach((f) => { f.a = Math.min(f.a, a); f.b = Math.max(f.b, b) }); x0 = Math.min(x0, a - 8); x1 = Math.max(x1, b + 8) }
  steps.forEach((s, i) => {
    const l = text(s)
    if (s.k === 'open') { y += 10; frames.push({ y, kind: s.kind!, text: tidy(s.text), cut: [], a: 1e9, b: -1e9, d: frames.length }); y += 32 }
    else if (s.k === 'else') { const f = frames.at(-1); if (f) { y += 6; f.cut.push([y, tidy(s.text)]); y += 26 } }
    else if (s.k === 'close') {
      const f = frames.pop()
      if (f) {
        const a = Math.min(f.a, W[0].x) - 22, b = Math.max(f.b, f.a > 1e8 ? W[W.length - 1].x : f.b, a + wide(f.kind + f.text) + 70) + 22, w = wide(f.kind, true) + 20
        y += 8
        back.push(`<rect class="gp" x="${f1(a)}" y="${f1(f.y)}" width="${f1(b - a)}" height="${f1(y - f.y)}" rx="9"></rect>${f.kind === 'rect' ? '' : `<path class="tb" d="M${f1(a)} ${f1(f.y + 9)}a9 9 0 0 1 9 -9h${f1(w - 9)}v12l-8 9h${f1(8 - w)}z"></path><text class="b" x="${f1(a + w / 2 - 2)}" y="${f1(f.y + 11)}" text-anchor="middle" dominant-baseline="central">${f.kind}</text><text class="el" x="${f1(a + w + 10)}" y="${f1(f.y + 12)}" dominant-baseline="central">${esc(f.text)}</text>`}${f.cut.map(([v, t]) => `<path class="ls ds" d="M${f1(a)} ${f1(v)}h${f1(b - a)}"></path><text class="el" x="${f1(a + 14)}" y="${f1(v + 13)}" dominant-baseline="central">${esc(t)}</text>`).join('')}`)
        reach(a, b)
        y += 10
      }
    } else if (s.k === 'note') {
      const w = Math.max(...l.map((t) => wide(t))) + 24, h = l.length * LH + 14, [p, q] = [Math.min(s.a!.x, s.b!.x), Math.max(s.a!.x, s.b!.x)], c = s.side === 'left of' ? p - 12 - w / 2 : s.side === 'right of' ? q + 12 + w / 2 : (p + q) / 2, ww = s.side === 'over' ? Math.max(w, q - p + 40) : w
      body.push(`<rect class="nt" x="${f1(c - ww / 2)}" y="${f1(y)}" width="${f1(ww)}" height="${h}" rx="7"></rect>${words(l, c, y + h / 2)}`)
      reach(c - ww / 2, c + ww / 2)
      y += h + 14
    } else {
      const h = l[0] || l.length > 1 ? l.length * LH : 0, a = s.a!, b = s.b!, mk = s.head ? ` marker-end="url(#${id}${s.head})"` : '', deep = (w: Who) => (w.on.length ? (w.on.length - 1) * 4 + 5 : 0)
      const num = s.n ? `<circle class="ln" cx="${f1(a.x)}" cy="${f1(y + h + 6)}" r="8.5"></circle><text class="no" x="${f1(a.x)}" y="${f1(y + h + 6.5)}" text-anchor="middle" dominant-baseline="central">${s.n}</text>` : ''
      if (a === b) { const p = a.x + deep(a); body.push(`${l.map((t, k) => `<text class="el" x="${f1(p + 44)}" y="${f1(y + 15 + k * LH)}" dominant-baseline="central">${esc(t)}</text>`).join('')}<path class="ed${s.dash ? ' ds' : ''}" d="M${f1(p)} ${f1(y + 6)}h28a9 9 0 0 1 9 9v6a9 9 0 0 1 -9 9h-26"${mk}></path>`); reach(p, p + 50 + Math.max(...l.map((t) => wide(t)))); y += Math.max(34, h + 10) }
      else {
        y += h + 6
        const dir = Math.sign(b.x - a.x), p = a.x + dir * deep(a), q = b.x - dir * (deep(b) + 1 + (acts.some(([k, w, on]) => k === i && w === b && on) && !b.on.length ? 5 : 0))
        body.push(`${words(l, (a.x + b.x) / 2, y - 7 - h / 2 + 2, ' class="el"')}<path class="ed${s.dash ? ' ds' : ''}" d="M${f1(p)} ${f1(y)}L${f1(q)} ${f1(y)}"${mk}></path>${num}`)
        reach(Math.min(a.x, b.x), Math.max(a.x, b.x))
        y += 20
      }
    }
    for (const [k, w, on] of acts) if (k === i) { if (on) w.on.push(y - 20); else if (w.on.length) bars.push([w, w.on.pop()!, y - 20, w.on.length]) }
  })
  W.forEach((w) => { while (w.on.length) bars.push([w, w.on.pop()!, y, w.on.length]) })
  y += 6
  const h = y
  const cols = W.map((w) => { const l = wrap(w.label, 150), man = w.actor ? `<circle class="hl" cx="${f1(w.x)}" cy="12" r="7"></circle><path class="ls" d="M${f1(w.x - 11)} 31a11 10 0 0 1 22 0"></path>` : '', b = top - (w.actor ? 34 : 0); return `<path class="lf" d="M${f1(w.x)} ${top}V${f1(h)}"></path>${man}${w.actor ? words(l, w.x, top - b / 2 + 2) : `<rect class="nd" x="${f1(w.x - w.w / 2)}" y="${f1(top - l.length * LH - 18)}" width="${f1(w.w)}" height="${l.length * LH + 18}" rx="9"></rect>${words(l, w.x, top - l.length * LH / 2 - 9)}`}` })
  return picture(x1 - x0 + 20, h + 14, `${heads(id)}<g transform="translate(${f1(10 - x0)} 6)">${back.reverse().join('')}${cols.join('')}${bars.map(([w, a, b, d]) => `<rect class="nd" x="${f1(w.x - 5 + d * 4)}" y="${f1(a)}" width="10" height="${f1(Math.max(8, b - a))}" rx="3"></rect>`).join('')}${body.join('')}</g>`, 'Sequence diagram')
}

function pie(lines: string[]) {
  const all = lines.join('\n'), title = /\btitle\s+(.*)/.exec(all)?.[1] ?? '', show = /showData/.test(lines[0]), list = [...all.matchAll(/"([^"]*)"\s*:\s*([\d.]+)/g)].map((m) => [m[1], +m[2]] as const).filter((x) => x[1] > 0), sum = list.reduce((s, x) => s + x[1], 0)
  if (!sum) throw new Error('This diagram is empty')
  const R = 104, top = title ? 34 : 6, key = Math.max(...list.map((x) => wide(x[0]) + (show ? wide(` [${x[1]}]`) : 0))) + 40, h = Math.max(R * 2, list.length * 25) + top + 10, cy = top + (h - top - 10) / 2
  let a = -Math.PI / 2
  const body = list.map(([, v], i) => { const b = a + (v / sum) * Math.PI * 2, c = (a + b) / 2, p = (t: number, r = R) => `${f1(R + 8 + Math.cos(t) * r)} ${f1(cy + Math.sin(t) * r)}`, d = v === sum ? `M${p(0)}A${R} ${R} 0 1 1 ${p(Math.PI)}A${R} ${R} 0 1 1 ${p(0)}z` : `M${R + 8} ${cy}L${p(a)}A${R} ${R} 0 ${b - a > Math.PI ? 1 : 0} 1 ${p(b)}z`, s = v / sum; a = b; const [x, y] = p(c, R * 0.68).split(' '); return `<path class="pc pc${i % 8}" d="${d}"></path>${s > 0.045 ? `<text class="pt" x="${x}" y="${y}" text-anchor="middle" dominant-baseline="central">${Math.round(s * 100)}%</text>` : ''}` })
  const rows = list.map(([t, v], i) => { const y = cy + (i - (list.length - 1) / 2) * 25; return `<rect class="pc${i % 8}" x="${R * 2 + 34}" y="${f1(y - 7)}" width="14" height="14" rx="4"></rect><text x="${R * 2 + 56}" y="${f1(y)}" dominant-baseline="central">${esc(t)}${show ? ` [${v}]` : ''}</text>` })
  return picture(Math.max(R * 2 + 40 + key, wide(title, true) + 20), h, `${title ? `<text class="b" x="${R + 8}" y="14" text-anchor="middle" dominant-baseline="central">${esc(title)}</text>` : ''}${body.join('')}${rows.join('')}`, title || 'Pie chart')
}

/** The diagram as SVG, or the reason why it cannot be drawn. */
export function diagram(src: string): { svg: string } | { why: string } {
  const lines = src.replace(/^\s*---\n[\s\S]*?\n---\n/, '').replace(/%%\{[\s\S]*?\}%%/g, '').split('\n').filter((l) => l.trim() && !/^\s*%%/.test(l)), kind = /^\s*([\w-]+)/.exec(lines[0] ?? '')?.[1] ?? ''
  try {
    if (/^(graph|flowchart)/.test(kind)) return { svg: flow(lines.map((l, i) => (i ? l : l.trim()))).draw('Flowchart') }
    if (/^stateDiagram/.test(kind)) return { svg: state(lines).draw('State diagram') }
    if (/^classDiagram/.test(kind)) return { svg: classes(lines).draw('Class diagram') }
    if (kind === 'mindmap') return { svg: mind(lines).draw('Mind map') }
    if (kind === 'sequenceDiagram') return { svg: sequence(lines) }
    if (kind === 'pie') return { svg: pie(lines) }
    return { why: kind ? `Neuralis cannot draw this kind of diagram yet: ${kind}` : 'This diagram is empty' }
  } catch (e) { return { why: (e as Error).message } }
}
