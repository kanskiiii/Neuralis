// The knowledge universe: one renderer for the 3D brain and the flat map, fed by the same graph.
// Everything it draws comes from indexed documents. An empty vault is an empty space.
import { locale } from '../lib/i18n'
import * as THREE from 'three'
import { EffectComposer } from 'three/examples/jsm/postprocessing/EffectComposer.js'
import { RenderPass } from 'three/examples/jsm/postprocessing/RenderPass.js'
import { UnrealBloomPass } from 'three/examples/jsm/postprocessing/UnrealBloomPass.js'
import { ShaderPass } from 'three/examples/jsm/postprocessing/ShaderPass.js'
import type { GEdge, GraphStore } from '../lib/graph'
import { EDGES, KINDS } from '../lib/graph'
import { clusterColor, EFFECT, ENVS, ENV_KEYS, FAMILY, FAMILY_OF, MATERIAL, modeOf, pickOf, SHAPE, usePalette } from '../lib/looks.svelte'
import { axesOf, X, Y, Z } from './plot'
import * as S from './shaders'

const PRIORITY = [2, 9, 6, 5, 3, 4, 1, 5, 10, 10, 8] // which links survive when there are too many to draw
// Light is added, `alpha` decides how much of what lies behind stays visible.
const LIGHT = { blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor, blendEquation: THREE.AddEquation, transparent: true, depthWrite: false } as const
const SUN = new THREE.Vector3(0.28, 0.93, 0.22).normalize() // the shadows in field.ts look towards the same light

export interface Hooks {
  hover(id: number, x: number, y: number): void
  subject(id: number, add: boolean): void
  select(id: number, e: { add: boolean; open: boolean }): void
  area(ids: number[]): void
  moved(id: number, x: number, y: number): void
  menu(id: number, x: number, y: number): void
  stats(s: { fps: number; ms: number; links: number; nodes: number; gpu: string }): void
}
type V3 = [number, number, number]
type View = { tx: number; ty: number; tz: number; az: number; el: number; dist: number }
interface Region { id: number; color: THREE.Color; at: V3; tip: V3; hub: number; r: number; lo: V3; hi: V3; list: number[] }

const TAU = Math.PI * 2
/** Charts that are read from the front. They sway where other forms turn all the way round. */
const FACING = ['calendar', 'spiral', 'weave', 'sunrise', 'plot', 'blocks']
/** What everything around the black hole turns about. */
const AXIS = new THREE.Vector3(-0.09983, 0.995, 0)
/** Forms that move by themselves in space, by the number live() in the shaders knows them by. */
const ALIVE: Record<string, number> = { funnel: 1, tornado: 2, jelly: 3, heart: 4, butterfly: 5, ripple: 6, planet: 7, helix: 8, bloom: 9, dandelion: 9, oak: 9, urchin: 9, nova: 9, web: 9 }
/** Here every subject turns by itself: around its own middle, or in the orrery around the sun. */
const TURNING = ['multiverse', 'galaxies', 'clusters', 'orrery']
/** Arrangements that are not one closed form. Lines from a folder to its documents make sense only here. */
const PLAIN = ['brain', 'neural', 'orbital', 'force', 'tree', 'radial', 'clusters', 'galaxy', 'minimal', 'cosmos', 'galaxies', 'matrix', 'core', 'plot']
/** Turns a point round an axis of length 1. Plain numbers, because it runs for every file while something moves. */
function rotate(p: V3, x: number, y: number, z: number, a: number): V3 {
  const c = Math.cos(a), s = Math.sin(a), d = (x * p[0] + y * p[1] + z * p[2]) * (1 - c)
  return [p[0] * c + (y * p[2] - z * p[1]) * s + x * d, p[1] * c + (z * p[0] - x * p[2]) * s + y * d, p[2] * c + (x * p[1] - y * p[0]) * s + z * d]
}

export class Universe {
  r: THREE.WebGLRenderer
  private scene = new THREE.Scene()
  private sky = new THREE.Scene()
  private skyMesh!: THREE.Mesh
  private skyEnv = 0
  private cam = new THREE.PerspectiveCamera(42, 1, 0.02, 80)
  private flatCam = new THREE.Camera()
  private composer: EffectComposer
  private bloom: UnrealBloomPass
  private skyRT = new THREE.WebGLRenderTarget(2, 2, { depthBuffer: false })
  private u: Record<string, THREE.IUniform>
  private n = 0
  private cap = 0
  private w = 0
  private A = new Float32Array(0)
  private B = new Float32Array(0)
  private C = new Uint8Array(0)
  private D = new Float32Array(0)
  private E = new Float32Array(0)
  private want = new Uint8Array(0) // emphasis each node is heading to
  private tex: THREE.DataTexture[] = []
  private ids: number[] = []
  private nodes?: THREE.Points
  private halos?: THREE.Points
  private mirror?: THREE.Points
  private links?: THREE.Mesh
  private linkCount = 0
  private pulses: THREE.Points
  private pulseAt = 0
  private comets: THREE.Mesh
  private cometAt = 0
  private cometWait = 1.5
  private ghosts: THREE.Points
  private ghostAt = 0
  private floor: THREE.Mesh
  private dust: THREE.Points
  private morphing = false
  private dimming = false
  private raf = 0
  private last = performance.now()
  private frames: number[] = []
  private t0 = performance.now()
  private rip = 0
  private ov: CanvasRenderingContext2D
  private quality = 1
  // camera
  private tgt = new THREE.Vector3()
  private az = -2.25
  private el = 0.16
  private dist = 4.3
  private g: View = { tx: 0, ty: 0, tz: 0, az: -2.25, el: 0.16, dist: 4.3 }
  private kept: Record<string, { style: string; g: View }> = {}
  private idle = 0
  private flyT = 0
  private drag: { mode: 'orbit' | 'pan' | 'node' | 'area'; x: number; y: number; sx: number; sy: number; id: number; moved: boolean } | null = null
  private touches = new Map<number, { x: number; y: number }>()
  flat = false
  style = 'brain'
  cfg: any = {}
  sel = -1
  hoverIdx = -1
  until = Infinity
  playing = false
  /** full: everything; calm: a small window on another page; sky: only the surroundings, drawn once. */
  mode: 'full' | 'calm' | 'sky' = 'full'
  areaMode = false

  constructor(private canvas: HTMLCanvasElement, private overlay: HTMLCanvasElement, private store: GraphStore, private hooks: Hooks) {
    this.r = new THREE.WebGLRenderer({ canvas, antialias: false, powerPreference: 'high-performance', alpha: false })
    this.r.outputColorSpace = THREE.LinearSRGBColorSpace
    THREE.ColorManagement.enabled = false
    this.r.autoClear = false
    this.ov = overlay.getContext('2d')!
    const f = (value: any) => ({ value }), v3 = () => f(new THREE.Vector3()), col = (h: string) => f(new THREE.Color(h))
    this.u = {
      uA: f(null), uB: f(null), uC: f(null), uD: f(null), uE: f(null), uTurn: f(0), uMorph: f(1), uTime: f(0), uClock: f(0), uDrift: f(0.0035), uLive: f(0), uLiveT: f(0), uUntil: f(1e20), uSize: f(1), uPx: f(800), uFlat: f(0), uSel: f(-9), uHover: f(-9), uCrowd: f(1), uDense: f(1), uRes: f(new THREE.Vector2(1, 1)),
      uFog: f(0), uDist: f(4), uReach: f(1), uFogC: col('#05060c'), uKey: v3(), uLight: f(1), uReflect: f(0.6), uMat: f(0), uShape: f(0), uMirror: f(0), uFloor: f(-1.2), uFloorA: f(0),
      uHalo: f(1), uGlow: f(0.7), uSpikes: f(0), uCurve: f(0.5), uLinks: f(0.5), uEven: f(1), uWide: f(1), uLink: f(0), uTint: f(0), uFamOn: f(-1), uSolid: f(0), uFam: f(FAMILY.map(() => new THREE.Color())),
      uPulse: f(1), uPGlow: f(1), uShell: f(0), uGrow: f(0), uBody: f(0), uDrawn: f(0), uHole: f(0), uOrbit: f(0), uThread: f(0), uCord: f(Array.from({ length: 13 }, () => new THREE.Vector3())), uFar: f(0), uBeam: f(1), uRich: f(1), uPuff: f(puff()),
      uRip: f(Array.from({ length: 8 }, () => new THREE.Vector4(0, 0, 0, -99))), uRipC: f(Array.from({ length: 8 }, () => new THREE.Vector4())),
      uAspect: f(1), uBright: f(1), uContrast: f(1), uFx: f(0), uStars: f(0), uBg: col('#05060c'), uAmb: col('#3b5bff'), uAmb2: col('#3b5bff'), uSpeed: f(1), uMany: f(1), uDust: col('#cfe0ff'), uRight: v3(), uUp: v3(), uFwd: v3(), uEye: v3(),
    }
    const always = <T extends THREE.Object3D>(m: T, order: number) => { m.frustumCulled = false; m.renderOrder = order; return m }
    this.skyMesh = always(new THREE.Mesh(new THREE.PlaneGeometry(2, 2), this.skyMat(0)), 0)
    this.sky.add(this.skyMesh)
    this.scene.add(always(new THREE.Mesh(new THREE.PlaneGeometry(2, 2), new THREE.ShaderMaterial({ uniforms: { t: { value: this.skyRT.texture } }, vertexShader: S.skyVert, fragmentShader: 'varying vec2 vU; uniform sampler2D t; void main(){ gl_FragColor=vec4(texture2D(t,vU).rgb,1.); }', depthTest: false, depthWrite: false })), -10))
    const N = 5200, p = new Float32Array(N * 3), a = new Float32Array(N * 4)
    for (let i = 0; i < N; i++) {
      p.set([1, 2, 3].map((k) => hash01(i * 7 + k) - 0.5), i * 3)
      a.set([hash01(i * 7 + 4) ** 3, hash01(i * 7 + 5), hash01(i * 7 + 6), hash01(i * 7 + 7)], i * 4)
    }
    const geo = (o: Record<string, [ArrayLike<number>, number]>) => { const g = new THREE.BufferGeometry(); for (const k in o) g.setAttribute(k, new THREE.BufferAttribute(o[k][0] as any, o[k][1])); return g }
    this.dust = always(new THREE.Points(geo({ position: [p, 3], aS: [a, 4] }), this.mat(S.dustVert, S.dustFrag, { ...LIGHT, depthTest: false })), -5) as THREE.Points
    this.floor = always(new THREE.Mesh(new THREE.PlaneGeometry(14, 14), this.mat(S.floorVert, S.floorFrag, { ...LIGHT, side: THREE.DoubleSide })), -2) as THREE.Mesh
    // Rings of slots that the GPU animates by itself.
    const M = 4096
    this.pulses = always(new THREE.Points(geo({ position: [new Float32Array(M * 3), 3], iP: [new Float32Array(M * 4).fill(-99), 4], iC: [new Float32Array(M * 4), 4], iS: [new Float32Array(M * 3), 3] }), this.mat(S.pulseVert, S.pulseFrag, { ...LIGHT, depthTest: false })), 8) as THREE.Points
    this.ghosts = always(new THREE.Points(geo({ position: [new Float32Array(256 * 3), 3], iG: [new Float32Array(256 * 4).fill(-99), 4] }), this.mat(S.ghostVert, S.ghostFrag, LIGHT)), 7) as THREE.Points
    const lights = 96, cg = new THREE.InstancedBufferGeometry(), at: number[] = [], tri: number[] = [], along = [...Array.from({ length: 19 }, (_, i) => i / 18), 2]
    along.forEach((x, i) => { at.push(x, -1, x, 1); if (i) tri.push(i * 2 - 2, i * 2 - 1, i * 2, i * 2 - 1, i * 2 + 1, i * 2) })
    cg.setIndex(tri)
    cg.setAttribute('position', new THREE.BufferAttribute(new Float32Array(along.length * 6), 3))
    cg.setAttribute('aT', new THREE.Float32BufferAttribute(at, 2))
    for (const k of ['iP', 'iQ']) cg.setAttribute(k, new THREE.InstancedBufferAttribute(new Float32Array(lights * 4).fill(-99), 4))
    cg.instanceCount = lights
    this.comets = always(new THREE.Mesh(cg, this.mat(S.cometVert, S.cometFrag, { ...LIGHT, side: THREE.DoubleSide, depthTest: false })), 8) as THREE.Mesh
    this.scene.add(this.dust, this.floor, this.pulses, this.ghosts, this.comets)
    this.composer = new EffectComposer(this.r, new THREE.WebGLRenderTarget(2, 2, { type: THREE.HalfFloatType, samples: 4 }))
    this.composer.addPass(new RenderPass(this.scene, this.cam))
    this.bloom = new UnrealBloomPass(new THREE.Vector2(256, 256), 0.35, 0.55, 0.5)
    this.composer.addPass(this.bloom)
    this.composer.addPass(new ShaderPass({ uniforms: { tDiffuse: { value: null } }, vertexShader: 'varying vec2 vUv; void main(){ vUv=uv; gl_Position=vec4(position.xy,0.,1.); }', fragmentShader: S.toneFrag }))
    this.worker.onmessage = (e) => this.grown(e.data)
    this.listen()
    this.resize()
    const loop = () => {
      this.raf = requestAnimationFrame(loop)
      this.frame()
    }
    loop()
  }

  /** Materials share one set of values; `own` holds the few that differ between two uses of a program. */
  private mat(v: string, f: string, o: any = {}, own: Record<string, number> = {}) {
    return new THREE.ShaderMaterial({ uniforms: { ...this.u, ...Object.fromEntries(Object.entries(own).map(([k, value]) => [k, { value }])) }, vertexShader: v, fragmentShader: f, ...o })
  }
  destroy() {
    cancelAnimationFrame(this.raf)
    this.off.forEach((f) => f())
    this.worker.terminate()
    this.r.dispose()
  }
  clock() {
    return (performance.now() - this.t0) / 1000
  }

  // ---- structure: what surrounds the nodes, made from the nodes ------------------------------------------------------
  private worker = new Worker(new URL('./field.worker.ts', import.meta.url), { type: 'module' })
  private job = 0
  private jobTimer = 0
  private body?: THREE.Group
  private next?: THREE.Group
  private stale = false
  private regions: Region[] = []
  private regionAt = new Map<number, Region>()
  private axisText: { p: V3; t: string; end?: boolean }[] = []

  /** Rebuilds the structure for the places nodes are heading to. Bursts of changes lead to one rebuild. */
  private rebuild(wait = 220) {
    clearTimeout(this.jobTimer)
    this.jobTimer = window.setTimeout(() => {
      this.measureRegions()
      const n = this.n, kind = this.cfg.cluster, skip = Uint8Array.from({ length: n }, (_, i) => +(this.ids[i] < 0)), pos = this.B.slice(0, n * 4)
      this.worker.postMessage({ job: ++this.job, pos, skip, res: this.cfg.low ? 52 : 76 }, [pos.buffer, skip.buffer])
      const g = kind === 'orbits' ? this.orbits() : kind === 'clouds' ? this.clouds() : kind === 'shells' ? this.bubbles() : kind === 'blocks' ? this.blocks() : kind === 'axes' && this.style === 'plot' ? this.axes() : new THREE.Group()
      if (this.style === 'hole' && !this.flat) g.add(this.hole())
      if (this.style === 'calendar') { const c = this.days(); if (c) g.add(c) }
      if (this.lines) g.add(this.strands())
      this.swap(g)
    }, wait)
  }
  private grown(d: any) {
    if (d.job !== this.job) return
    for (let i = 0; i < this.n; i++) this.A[i * 4 + 3] = d.light[i]
    this.touch(0)
  }
  /** After a new arrangement the old structure fades out first. A small change is simply replaced. */
  private swap(g: THREE.Group) {
    const job = ++this.swaps
    void this.ready(g).then(() => {
      if (job !== this.swaps) return this.drop(g)
      this.next = g
      if (!this.stale) this.settleBody()
    })
  }
  private swaps = 0
  private drop(g?: THREE.Object3D) {
    g?.traverse((o: any) => { o.geometry?.dispose(); o.material?.dispose() })
  }
  private skyMat(env: number) {
    return this.mat(S.skyVert, S.skyFrag, { blending: THREE.NoBlending, depthTest: false, depthWrite: false, defines: { ENV: env } })
  }
  /** Prepares the programs of something new while the picture goes on, so that nothing stands still when it appears. */
  private ready(o: THREE.Object3D) {
    this.r.setRenderTarget(this.skyRT) // programs differ between the screen and a texture, and everything is drawn into textures
    const p = this.r.compileAsync(o, this.cam, this.scene)
    this.r.setRenderTarget(null)
    return p
  }
  private settleBody() {
    if (!this.next) return
    this.body?.removeFromParent()
    this.drop(this.body)
    this.scene.add((this.body = this.next))
    this.next = undefined
    this.stale = false
  }
  private measureRegions() {
    const m = new Map<number, number[]>()
    for (let i = 0; i < this.n; i++) { const c = this.store.nodes[i].cluster; if (c > 0 && this.ids[i] > 0) (m.get(c) ?? m.set(c, []).get(c)!).push(i) }
    this.regions = [...m].sort((a, b) => b[1].length - a[1].length).slice(0, 48).map(([id, list]) => {
      const at = [0, 1, 2].map((k) => list.reduce((s, i) => s + this.B[i * 4 + k], 0) / list.length) as V3
      const far = list.map((i) => Math.hypot(...at.map((v, k) => this.B[i * 4 + k] - v))).sort((a, b) => a - b), q = (k: number, t: number) => list.map((i) => this.B[i * 4 + k]).sort((a, b) => a - b)[Math.floor((list.length - 1) * t)]
      // An arm of the spiral is named at its tip: its middle lies among all the others.
      const end = list.reduce((a, b) => (Math.hypot(this.B[b * 4], this.B[b * 4 + 1], this.B[b * 4 + 2]) > Math.hypot(this.B[a * 4], this.B[a * 4 + 1], this.B[a * 4 + 2]) ? b : a)) * 4, tip = this.style === 'galaxy' ? ([this.B[end], this.B[end + 1], this.B[end + 2]] as V3) : at
      const hub = list.reduce((a, b) => (this.D[b * 4] > this.D[a * 4] ? b : a))
      return { id, list, at, tip, hub, r: far[Math.floor((far.length - 1) * 0.93)], color: new THREE.Color(this.cfg.colorBy === 'cluster' ? clusterColor(id) : '#8fa6cc'), lo: [0, 1, 2].map((k) => q(k, 0.03)) as V3, hi: [0, 1, 2].map((k) => q(k, 0.97)) as V3 }
    })
    this.regionAt = new Map(this.regions.map((r) => [r.id, r]))
    this.E.fill(0)
    if (TURNING.includes(this.style)) this.regions.forEach((r) => {
      const sun = this.style === 'orrery', w = sun ? 1.1 / Math.max(0.45, Math.hypot(...r.at)) ** 1.5 : (0.7 + 0.6 * hash01(r.id)) * (r.id % 2 ? 1 : -1)
      r.list.forEach((i) => this.E.set([...(sun ? [0, 0, 0] : r.at), w], i * 4))
    })
    this.touch(4)
    // A coarse grid over the nodes, so looking one up never means visiting all of them.
    const cells = new Map<string, number[]>(), H = 0.24
    for (let i = 0; i < this.n; i++) { const k = [0, 1, 2].map((k) => Math.floor(this.B[i * 4 + k] / H)).join(); (cells.get(k) ?? cells.set(k, []).get(k)!).push(i) }
    this.cells = [...cells].map(([k, list]) => ({ p: k.split(',').map((v) => (+v + 0.5) * H) as V3, r: H * 0.9, list }))
  }
  private cells: { p: V3; r: number; list: number[] }[] = []

  private instanced(base: THREE.BufferGeometry, n: number, attrs: Record<string, [number[], number]>) {
    const g = new THREE.InstancedBufferGeometry()
    g.index = base.index
    g.setAttribute('position', base.getAttribute('position'))
    for (const k in attrs) g.setAttribute(k, new THREE.InstancedBufferAttribute(new Float32Array(attrs[k][0]), attrs[k][1]))
    g.instanceCount = n
    return g
  }
  private group(...m: THREE.Object3D[]) {
    m.forEach((x) => (x.frustumCulled = false))
    return new THREE.Group().add(...m)
  }
  private lines?: { ids: number[]; at: Float32Array }
  private strandGeo?: THREE.BufferGeometry
  /** The lines of the form: its edges and the light its files leave behind. */
  private strands() {
    const g = (this.strandGeo = new THREE.BufferGeometry()), m = this.lines!.at.length / 4, p = new Float32Array(m * 3), o = new Float32Array(m)
    g.setAttribute('position', new THREE.BufferAttribute(p, 3))
    g.setAttribute('aI', new THREE.BufferAttribute(o, 1))
    this.lay(p, o)
    const l = new THREE.LineSegments(g, this.mat(S.strandVert, S.wireFrag, LIGHT))
    l.renderOrder = 3
    l.frustumCulled = false
    return l
  }
  private lay(p: Float32Array, o: Float32Array) {
    const { ids, at } = this.lines!
    for (let i = 0, k = 0; i < at.length; i += 4, k++) {
      const of = Math.floor(at[i + 3] + 0.01), n = this.store.index.get(ids[of])
      p.set(n === undefined ? [0, 0, 0] : at.subarray(i, i + 3), k * 3) // the line of a file that is gone shrinks to nothing
      o[k] = (n ?? 0) + at[i + 3] - of
    }
  }
  /** New places for the same arrangement, at once. The structure around it follows when they stop changing. */
  reshape(ids: number[], pos: Float32Array, lines?: Float32Array, cord?: Float32Array) {
    ids.forEach((id, k) => { const i = this.store.index.get(id); if (i !== undefined) this.B.set([pos[k * 3], pos[k * 3 + 1], pos[k * 3 + 2]], i * 4) })
    this.touch(1)
    this.thread(cord)
    if (lines?.length) {
      this.lines = { ids, at: lines }
      const a = this.strandGeo?.getAttribute('position') as THREE.BufferAttribute | undefined, b = this.strandGeo?.getAttribute('aI') as THREE.BufferAttribute | undefined
      if (a && b && a.count === lines.length / 4) { this.lay(a.array as Float32Array, b.array as Float32Array); a.needsUpdate = b.needsUpdate = true }
    }
    this.rebuild()
  }
  /** How far down the spine each node sits, from 0 (in the brain) to 12. */
  private along = new Float32Array(0)
  private strand(a: number, b: number) {
    const x = Math.round((this.along[a] || 0) * 20), y = Math.round((this.along[b] || 0) * 20)
    return Math.abs(x - y) < 12 ? 0 : x * 256 + y // neighbours are joined directly
  }
  private thread(cord?: Float32Array) {
    const on = !!cord?.length, C = this.u.uCord.value as THREE.Vector3[]
    if (!on) this.u.uThread.value = 0
    this.along = new Float32Array(this.n)
    if (on) {
      C.forEach((v, k) => v.fromArray(cord!, k * 3))
      const p = new THREE.Vector3(), q = new THREE.Vector3(), line = new THREE.Line3()
      for (let i = 0; i < this.n; i++) {
        p.set(this.B[i * 4], this.B[i * 4 + 1], this.B[i * 4 + 2])
        let best = Infinity, k = 0
        for (let s = 0; s < 12; s++) { line.set(C[s], C[s + 1]); const t = line.closestPointToPointParameter(p, true), d = line.at(t, q).distanceToSquared(p); if (d < best) { best = d; k = s + t } }
        this.along[i] = k < 1 ? 0 : k
      }
    }
    const E = this.links?.geometry.getAttribute('iE'), F = this.links?.geometry.getAttribute('iF') as THREE.BufferAttribute | undefined
    if (!E || !F) return
    for (let i = 0; i < F.count; i++) F.setW(i, this.strand(E.getX(i), E.getY(i)))
    F.needsUpdate = true
  }
  /** A square for every day of the calendar, in the colours of what changed on it. Has to agree with "calendar" in shapes.rs. */
  private days() {
    const day = (i: number) => Math.floor(this.store.nodes[i].modified / 86400000), week = (d: number) => Math.floor((d + 3) / 7), all = new Map<number, number[]>(), docs = this.ids.flatMap((id, i) => (id > 0 ? [i] : []))
    if (!docs.length) return
    for (const i of docs) { const d = day(i), l = all.get(d) ?? all.set(d, [0, 0, 0, 0]).get(d)!; for (let k = 0; k < 3; k++) l[k] += this.C[i * 4 + k] / 255; l[3]++ }
    const keys = [...all.keys()], first = keys.reduce((a, b) => Math.min(a, b)), last = keys.reduce((a, b) => Math.max(a, b)), busy = [...all.values()].reduce((a, b) => Math.max(a, b[3]), 1)
    const weeks = week(last) - week(first) + 1, rows = Math.max(1, Math.round(Math.sqrt(weeks / 15))), cols = Math.max(8, Math.floor((weeks + rows - 1) / rows)), cell = Math.min(3.7 / cols, 2.3 / (rows * 8 - 1)) * (this.cfg.v.spread ?? 1)
    const at = (d: number) => { const n = rows * cols - 1 - (week(last) - week(d)); return [(n % cols) - cols / 2, ((d + 3) % 7) + Math.floor(n / cols) * 8 - (rows * 8 - 1) / 2] }
    const e = at(last), i = docs.find((i) => day(i) === last)!, y = this.flat ? -this.B[i * 4 + 1] : this.B[i * 4 + 2]
    if (this.B[i * 4] / cell < e[0] - 0.1 || this.B[i * 4] / cell > e[0] + 1.1 || y / cell < e[1] - 0.1 || y / cell > e[1] + 1.1) return // bent into another shape
    const P: number[] = [], L: number[] = [], box = (u: number, v: number, a: number, b: number, c: number[]) => {
      const p = (x: number, y: number) => (this.flat ? [(u + x) * cell, -(v + y) * cell, 0] : [(u + x) * cell, -0.004, (v + y) * cell])
      P.push(...p(a, a), ...p(b, a), ...p(a, b), ...p(b, a), ...p(b, b), ...p(a, b))
      for (let k = 0; k < 6; k++) L.push(...c)
    }
    const calm = new THREE.Color(this.cfg.accent).toArray()
    for (let d = last - ((last + 3) % 7) - (weeks - 1) * 7; d <= last; d++) {
      const [u, v] = at(d), l = all.get(d)
      box(u, v, 0.05, 0.95, [...calm, 0.045])
      if (l) box(u, v, 0.05, 0.95, [...l.slice(0, 3).map((x) => x / l[3]), 0.10 + 0.34 * Math.sqrt(l[3] / busy)])
    }
    return this.sheet(P, L)
  }
  private sheet(p: number[], l: number[]) {
    const g = new THREE.BufferGeometry()
    g.setAttribute('position', new THREE.Float32BufferAttribute(p, 3))
    g.setAttribute('aL', new THREE.Float32BufferAttribute(l, 4))
    const m = new THREE.Mesh(g, this.mat(S.wireVert, S.wireFrag, { ...LIGHT, side: THREE.DoubleSide }))
    m.renderOrder = 2
    return this.group(m)
  }
  /** The path of every document that circles the sun, brightest just behind it. */
  private orbits() {
    const p: number[] = [], c: number[] = []
    for (let i = 0; i < this.n; i++) {
      const P = new THREE.Vector3(this.B[i * 4], this.B[i * 4 + 1], this.B[i * 4 + 2]), r = P.length()
      if (this.style !== 'core' || this.ids[i] < 0 || r < 1.32) continue
      const h = this.ids[i], n = this.flat ? new THREE.Vector3(0, 0, 1) : P.clone().cross(new THREE.Vector3(hash01(h) - 0.5, 1.6, hash01(h * 7) - 0.5)).cross(P).normalize(), T = n.cross(P), at = (a: number) => [0, 1, 2].map((k) => P.getComponent(k) * Math.cos(a) + T.getComponent(k) * Math.sin(a))
      const col = [0, 1, 2].map((k) => this.C[i * 4 + k] / 255), S = 120
      for (let k = 0; k < S; k++) for (const s of [k, k + 1]) { const f = s / S; p.push(...at(f * Math.PI * 2)); c.push(...col, 0.05 + 0.95 * Math.max(0, 1 - f * 3.2) ** 2) }
    }
    return this.wires(p, c)
  }
  /** The disc of the black hole, lit by its files: each brightens its own ring and leaves a trail behind it. */
  private hole() {
    const N = 512, sum = new Float32Array(N * 40), e = new THREE.Vector3(0, 0, 1).cross(AXIS).negate().normalize(), f = AXIS.clone().cross(e), p = new THREE.Vector3(), big = 0.56 * (this.cfg.v.spread ?? 1)
    for (let i = 0; i < this.n; i++) {
      if (this.ids[i] < 0) continue
      p.set(this.B[i * 4], this.B[i * 4 + 1], this.B[i * 4 + 2])
      const k = Math.floor(p.clone().addScaledVector(AXIS, -p.dot(AXIS)).length() / big / 0.07 + 0.5) - 15, a = Math.floor(((Math.atan2(p.dot(f), p.dot(e)) / TAU + 1) % 1) * N)
      if (k < 0 || k > 39) continue
      for (let b = -2; b < 150; b++) sum[k * N + ((a - b + N) % N)] += b < 0 ? 0.4 : Math.exp(-b / 42)
    }
    const gas = new THREE.DataTexture(Uint8Array.from(sum, (v) => 255 * (1 - Math.exp(-v * 0.34))), N, 40, THREE.RedFormat)
    gas.wrapS = THREE.RepeatWrapping; gas.minFilter = gas.magFilter = THREE.LinearFilter; gas.needsUpdate = true
    const hot = new THREE.Color(this.cfg.accent), cool = hot.clone().multiply(hot).multiplyScalar(0.75)
    const m = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), this.mat(S.holeVert, S.holeFrag, { ...LIGHT, depthTest: false }, { uSize0: 0.56 * (this.cfg.v.spread ?? 1), uSteps: this.cfg.low ? 56 : 110, uTintOwn: ['blaze', 'whitegold', 'rainbow'].includes(this.cfg.palette[0]) ? 0.12 : this.cfg.palette[0] === 'mono' ? 1 : 0.8, uHot: hot as any, uCool: cool as any, uGas: gas as any }))
    m.material.addEventListener('dispose', () => gas.dispose())
    m.frustumCulled = false
    m.renderOrder = -1
    return m
  }
  /** Gas around each cluster, thickest where its documents are. */
  private clouds(k0 = 0.1) {
    const s: number[] = [], c: number[] = [], r: number[] = []
    for (const g of this.regions.slice(0, 32)) {
      const n = Math.min(this.cfg.low ? 7 : 16, 4 + Math.ceil(Math.sqrt(g.list.length)))
      for (let k = 0; k < n; k++) {
        const i = g.list[Math.floor(hash01(g.id * 97 + k) * g.list.length)] * 4, near = k ? 0.75 : 0
        s.push(...g.at.map((v, x) => v + (this.B[i + x] - v) * near), Math.max(0.09, g.r) * (k ? 0.62 + 0.6 * hash01(g.id * 31 + k) : 1.5))
        c.push(g.color.r, g.color.g, g.color.b, (k ? 0.30 : 0.34) * k0 * (this.flat ? 0.6 : 1))
        r.push(hash01(g.id + k * 13) * 6.283, hash01(g.id * 5 + k * 17))
      }
    }
    const m = new THREE.Mesh(this.instanced(new THREE.PlaneGeometry(2, 2), s.length / 4, { iS: [s, 4], iC: [c, 4], iR: [r, 2] }), this.mat(S.cloudVert, S.cloudFrag, LIGHT))
    m.renderOrder = 1
    return this.group(m)
  }
  private bubbles() {
    const list = this.regions.filter((g) => g.list.length > 1).slice(0, 40), s = list.flatMap((g) => [...g.at, g.r * 1.12 + 0.04]), c = list.flatMap((g) => g.color.toArray())
    const g = this.instanced(new THREE.IcosahedronGeometry(1, 9), list.length, { iS: [s, 4], iC: [c, 3] })
    return this.group(...([[THREE.BackSide, 1], [THREE.FrontSide, 6]] as const).map(([side, order]) => { const m = new THREE.Mesh(g, this.mat(S.bubbleVert, S.bubbleFrag, { ...LIGHT, side })); m.renderOrder = order; return m }))
  }
  private wires(p: number[], c: number[]) {
    const g = new THREE.BufferGeometry()
    g.setAttribute('position', new THREE.Float32BufferAttribute(p, 3))
    g.setAttribute('aL', new THREE.Float32BufferAttribute(c, 4))
    const m = new THREE.LineSegments(g, this.mat(S.wireVert, S.wireFrag, LIGHT))
    m.renderOrder = 3
    return this.group(m)
  }
  private blocks() {
    const p: number[] = [], c: number[] = []
    for (const g of this.regions.filter((g) => g.list.length > 2)) {
      const lo = g.lo.map((v) => v - 0.035), hi = g.hi.map((v) => v + 0.035), at = (i: number) => [0, 1, 2].map((k) => ((i >> k) & 1 ? hi : lo)[k])
      // Only the corners are drawn, so the documents inside stay easy to read.
      for (let i = 0; i < 8; i++) for (let k = 0; k < 3; k++) { const a = at(i), b = [...a], o = at(i ^ (1 << k)); b[k] += (o[k] - a[k]) * 0.22; p.push(...a, ...b); c.push(...g.color.toArray(), 0.8, ...g.color.toArray(), 0.15) }
    }
    return this.wires(p, c)
  }
  /** Scales of the plot: time, connections, subject. */
  private axes() {
    const a = axesOf(this.store), p: number[] = [], c: number[] = [], back = this.flat ? 0 : -1.2, front = this.flat ? 0 : 1.2, low = -1.02
    const line = (q: V3, r: V3, k: number) => { p.push(...q, ...r); c.push(0.68, 0.71, 0.76, k, 0.68, 0.71, 0.76, k) }
    this.axisText = []
    const days = (a.to - a.from) / 86400000, d = new Date(a.from), step = days > 1500 ? 12 : days > 500 ? 6 : days > 150 ? 2 : days > 45 ? 1 : 0
    if (step) { d.setDate(1); d.setHours(0, 0, 0, 0); d.setMonth(Math.ceil((d.getMonth() + 1) / step) * step) } else d.setHours(24, 0, 0, 0)
    for (let i = 0; i < 40 && +d <= a.to; i++) {
      const x = X(a, +d)
      line([x, low, front], [x, low, back], 0.22); line([x, low, back], [x, 1.0, back], 0.10)
      this.axisText.push({ p: [x, low - 0.07, front], t: d.toLocaleDateString(locale, step >= 12 ? { year: 'numeric' } : step ? { month: 'short', year: '2-digit' } : { day: 'numeric', month: 'short' }) })
      step ? d.setMonth(d.getMonth() + step) : d.setDate(d.getDate() + Math.max(1, Math.round(days / 8)))
    }
    for (const n of a.most > a.least * 12 + 12 ? [0, 1, 3, 10, 30, 100, 300, 1000, 3000] : [0, 1, 2, 3, 5, 7, 10, 15, 20, 30, 40, 60, 80, 120, 200, 400, 800]) if (n >= a.least && n <= a.most) {
      const y = Y(a, n)
      line([-1.55, y, back], [1.55, y, back], 0.16); line([-1.55, y, front], [-1.55, y, back], 0.10)
      this.axisText.push({ p: [-1.62, y, front], t: n === 0 ? 'no connections' : String(n), end: true })
    }
    if (!this.flat) a.lanes.forEach((id) => { const z = Z(a, id); line([-1.55, low, z], [1.55, low, z], 0.10); this.axisText.push({ p: [1.62, low, z], t: clip(this.store.clusterOf.get(id)?.label ?? '', 24) }) })
    line([-1.55, low, front], [1.55, low, front], 0.6); line([-1.55, low, front], [-1.55, 1.0, front], 0.45)
    this.axisText.push({ p: [0, low - 0.17, front], t: 'Last change' }, { p: [-1.55, 1.08, front], t: 'Connections' })
    return this.wires(p, c)
  }

  // ---- data ----------------------------------------------------------------------------------------------
  private grow(n: number) {
    if (n <= this.cap) return
    this.w = Math.max(16, 2 ** Math.ceil(Math.log2(Math.sqrt(n * 1.25))))
    this.cap = this.w * this.w
    const f = (o: Float32Array) => { const x = new Float32Array(this.cap * 4); x.set(o); return x }
    this.A = f(this.A); this.B = f(this.B); this.D = f(this.D); this.E = f(this.E)
    const c = new Uint8Array(this.cap * 4); c.set(this.C); this.C = c
    const w = new Uint8Array(this.cap); w.set(this.want); this.want = w
    this.tex.forEach((t) => t.dispose())
    const t = (d: any, ty: THREE.TextureDataType) => { const x = new THREE.DataTexture(d, this.w, this.w, THREE.RGBAFormat, ty); x.needsUpdate = true; return x }
    this.tex = [t(this.A, THREE.FloatType), t(this.B, THREE.FloatType), t(this.C, THREE.UnsignedByteType), t(this.D, THREE.FloatType), t(this.E, THREE.FloatType)]
    ;['uA', 'uB', 'uC', 'uD', 'uE'].forEach((k, i) => (this.u[k].value = this.tex[i]))
  }
  private touch(...k: number[]) {
    k.forEach((i) => this.tex[i] && (this.tex[i].needsUpdate = true))
  }

  /** Takes the graph as it is now. Known nodes keep their place on screen; new ones start where they belong and appear. */
  sync(fresh: Set<number>, newEdges: GEdge[]) {
    const old = new Map(this.ids.map((id, i) => [id, i])), first = !this.n
    this.settle()
    const nodes = this.store.nodes, n = nodes.length, now = this.clock()
    const pos = this.B.slice(0, this.n * 4), born = this.D.slice(0, this.n * 4), want = this.want.slice(0, this.n), light = this.A.slice(0, this.n * 4), color = this.C.slice(0, this.n * 4)
    const selId = this.sel >= 0 ? this.ids[this.sel] : 0
    // What was deleted leaves a brief trace where it was.
    const gone = this.ids.filter((id) => !this.store.index.has(id)).slice(0, 200)
    if (gone.length && !this.cfg.still) for (const id of gone) this.ghost(old.get(id)! * 4, pos, color)
    this.grow(n)
    this.n = n
    this.ids = nodes.map((x) => x.id)
    for (let i = 0; i < n; i++) {
      const x = nodes[i], o = old.get(x.id)
      if (o !== undefined) {
        this.B.set(pos.subarray(o * 4, o * 4 + 4), i * 4)
        this.D[i * 4 + 1] = born[o * 4 + 1]
        this.D[i * 4 + 3] = born[o * 4 + 3]
        this.want[i] = want[o]
      } else {
        const p = this.birthplace(x.id, old, pos)
        this.B.set([...p, hash01(x.id)], i * 4)
        const appear = fresh.has(x.id) || first
        this.D[i * 4 + 1] = appear && !this.cfg.still ? now + hash01(x.id * 7) * Math.min(1.6, (first ? 80 : fresh.size) * 0.02) : -9
        this.D[i * 4 + 3] = fresh.has(x.id) && fresh.size < 4000 ? now + 2.4 : -9
        this.want[i] = 255
      }
      this.D[i * 4 + 2] = Math.min(x.created || x.modified, x.modified || x.created) / 1000
      this.A.set(this.B.subarray(i * 4, i * 4 + 3), i * 4)
      this.A[i * 4 + 3] = o === undefined ? 0.8 : light[o * 4 + 3]
    }
    this.u.uMorph.value = 1
    this.sel = selId ? (this.store.index.get(selId) ?? -1) : -1
    this.u.uSel.value = this.sel < 0 ? -9 : this.sel
    this.hoverIdx = -1
    this.u.uHover.value = -9
    this.sizes()
    this.paint()
    if (!this.nodes || (this.nodes.geometry.getAttribute('aI') as THREE.BufferAttribute).count < n) {
      for (const o of [this.nodes, this.halos, this.mirror]) o?.removeFromParent()
      this.nodes?.geometry.dispose()
      const g = new THREE.BufferGeometry(), m = Math.ceil(n * 1.3) + 64
      g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(m * 3), 3))
      g.setAttribute('aI', new THREE.BufferAttribute(Float32Array.from({ length: m }, (_, i) => i), 1))
      const solid = { blending: THREE.CustomBlending, blendSrc: THREE.SrcAlphaFactor, blendDst: THREE.OneMinusSrcAlphaFactor, transparent: true, depthWrite: true }
      this.mirror = new THREE.Points(g, this.mat(S.nodeVert, S.nodeFrag, { ...solid, depthWrite: false }, { uMirror: 0.5 }))
      this.nodes = new THREE.Points(g, this.mat(S.nodeVert, S.nodeFrag, solid))
      this.halos = new THREE.Points(g, this.mat(S.haloVert, S.haloFrag, LIGHT))
      ;[this.mirror, this.nodes, this.halos].forEach((o, i) => { o.frustumCulled = false; o.renderOrder = [-3, 2, 5][i]; this.scene.add(o) })
    }
    this.nodes.geometry.setDrawRange(0, n)
    this.crowd()
    this.linksFor(newEdges)
    this.touch(0, 1, 3)
    this.rebuild()
  }
  private ghost(o: number, pos: Float32Array, color: Uint8Array) {
    const P = this.ghosts.geometry.getAttribute('position') as THREE.BufferAttribute, G = this.ghosts.geometry.getAttribute('iG') as THREE.BufferAttribute, s = this.ghostAt++ % P.count
    P.setXYZ(s, pos[o], pos[o + 1], pos[o + 2])
    G.setXYZW(s, color[o] / 255, color[o + 1] / 255, color[o + 2] / 255, this.clock())
    P.needsUpdate = G.needsUpdate = true
  }
  private birthplace(id: number, old: Map<number, number>, pos: Float32Array): V3 {
    const p = [0, 0, 0]; let w = 0
    for (const e of this.store.edgesOf(id).slice(0, 10)) {
      const o = old.get(e.a === id ? e.b : e.a)
      if (o !== undefined) { p[0] += pos[o * 4]; p[1] += pos[o * 4 + 1]; p[2] += pos[o * 4 + 2]; w++ }
    }
    const j = (s: number) => (hash01(id * 13 + s) - 0.5) * 0.12
    return w ? [p[0] / w + j(1), p[1] / w + j(2), this.flat ? 0 : p[2] / w + j(3)] : [j(4) * 4, j(5) * 4, this.flat ? 0 : j(6) * 4]
  }
  /** Few files are drawn large and many small, so a form is as bright with a hundred as with ten thousand. */
  private crowd() {
    const n = this.store.nodes.reduce((s, x) => s + +(x.id > 0), 0)
    this.u.uCrowd.value = this.u.uMat.value === MATERIAL.indexOf('light') ? Math.max(0.8, Math.min(3.4, (9000 / Math.max(60, n)) ** 0.36)) : Math.max(0.42, Math.min(1.25, (900 / Math.max(120, n)) ** 0.24))
  }
  /** Size says how important or how active a document is. */
  private sizes() {
    const by = this.cfg.sizeBy ?? 'links', now = Date.now()
    this.store.nodes.forEach((x, i) => {
      const deg = Math.max(0, x.degree), days = Math.max(0, now - x.modified) / 86400000
      const k = by === 'activity' ? 0.021 * Math.exp(-days / 21) : by === 'size' ? Math.min(0.021, Math.log1p(x.size / 1500) * 0.004) : by === 'same' ? 0.006 : Math.min(0.021, Math.sqrt(deg) * 0.0032)
      const r = x.id < 0 ? 0.013 + Math.min(0.018, deg * 0.0003) : 0.0125 + k + (x.flags & 1 ? 0.005 : 0)
      this.D[i * 4] = x.flags & 6 ? -r : r
    })
    // In these styles the best connected document is the sun in the middle.
    if (['core', 'galaxy', 'nova'].includes(this.style)) { let sun = -1; this.store.nodes.forEach((x, i) => { if (x.id > 0 && (sun < 0 || x.degree > this.store.nodes[sun].degree)) sun = i }); if (sun >= 0) this.D[sun * 4] = 0.2 }
    this.touch(3)
  }
  private linksFor(fresh: GEdge[]) {
    const show = this.cfg.show ?? {}, idx = this.store.index, nodes = this.store.nodes
    let list = this.store.edges.filter((e) => show[EDGES[e.kind]] !== false && (this.cfg.folders !== false || (e.a > 0 && e.b > 0)))
    // Most telling first, so drawing fewer (far away, or on a slow GPU) drops the least important.
    list.sort((a, b) => PRIORITY[b.kind] + b.w - PRIORITY[a.kind] - a.w)
    list = list.slice(0, Math.min(this.cfg.maxEdges ?? 60000, Math.ceil(list.length * Math.min(1, this.cfg.density ?? 1))))
    // Recently active: both ends changed lately, but never more than the newest part of the vault.
    const times = nodes.filter((x) => x.id > 0).map((x) => x.modified).sort((a, b) => a - b), since = Math.max(Date.now() - (this.cfg.recentDays ?? 3) * 86400000, times[Math.floor(times.length * 0.85)] ?? 0)
    const family = (e: GEdge) => {
      const a = nodes[idx.get(e.a)!], b = nodes[idx.get(e.b)!]
      if (show.problem !== false && ((a?.flags | b?.flags) & 2)) return 5
      return show.active !== false && e.a > 0 && e.b > 0 && a?.modified > since && b?.modified > since ? 4 : FAMILY_OF[e.kind]
    }
    const stubs = show.problem === false ? [] : nodes.filter((x) => x.flags & 4)
    const set = new Set(fresh.map((e) => `${e.a},${e.b},${e.kind}`)), now = this.clock()
    const n = list.length + stubs.length, E = new Float32Array(n * 4), F = new Float32Array(n * 4), count = [0, 0, 0, 0, 0, stubs.length]
    stubs.forEach((x, i) => { const k = idx.get(x.id)!; E.set([k, k, 1, 1], i * 4); F.set([-9, hash01(x.id * 3), 5, 0], i * 4) })
    list.forEach((e, j) => {
      const i = j + stubs.length, f = family(e)
      count[f]++
      E.set([idx.get(e.a) ?? 0, idx.get(e.b) ?? 0, e.kind, e.w], i * 4)
      F.set([set.size && !this.cfg.still && set.has(`${e.a},${e.b},${e.kind}`) ? now + 0.4 + hash01(i) * Math.min(2.5, set.size * 0.03) : -9, hash01(e.a * 31 + e.b), f, this.strand(E[i * 4], E[i * 4 + 1])], i * 4)
    })
    this.families = count
    this.links?.removeFromParent()
    this.links?.geometry.dispose()
    const g = new THREE.InstancedBufferGeometry(), seg = this.cfg.link === 4 ? 6 : n > 40000 ? 6 : n > 15000 ? 9 : 15, t: number[] = [], I: number[] = []
    for (let i = 0; i <= seg; i++) { t.push(i / seg, -1, i / seg, 1); if (i < seg) I.push(i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 1, i * 2 + 3, i * 2 + 2) }
    g.setIndex(I)
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array((t.length / 2) * 3), 3))
    g.setAttribute('aT', new THREE.Float32BufferAttribute(t, 2))
    g.setAttribute('iE', new THREE.InstancedBufferAttribute(E, 4))
    g.setAttribute('iF', new THREE.InstancedBufferAttribute(F, 4))
    g.instanceCount = n
    this.linkCount = n
    this.links = new THREE.Mesh(g, this.mat(S.edgeVert, S.edgeFrag, { ...LIGHT, side: THREE.DoubleSide }))
    this.links.frustumCulled = false
    this.links.renderOrder = 4
    this.scene.add(this.links)
  }
  /** How many links of each family are drawn, in the order of FAMILY. */
  families: number[] = []
  /** Brings one family of links forward, such as while the pointer rests on it in the legend. */
  highlight(f: number) {
    this.u.uFamOn.value = f
  }

  /** Node colours from the chosen rule. */
  paint(colors?: Map<number, string>) {
    if (colors) this.groupColors = colors
    const by = this.cfg.colorBy ?? 'cluster', kc = this.cfg.kindColors ?? {}, c = new THREE.Color(), cache = new Map<string, number[]>()
    const get = (h: string) => { let v = cache.get(h); if (!v) { c.set(h); cache.set(h, (v = [c.r * 255, c.g * 255, c.b * 255])) } return v }
    const nodes = this.store.nodes
    let lo = Infinity, hi = 0, deg = 1
    if (by === 'age') nodes.forEach((x) => { if (x.modified > 0) { lo = Math.min(lo, x.modified); hi = Math.max(hi, x.modified) } })
    if (by === 'density') deg = nodes.reduce((a, x) => (x.id > 0 ? Math.max(a, x.degree) : a), 1)
    const ramp = (t: number) => `hsl(${230 - 205 * t} ${55 + 35 * t}% ${46 + 22 * t}%)`
    nodes.forEach((x, i) => {
      const h = x.color ?? (by === 'kind' ? kc[KINDS[x.kind]] : by === 'group' ? this.groupColors.get(x.id) ?? '#5a657c' : by === 'age' ? ramp(Math.round(((x.modified - lo) / Math.max(1, hi - lo)) ** 2 * 24) / 24) : by === 'density' ? ramp(Math.round(Math.sqrt(Math.max(0, x.degree) / deg) * 24) / 24) : clusterColor(x.cluster))
      this.C.set(get(h || '#93a0b8'), i * 4)
      this.C[i * 4 + 3] = this.want[i]
    })
    // A document that connects to other subjects leans towards their colours, so the borders between subjects blend.
    if (by === 'cluster') {
      const hue = new Map<number, [number, number, number]>(), X = new Float32Array(nodes.length), Y = X.slice(), W = X.slice()
      const of = (k: number) => { let v = hue.get(k); if (!v) { const o = c.set(clusterColor(k)).getHSL({ h: 0, s: 0, l: 0 }); hue.set(k, (v = [o.h * Math.PI * 2, o.s, o.l])) } return v }
      for (const e of this.store.edges) {
        if (!e.kind) continue
        const p = this.store.index.get(e.a), q = this.store.index.get(e.b)
        if (p === undefined || q === undefined) continue
        for (const [m, o] of [[p, q], [q, p]]) if (nodes[o].cluster > 0) { const v = of(nodes[o].cluster)[0]; X[m] += Math.cos(v); Y[m] += Math.sin(v); W[m]++ }
      }
      nodes.forEach((x, i) => {
        if (x.color || x.cluster <= 0 || !W[i]) return
        const [v, sat, l] = of(x.cluster), w = W[i] * 0.9 + 0.5
        c.setHSL((Math.atan2(Y[i] + Math.sin(v) * w, X[i] + Math.cos(v) * w) / (Math.PI * 2) + 1) % 1, sat, l)
        this.C.set([c.r * 255, c.g * 255, c.b * 255], i * 4)
      })
    }
    this.touch(2)
  }
  private groupColors = new Map<number, string>()

  /** Brings a set forward and lets the rest recede. null shows everything equally. */
  private dimmed = false
  emphasize(ids: Set<number> | null, dim = 0.12) {
    const d = Math.round(dim * 255)
    this.dimmed = !!ids
    for (let i = 0; i < this.n; i++) this.want[i] = !ids || ids.has(this.ids[i]) ? 255 : d
    this.dimming = true
  }
  select(id: number) {
    this.sel = this.store.index.get(id) ?? -1
    this.u.uSel.value = this.sel < 0 ? -9 : this.sel
  }

  // ---- arrangement ---------------------------------------------------------------------------------------
  /** Freezes a running morph where it is, so the next one starts from what is on screen. */
  private settle() {
    if (!this.morphing) return
    for (let i = 0; i < this.n; i++) { const p = this.now(i); this.A.set(p, i * 4); this.B.set(p, i * 4) }
    this.morphing = false
    this.u.uTurn.value = 0 // it is part of the places now
  }
  /** Where a node is drawn at this moment (without the slight drift). */
  now(i: number): V3 {
    const o = i * 4
    if (!this.morphing) return this.orbit([this.B[o], this.B[o + 1], this.B[o + 2]], i)
    let t = Math.min(1, Math.max(0, this.u.uMorph.value * 1.6 - (this.B[o + 3] * 0.4 + Math.min(1, Math.hypot(this.B[o], this.B[o + 1], this.B[o + 2]) * 0.55) * 0.6) * 0.6))
    t = t * t * t * (t * (t * 6 - 15) + 10)
    const p = [0, 1, 2].map((k) => this.A[o + k] + (this.B[o + k] - this.A[o + k]) * t) as V3, w = Math.sin(t * Math.PI) * (0.5 + 0.9 * this.B[o + 3]), c = Math.cos(w), s = Math.sin(w), z = this.flat ? 1 : 2, x = p[0]
    p[0] = c * x - s * p[z]; p[z] = s * x + c * p[z] // the same curve as in the shaders
    return this.orbit(p, i)
  }
  /** The same as orbit() in the shaders. */
  private orbit(p: V3, i: number): V3 {
    const w = this.u.uOrbit.value, h = this.u.uHole.value, turn = this.u.uTurn.value
    if (turn) {
      const E = this.E, x = E[i * 4], y = E[i * 4 + 1], z = E[i * 4 + 2], a = turn * E[i * 4 + 3], c = Math.cos(a), n = Math.sin(a), X = p[0] - x, k = this.flat ? 1 : 2, K = p[k] - (this.flat ? y : z)
      p[0] = x + c * X + n * K; p[k] = (this.flat ? y : z) - n * X + c * K
    }
    p = this.alive(p)
    if (!w || h <= 0) return p
    const { x, y, z } = AXIS, d = p[0] * x + p[1] * y + p[2] * z, r = Math.hypot(p[0] - d * x, p[1] - d * y, p[2] - d * z)
    return rotate(p, x, y, z, w * (0.07 * Math.max(6, Math.floor(r / h / 0.07 + 0.5))) ** -1.5)
  }
  /** The same as live() in the shaders. */
  private alive(p: V3): V3 {
    const m = this.u.uLive.value, T = this.u.uLiveT.value
    if (!m || !T) return p
    const k = Math.min(1, T * 0.25), r = Math.hypot(p[0], p[2]), about = (x: number, y: number, z: number, a: number) => rotate(p, x, y, z, a)
    const times = (s: number): V3 => [p[0] * s, p[1] * s, p[2] * s]
    if (m === 1) return about(0, 1, 0, 0.07 * T + (k * 0.34 * Math.sin(T * 0.24)) / (r + 0.45))
    if (m === 2) return about(0, 1, 0, 0.55 * T)
    if (m === 3) { const s = 1 + k * 0.075 * Math.sin(T * 1.15 - p[1] * 1.3), t = Math.min(1, Math.max(0, (0.3 - p[1]) / 1.5)); return [p[0] * s + k * 0.05 * Math.sin(T * 0.7 + p[1] * 2.4) * t * t * (3 - 2 * t), p[1] + k * 0.045 * Math.sin(T * 1.15), p[2] * s] }
    if (m === 4) { const b = (T * 0.85) % 1; return times(1 + k * 0.045 * (Math.exp(-(((b - 0.12) * 16) ** 2)) + 0.6 * Math.exp(-(((b - 0.34) * 13) ** 2)))) }
    if (m === 5) return [p[0], p[1], p[2] + k * 0.34 * Math.abs(p[0]) * Math.sin(T * 1.7)]
    if (m === 6) return [p[0], p[1] + k * 0.06 * Math.sin(r * 7 - T * 2) * Math.exp(-r * 0.7), p[2]]
    if (m === 7) return about(0, 0.9206, 0.3903, 0.34 * T * Math.max(0.64, Math.hypot(...p)) ** -1.5)
    if (m === 8) return about(1, 0, 0, 0.22 * T)
    return times(1 + k * 0.028 * Math.sin(T * 0.8 - Math.hypot(...p) * 1.6))
  }
  arrange(ids: number[], pos: Float32Array, style: string, flat: boolean, quick = false, lines?: Float32Array, cord?: Float32Array) {
    this.lines = lines?.length ? { ids, at: lines } : undefined
    const cur: V3[] = Array.from({ length: this.n }, (_, i) => this.now(i))
    cur.forEach((p, i) => this.A.set(p, i * 4))
    ids.forEach((id, k) => {
      const i = this.store.index.get(id)
      if (i !== undefined) this.B.set([pos[k * 3], pos[k * 3 + 1], pos[k * 3 + 2]], i * 4)
    })
    this.thread(cord)
    this.u.uTurn.value = this.u.uLiveT.value = 0
    this.u.uLive.value = flat ? 0 : (ALIVE[style] ?? 0)
    if (style !== 'hole' || flat) this.u.uHole.value = this.u.uOrbit.value = 0
    const now = !!(quick || this.cfg.still), other = flat !== this.flat || !this.placed, turned = other || style !== this.style
    if (flat !== this.flat) this.kept[String(this.flat)] = { style: this.style, g: this.g }
    this.style = style
    this.flat = flat
    this.placed = this.n > 0
    this.u.uFlat.value = +flat
    this.u.uDrawn.value = +['portal', 'sunrise', 'calendar', 'spiral', 'plot'].includes(style)
    this.u.uBody.value = +(style === 'brain' && !flat)
    this.u.uFar.value = ({ brain: 1.9, burst: 3, core: 2.4, galaxy: 7, galaxies: 4, cosmos: 2.5, ridge: 9, helix: 9, blocks: 9, sunburst: 9, multiverse: this.flat ? 5 : 1.1, funnel: 1.1, bloom: 6, weave: 0, nova: 5 } as Record<string, number>)[style] ?? (PLAIN.includes(style) ? 0 : 7)
    this.arch()
    this.u.uBeam.value = style === 'burst' ? 5 : PLAIN.includes(style) ? 1 : 0 // no folder lines through a form
    if (style !== this.sunAt) { this.sunAt = style; this.sizes() }
    this.u.uMorph.value = now ? 1 : 0
    this.morphing = !now
    this.touch(0, 1)
    const kept = this.kept[String(flat)]
    if (turned) other && kept?.style === style ? this.go(kept.g) : this.home()
    this.stale = turned && !now
    if (turned) this.u.uGrow.value = 0
    this.rebuild(turned ? 0 : 220)
  }
  private arch() {
    const { v, link } = this.cfg
    this.u.uCurve.value = this.style === 'weave' ? 4 : this.style === 'funnel' && !this.flat ? 3 : link === 2 ? v.curve * 0.5 : v.curve
  }
  private sunAt = ''
  private placed = false
  positions() {
    return this.ids.map((id, i) => [id, +this.B[i * 4].toFixed(4), +this.B[i * 4 + 1].toFixed(4), +this.B[i * 4 + 2].toFixed(4)])
  }

  // ---- camera --------------------------------------------------------------------------------------------
  private inset = { l: 0, t: 0, r: 0, b: 0 }
  private shift = { x: 0, y: 0 }
  /** Space covered by panels, so "centre" means the centre of what is visible. */
  insets(l: number, t: number, r: number, b: number) {
    const before = this.fit(1, 1)
    this.inset = { l, t, r, b }
    // Whatever was in view stays in view, larger or smaller.
    if (this.placed) this.g = { ...this.g, dist: Math.min(14, (this.g.dist * this.fit(1, 1)) / before) }
  }
  /** Distance at which something this wide and high fits between the open panels. */
  private fit(w: number, h: number) {
    const H = this.canvas.clientHeight || 1, W = this.canvas.clientWidth || 1, vh = Math.max(120, H - this.inset.t - this.inset.b), vw = Math.max(160, W - this.inset.l - this.inset.r), k = Math.tan((this.cam.fov * Math.PI) / 360)
    return Math.max((h * H) / vh, (w * H) / vw) / k
  }
  /** The middle and the extent of the nodes, without the few outermost. */
  private extent(list?: number[]) {
    const n = list?.length ?? this.n
    if (!n) return { c: [0, 0, 0] as V3, s: [0.6, 0.6, 0.6] as V3 }
    const q = [0, 1, 2].map((k) => { const v = Float32Array.from({ length: n }, (_, i) => this.B[(list ? list[i] : i) * 4 + k]).sort(); return [v[Math.floor((n - 1) * 0.01)], v[Math.ceil((n - 1) * 0.99)]] })
    return { c: q.map((v) => (v[0] + v[1]) / 2) as V3, s: q.map((v) => (v[1] - v[0]) / 2) as V3 }
  }
  private go(v: Partial<View>) {
    this.g = { ...this.g, ...v }
    // Shortest way round, so returning never spins the brain several times.
    const turn = Math.PI * 2
    this.g.az = this.az + ((((this.g.az - this.az + Math.PI) % turn) + turn) % turn) - Math.PI
    this.flyT = 1
  }
  home() {
    const { c, s } = this.extent(), m = modeOf(this.cfg.v)
    if (this.style === 'weave') { const low = c[1] - s[1], k = this.cfg.v.spread ?? 1; s[1] = (0.95 * k - low) / 2; c[1] = low + s[1]; if (!this.flat) s[2] = 0.9 * k } // the arches reach far above their files
    const [x, y, z] = s.map((v) => v + 0.09)
    if (this.flat) return this.go({ tx: c[0], ty: c[1], tz: 0, az: 0, el: 0, dist: Math.max(0.9, this.fit(x, y) * 1.12) })
    const el = this.style === 'plot' ? 0.24 : this.style === 'brain' ? 0.12 : this.style === 'multiverse' ? Math.max(0.42, Math.min(0.8, m.tilt)) : m.tilt, az = this.style === 'plot' ? 0.42 : this.style === 'matrix' ? 0.62 : m.az !== undefined && m.arrange === this.style ? m.az : -2.85
    const round = Math.hypot(x, z) * (PLAIN.includes(this.style) ? (this.style === 'plot' ? 0.92 : 0.86) : 1), high = y * Math.cos(el) + Math.hypot(x, z) * Math.sin(el) * 0.8
    this.go({ tx: c[0], ty: c[1], tz: c[2], az, el, dist: Math.max(0.9, this.fit(round, high) * (this.style === 'brain' ? 1 : this.style === 'helix' ? 1.22 : this.style === 'portal' ? 0.84 : this.style === 'multiverse' ? 0.86 : this.style === 'hole' ? 0.84 : this.style === 'funnel' ? 0.66 : ['calendar', 'spiral', 'weave', 'blocks'].includes(this.style) ? 0.84 : this.style === 'sunrise' ? 0.98 : 1.08) + Math.min(x, z) * (this.style === 'brain' ? 0.35 : 0.55)) })
  }
  fly(id: number, near = 1) {
    const i = this.store.index.get(id)
    if (i === undefined) return
    const p = [this.B[i * 4], this.B[i * 4 + 1], this.B[i * 4 + 2]], v: Partial<View> = { tx: p[0], ty: p[1], tz: p[2], dist: Math.min(this.g.dist, 1.25 * near) }
    // Look at it from outside the brain rather than through it.
    if (!this.flat && this.style === 'brain' && Math.hypot(p[0], p[2]) > 0.15) { v.az = Math.atan2(p[0], p[2]); v.el = Math.max(-0.5, Math.min(0.9, p[1] * 0.8)) }
    this.go(v)
    this.idle = -8
  }
  frameSet(ids: Iterable<number>) {
    const list = [...ids].map((id) => this.store.index.get(id)).filter((i) => i !== undefined) as number[]
    if (!list.length) return
    const { c, s } = this.extent(list), k = this.flat ? 1 : 0.8
    this.go({ tx: c[0] * k, ty: c[1] * k, tz: c[2] * k, dist: Math.max(1.1, this.fit(this.flat ? s[0] : Math.hypot(s[0], s[2]), s[1]) * 1.25 + (this.flat ? 0 : 0.5)) })
    this.idle = -4
  }
  view() {
    return { ...this.g, flat: this.flat, style: this.style }
  }
  setView(v: any) {
    const { tx, ty, tz, az, el, dist } = v
    if ([tx, ty, tz, az, el, dist].every(Number.isFinite)) this.go({ tx, ty, tz, az, el, dist })
    this.idle = -20
  }
  zoom(f: number) {
    this.g.dist = Math.max(0.22, Math.min(14, this.g.dist * f))
    this.idle = -4
  }

  private off: (() => void)[] = []
  private listen() {
    const c = this.canvas
    const on = (t: EventTarget, e: string, f: any, o?: any) => { t.addEventListener(e, f, o); this.off.push(() => t.removeEventListener(e, f, o)) }
    on(window, 'resize', () => { this.resize(); this.once = true })
    on(c, 'contextmenu', (e: MouseEvent) => e.preventDefault())
    on(c, 'webglcontextlost', (e: Event) => e.preventDefault())
    on(c, 'webglcontextrestored', () => { this.touch(0, 1, 2, 3, 4); this.resize(); this.once = true })
    on(c, 'wheel', (e: WheelEvent) => {
      e.preventDefault()
      const f = Math.exp(Math.max(-120, Math.min(120, e.deltaY)) * 0.0016)
      if (this.flat) {
        // Zoom towards the pointer, as a map does.
        const a = this.ground(e.clientX, e.clientY), d = Math.max(0.22, Math.min(14, this.g.dist * f)), k = d / this.g.dist
        this.g.tx = a.x + (this.g.tx - a.x) * k
        this.g.ty = a.y + (this.g.ty - a.y) * k
        this.g.dist = d
      } else this.zoom(f)
      this.idle = -4
    }, { passive: false })
    on(c, 'pointerdown', (e: PointerEvent) => {
      c.setPointerCapture(e.pointerId)
      this.touches.set(e.pointerId, { x: e.clientX, y: e.clientY })
      const hit = this.pick(e.clientX, e.clientY)
      const mode = this.areaMode || (e.shiftKey && hit < 0 && e.button === 0) ? 'area' : this.flat && hit >= 0 && e.button === 0 ? 'node' : this.flat || e.button !== 0 || e.shiftKey ? 'pan' : 'orbit'
      this.drag = { mode, x: e.clientX, y: e.clientY, sx: e.clientX, sy: e.clientY, id: hit, moved: false }
      this.idle = -6
      this.flyT = 0
      this.g = { tx: this.tgt.x, ty: this.tgt.y, tz: this.tgt.z, az: this.az, el: this.el, dist: this.dist }
    })
    on(c, 'pointermove', (e: PointerEvent) => {
      const d = this.drag
      if (!d) return this.hoverAt(e.clientX, e.clientY)
      const old = this.touches.get(e.pointerId)
      if (this.touches.size === 2 && old) {
        const [a, b] = [...this.touches.values()], before = Math.hypot(a.x - b.x, a.y - b.y)
        this.touches.set(e.pointerId, { x: e.clientX, y: e.clientY })
        const [p, q] = [...this.touches.values()]
        this.zoom(before / Math.max(20, Math.hypot(p.x - q.x, p.y - q.y)))
        d.moved = true
        return
      }
      this.touches.set(e.pointerId, { x: e.clientX, y: e.clientY })
      const dx = e.clientX - d.x, dy = e.clientY - d.y
      if (Math.abs(e.clientX - d.sx) + Math.abs(e.clientY - d.sy) > 4) d.moved = true
      d.x = e.clientX; d.y = e.clientY
      if (!d.moved) return
      if (d.mode === 'orbit') {
        this.g.az -= dx * 0.0052
        this.g.el = Math.max(-1.45, Math.min(1.45, this.g.el + dy * 0.0046))
      } else if (d.mode === 'pan') {
        const k = (2 * this.dist * Math.tan((this.cam.fov * Math.PI) / 360)) / this.canvas.clientHeight
        const r = new THREE.Vector3().setFromMatrixColumn(this.cam.matrixWorld, 0), up = new THREE.Vector3().setFromMatrixColumn(this.cam.matrixWorld, 1)
        const m = r.multiplyScalar(-dx * k).add(up.multiplyScalar(dy * k))
        this.g.tx += m.x; this.g.ty += m.y; this.g.tz += m.z
        this.tgt.add(m)
      } else if (d.mode === 'node') {
        const p = this.ground(e.clientX, e.clientY), o = d.id * 4
        this.settle()
        this.A.set([p.x, p.y, 0], o); this.B.set([p.x, p.y, 0], o)
        this.touch(0, 1)
      }
    })
    const up = (e: PointerEvent) => {
      this.touches.delete(e.pointerId)
      const d = this.drag
      if (!d) return
      this.drag = null
      if (d.mode === 'area' && d.moved) {
        const [x0, x1, y0, y1] = [Math.min(d.sx, d.x), Math.max(d.sx, d.x), Math.min(d.sy, d.y), Math.max(d.sy, d.y)]
        const out: number[] = []
        for (let i = 0; i < this.n; i++) { const s = this.screen(i); if (s && s[0] >= x0 && s[0] <= x1 && s[1] >= y0 && s[1] <= y1 && this.ids[i] > 0 && this.want[i] > 0) out.push(this.ids[i]) }
        return this.hooks.area(out)
      }
      if (d.moved) { if (d.mode === 'node') { const p = this.now(d.id); this.hooks.moved(this.ids[d.id], p[0], p[1]); this.rebuild() } return }
      if (e.button === 2) return this.hooks.menu(d.id >= 0 ? this.ids[d.id] : 0, e.clientX, e.clientY)
      const hit = this.hitAt(e.clientX, e.clientY)
      if (hit) return this.hooks.subject(hit, e.ctrlKey || e.metaKey)
      this.hooks.select(d.id >= 0 ? this.ids[d.id] : 0, { add: d.id >= 0 && (e.ctrlKey || e.metaKey || e.shiftKey), open: false })
    }
    on(c, 'pointerup', up)
    on(c, 'pointercancel', (e: PointerEvent) => { this.touches.delete(e.pointerId); this.drag = null })
    on(c, 'pointerleave', () => { if (!this.drag) this.setHover(-1, 0, 0) })
    on(c, 'dblclick', (e: MouseEvent) => { const i = this.pick(e.clientX, e.clientY); if (i >= 0) this.hooks.select(this.ids[i], { add: false, open: true }) })
  }
  private ground(x: number, y: number) {
    const b = this.canvas.getBoundingClientRect(), v = new THREE.Vector3(((x - b.left) / b.width) * 2 - 1, 1 - ((y - b.top) / b.height) * 2, 0.5).unproject(this.cam).sub(this.cam.position)
    return this.cam.position.clone().add(v.multiplyScalar(-this.cam.position.z / v.z))
  }
  private pv = new THREE.Matrix4()
  // The size of the picture, kept because asking the page for it once per file is slow.
  private wide = 1
  private tall = 1
  /** Screen position and radius in CSS pixels, or null when behind the camera or outside. */
  screen(i: number): V3 | null {
    let p = this.now(i)
    const h = this.u.uHole.value
    if (h > 0) {
      // The same as lens() in the shaders, so what is bent can still be picked where it is seen.
      const m = this.cam.matrixWorldInverse.elements, L = -m[14], S = -(m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14])
      if (S > L && L > 0) {
        const v = new THREE.Vector3(...p).applyMatrix4(this.cam.matrixWorldInverse), o = { x: m[12], y: m[13] }
        const x = v.x / S - o.x / L, y = v.y / S - o.y / L, far = Math.max(1e-4, Math.hypot(x, y)), t = (far + Math.sqrt(far * far + (3.08 * h * (S - L)) / (L * S))) / 2
        if (t * L < h) return null
        p = v.set(((x / far) * t + o.x / L) * S, ((y / far) * t + o.y / L) * S, v.z).applyMatrix4(this.cam.matrixWorld).toArray() as V3
      }
    }
    return this.project(p[0], p[1], p[2], Math.abs(this.D[i * 4]) * this.u.uSize.value * this.u.uCrowd.value)
  }
  private project(x: number, y: number, z: number, s = 0, room = 0.05): V3 | null {
    const m = this.pv.elements, w = m[3] * x + m[7] * y + m[11] * z + m[15]
    if (w < 0.03) return null
    const a = (m[0] * x + m[4] * y + m[8] * z + m[12]) / w, b = (m[1] * x + m[5] * y + m[9] * z + m[13]) / w
    if (Math.abs(a) > 1 + room || Math.abs(b) > 1 + room) return null
    return [(a * 0.5 + 0.5) * this.wide, (0.5 - b * 0.5) * this.tall, (s * (this.u.uPx.value / this.r.getPixelRatio())) / w]
  }
  /** Nodes near a point on screen, found through the grid. While nodes travel, all of them are candidates. */
  private *near(x: number, y: number, slack: number) {
    if (this.morphing || !this.cells.length || this.u.uOrbit.value || this.u.uTurn.value || this.u.uLiveT.value) { for (let i = 0; i < this.n; i++) yield i; return }
    for (const c of this.cells) {
      const s = this.project(...c.p, c.r, 4)
      // A cell the camera is inside of cannot be judged by its middle.
      if (!s ? Math.hypot(...c.p.map((v, k) => v - this.cam.position.getComponent(k))) < c.r * 2 : Math.hypot(s[0] - x, s[1] - y) < s[2] * 1.3 + slack) yield* c.list
    }
  }
  pick(x: number, y: number): number {
    const b = this.canvas.getBoundingClientRect(), until = this.u.uUntil.value
    x -= b.left; y -= b.top
    let best = -1, bd = Infinity
    for (const i of this.near(x, y, 14)) {
      if (i >= this.n || this.want[i] < 20 || this.D[i * 4 + 2] > until) continue
      const s = this.screen(i)
      if (!s) continue
      const d = Math.hypot(s[0] - x, s[1] - y), r = Math.max(6, s[2] + 3)
      if (d < r && d / r < bd) { bd = d / r; best = i }
    }
    return best
  }
  private hoverTick = 0
  private hoverAt(x: number, y: number) {
    const t = performance.now()
    if (t - this.hoverTick < 24) return
    this.hoverTick = t
    const i = this.pick(x, y)
    this.canvas.style.cursor = i >= 0 ? 'pointer' : this.areaMode ? 'crosshair' : 'grab'
    this.setHover(i, x, y)
  }
  private setHover(i: number, x: number, y: number) {
    if (i === this.hoverIdx) return
    this.hoverIdx = i
    this.u.uHover.value = i < 0 ? -9 : i
    this.hooks.hover(i < 0 ? 0 : this.ids[i], x, y)
  }

  // ---- neural activity -----------------------------------------------------------------------------------
  /** Lights up a document. */
  flash(id: number, color: string, k = 1) {
    const i = this.store.index.get(id)
    if (i === undefined) return
    this.D[i * 4 + 3] = this.clock() + 1.4 * k
    this.touch(3)
    const c = new THREE.Color(color), s = this.rip++ % 8
    this.u.uRip.value[s].set(...this.now(i), this.clock())
    this.u.uRipC.value[s].set(c.r, c.g, c.b, 0.55 * k * (this.cfg.pulse?.intensity ?? 0.8))
  }
  /** Sends light along a connection that exists. */
  pulse(a: number, b: number, color: string, delay = 0) {
    const i = this.store.index.get(a), j = this.store.index.get(b), p = this.cfg.pulse ?? {}
    if (i === undefined || j === undefined || this.cfg.still) return
    const g = this.pulses.geometry, P = g.getAttribute('iP') as THREE.BufferAttribute, C = g.getAttribute('iC') as THREE.BufferAttribute, Q = g.getAttribute('iS') as THREE.BufferAttribute
    const c = new THREE.Color(color), k = p.intensity ?? 0.8, n = Math.max(1, Math.round(p.count ?? 5)), link = this.store.edgesOf(a).find((e) => (e.a === a ? e.b : e.a) === b)
    // The light has to follow the line as it is drawn, whichever way round it was stored.
    const from = link ? link.a : a, seed = hash01(from * 31 + (from === a ? b : a)), back = from !== a
    const len = Math.hypot(...[0, 1, 2].map((x) => this.B[i * 4 + x] - this.B[j * 4 + x])), dur = ((0.7 + len * 0.9) * (p.duration ?? 1)) / Math.max(0.1, p.speed ?? 1)
    for (let q = 0; q < n; q++) {
      const s = this.pulseAt++ % P.count, f = 1 - q / (n + 1)
      P.setXYZW(s, i, j, this.clock() + delay, dur)
      C.setXYZW(s, c.r * k, c.g * k, c.b * k, 0.052 * f)
      Q.setXYZ(s, back ? 1 - seed : seed, q * 0.045, this.strand(i, j))
      P.addUpdateRange(s * 4, 4); C.addUpdateRange(s * 4, 4); Q.addUpdateRange(s * 3, 3)
    }
    P.needsUpdate = C.needsUpdate = Q.needsUpdate = true
  }

  /** Now and then a light flies along one of the connections that are drawn. Only for the eye: real changes are shown by `pulse`. */
  private launch(dt: number) {
    const E = this.links?.geometry.getAttribute('iE'), F = this.links?.geometry.getAttribute('iF')
    if (!this.cfg.comets || !E || !F || !E.count || this.morphing || (this.cometWait -= dt) > 0) return
    this.cometWait = (0.04 + Math.random() * 0.07) / this.cfg.comets
    // Of some connections the longest one, so most lights cross from one subject to another. In the brain fewer, or they would all go to the end of the spine.
    let best = -1, len = 0.12
    const tries = this.style === 'brain' ? 40 : 500
    for (let k = Math.random() * tries; k < tries; k++) {
      const i = Math.floor(Math.random() * E.count), a = E.getX(i), b = E.getY(i)
      if (a === b || E.getZ(i) < 0.5 || Math.min(this.C[a * 4 + 3], this.C[b * 4 + 3]) < 200) continue
      const l = Math.hypot(this.B[a * 4] - this.B[b * 4], this.B[a * 4 + 1] - this.B[b * 4 + 1], this.B[a * 4 + 2] - this.B[b * 4 + 2])
      if (l > len) { len = l; best = i }
    }
    if (best < 0) return
    const P = this.comets.geometry.getAttribute('iP') as THREE.InstancedBufferAttribute, Q = this.comets.geometry.getAttribute('iQ') as THREE.InstancedBufferAttribute, s = this.cometAt++ % P.count
    P.setXYZW(s, E.getX(best), E.getY(best), this.clock(), 0.9 + len * 0.95)
    Q.setXYZW(s, F.getY(best), F.getW(best), Math.min(0.5, Math.max(0.16, 0.42 / len)), 0.0095)
    P.addUpdateRange(s * 4, 4); Q.addUpdateRange(s * 4, 4)
    P.needsUpdate = Q.needsUpdate = true
  }

  // ---- settings ------------------------------------------------------------------------------------------
  configure(s: any) {
    const first = !this.cfg.show, v = this.flat ? s.graph2d : s.graph3d, m = modeOf(v), perf = s.performance, low = perf.lowPower, th = s.theme, cu = th.custom ?? {}, env = ENVS[th.id] ?? ENVS.space, custom = th.id === 'custom' || th.id === 'glow', still = s.appearance.reducedMotion || matchMedia('(prefers-reduced-motion: reduce)').matches
    const key = (c: any) => JSON.stringify([c.show, c.maxEdges, c.folders, c.density, c.recentDays, c.link === 4]), look = (c: any) => JSON.stringify([c.accent, c.cluster, c.colorBy, c.palette, c.low]), old = this.cfg, samples = low ? 0 : (perf.samples ?? 4)
    usePalette(s.graph)
    this.cfg = {
      v, show: s.graph.show, folders: s.graph.folders, density: s.graph.density, recentDays: s.graph.recentDays, sizeBy: s.graph.sizeBy, colorBy: s.graph.colorBy, kindColors: s.graph.kindColors, palette: [s.graph.palette, s.graph.palette === 'custom' && s.graph.customPalette], maxEdges: low ? Math.min(12000, perf.maxEdges) : perf.maxEdges, still,
      labels: v.labels, rotate: this.flat || v.spin === false ? 0 : v.autoRotate, accent: s.appearance.accent, damping: s.graph3d.damping, shell: v.shell, pulse: s.activity, comets: s.graph.comets === false || still || low ? 0 : (s.graph.cometRate ?? 1), lod: perf.lod, fpsCap: perf.fpsCap, low, bloom: perf.bloom && !low && m.bloom * v.glow > 0.02, cluster: pickOf(v, 'cluster'), link: m.link, glow: v.glow * m.bloom, floor: this.flat || low ? 0 : m.floor * v.reflect,
    }
    const u = this.u, c = new THREE.Color()
    u.uSize.value = v.nodeSize * m.size * (m.material === 'light' ? 0.8 : 1)
    u.uShape.value = SHAPE.indexOf(pickOf(v, 'shape') as any)
    u.uMat.value = MATERIAL.indexOf(pickOf(v, 'material') as any)
    this.crowd()
    u.uLight.value = v.light ?? 1
    u.uReflect.value = v.reflect ?? 0.5
    u.uHalo.value = m.halo
    u.uGlow.value = v.glow
    u.uSpikes.value = m.spikes
    u.uLink.value = m.link
    u.uLinks.value = v.links * (m.link < 3 ? 2.6 : 1.5)
    u.uWide.value = v.thick * m.width
    this.arch()
    u.uSolid.value = m.link > 2 ? 0.85 : 0.12
    u.uRich.value = (s.graph.colorBy ?? 'cluster') === 'cluster' ? 1 : 0 // any other rule uses colour as a scale, so it stays exact
    u.uTint.value = s.graph.linkColor === 'node' ? 1 : 0
    FAMILY.forEach((f, i) => u.uFam.value[i].set((f === 'problem' || f === 'active') && s.graph.linkColor === 'node' ? s.appearance.accent : (s.graph.linkColors?.[f] ?? '#8fa6cc'))) // no colour in a theme that has none
    u.uFog.value = this.flat ? 0 : (s.graph3d.depth ?? 0.5) * 0.95
    u.uDrift.value = still || m.link > 2 ? 0 : 0.0035 * s.graph3d.speed
    u.uPulse.value = s.activity.size
    u.uPGlow.value = 0.4 + s.activity.glow
    // surroundings
    const effect = th.effect && th.effect !== 'auto' ? th.effect : env.effect
    const sky = ENV_KEYS.indexOf(ENVS[th.id] ? th.id : 'space')
    if (this.skyEnv !== sky) {
      this.skyEnv = sky
      const next = new THREE.Mesh(this.skyMesh.geometry, this.skyMat(sky))
      void this.ready(next).then(() => {
        const old = this.skyEnv === sky ? this.skyMesh.material : next.material
        if (this.skyEnv === sky) this.skyMesh.material = next.material
        ;(old as THREE.Material).dispose()
        this.once = true
      })
    }
    u.uBright.value = th.brightness ?? 1
    u.uContrast.value = th.contrast ?? 1
    u.uBg.value.set(cu.bg ?? '#05060c')
    u.uAmb.value.set(custom ? cu.ambient : env.ambient)
    u.uAmb2.value.set(cu.ambient ?? '#3b5bff')
    u.uFogC.value.copy(c.set(custom ? cu.bg : env.ambient).multiplyScalar(custom ? 1 : 0.075 * (th.brightness ?? 1)))
    this.dust.visible = th.effects && !low && effect !== 'none'
    u.uFx.value = Math.max(0, EFFECT.indexOf(effect))
    u.uStars.value = +(this.dust.visible && effect === 'stars')
    u.uMany.value = Math.min(1, th.density * 0.6)
    u.uSpeed.value = still ? 0 : th.speed
    u.uDust.value.set(custom ? cu.particle : env.dust)
    const fov = v.fov ?? 42
    if (Math.abs(fov - this.cam.fov) > 0.01) { this.g.dist *= Math.tan((this.cam.fov * Math.PI) / 360) / Math.tan((fov * Math.PI) / 360); this.dist = this.g.dist; this.cam.fov = fov }
    if (this.composer.renderTarget1.samples !== samples) for (const t of [this.composer.renderTarget1, this.composer.renderTarget2]) { t.samples = samples; t.dispose() }
    this.r.setPixelRatio(Math.min(Math.max(1, window.devicePixelRatio), low ? 1 : perf.pixelRatio) * this.quality); this.rescale = 0
    this.resize()
    this.once = true
    if (first || !this.n) return
    if (old.sizeBy !== this.cfg.sizeBy) this.sizes()
    this.paint()
    if (key(old) !== key(this.cfg)) this.linksFor([])
    if (look(old) !== look(this.cfg)) this.rebuild(60)
  }
  resize() {
    const w = this.canvas.clientWidth || 2, h = this.canvas.clientHeight || 2, d = this.r.getPixelRatio()
    this.wide = w; this.tall = h
    this.r.setSize(w, h, false)
    this.composer.setPixelRatio(d)
    this.composer.setSize(w, h)
    this.bloom.setSize((w * d) / 2, (h * d) / 2)
    this.skyRT.setSize(Math.max(2, Math.ceil(w / 2)), Math.max(2, Math.ceil(h / 2)))
    this.overlay.width = w * window.devicePixelRatio
    this.overlay.height = h * window.devicePixelRatio
    this.cam.aspect = w / h
    this.u.uAspect.value = w / h
    this.u.uRes.value.set(w * d, h * d)
    this.u.uPx.value = (h * d) / 2 / Math.tan((this.cam.fov * Math.PI) / 360)
  }

  // ---- drawing -------------------------------------------------------------------------------------------
  private tick = 0
  private once = true
  private was = ''
  private frame() {
    if (document.hidden || !this.cfg.show) return
    const now = performance.now(), only = this.mode === 'sky'
    if (this.mode !== this.was) { this.was = this.mode; this.once = true; this.canvas.style.cursor = '' }
    // Other pages show the surroundings as a still picture: drawn once, then the graphics card rests.
    if (only && !this.once) return void (this.last = now)
    const cap = this.mode === 'calm' ? 30 : this.cfg.fpsCap
    if (cap && now - this.last < 1000 / cap - 2) return
    const dt = Math.min(0.25, (now - this.last) / 1000)
    this.last = now
    this.once = false
    this.tick++
    // Resizing clears the canvas, so it only happens right before a frame is drawn.
    if (this.rescale) { this.r.setPixelRatio(this.r.getPixelRatio() * this.rescale); this.rescale = 0; this.resize() }
    const u = this.u, still = this.cfg.still
    u.uClock.value = this.clock()
    if (!still) u.uTime.value += dt
    // camera
    this.idle += dt
    if (TURNING.includes(this.style) && !still && !this.morphing && this.cfg.v.spin !== false) u.uTurn.value += dt * 0.12
    if (u.uLive.value && !still && !this.morphing) u.uLiveT.value += dt
    if (this.cfg.rotate && !still && !this.drag && this.idle > 0 && !this.flat) this.g.az += dt * this.cfg.rotate * Math.min(1, this.idle / 3) * (this.style === 'sunrise' ? 0 : FACING.includes(this.style) ? 0.03 * Math.cos(u.uTime.value * 0.3 * this.cfg.rotate) : 0.12)
    if (this.style === 'brain' && this.along.length && !this.morphing) u.uThread.value = still ? 1 : Math.min(1, u.uThread.value + dt * 0.8)
    if (this.style === 'hole' && !this.flat && !this.stale) {
      const big = 0.56 * (this.cfg.v.spread ?? 1)
      u.uHole.value = still ? big : u.uHole.value + (big - u.uHole.value) * Math.min(1, dt * 1.6)
      if (!still) u.uOrbit.value += dt * (this.cfg.v.spin === false ? 0 : 0.32)
    }
    const k = still ? 1 : 1 - Math.exp(-dt * (this.flyT > 0 ? 3.4 : 1.2 / Math.max(0.02, this.cfg.damping ?? 0.08)))
    if (this.flyT > 0) this.flyT -= dt * 0.7
    this.az += (this.g.az - this.az) * k
    this.el += (this.g.el - this.el) * k
    this.dist += (this.g.dist - this.dist) * k
    this.tgt.x += (this.g.tx - this.tgt.x) * k; this.tgt.y += (this.g.ty - this.tgt.y) * k; this.tgt.z += (this.g.tz - this.tgt.z) * k
    const ce = Math.cos(this.el)
    this.cam.position.set(this.tgt.x + this.dist * ce * Math.sin(this.az), this.tgt.y + this.dist * Math.sin(this.el), this.tgt.z + this.dist * ce * Math.cos(this.az))
    this.cam.lookAt(this.tgt)
    const W = this.canvas.clientWidth, H = this.canvas.clientHeight, ks = this.tick < 3 ? 1 : k
    this.shift.x += ((this.inset.r - this.inset.l) / 2 - this.shift.x) * ks
    this.shift.y += ((this.inset.b - this.inset.t) / 2 - this.shift.y) * ks
    this.cam.setViewOffset(W, H, this.shift.x, this.shift.y, W, H)
    this.cam.updateMatrixWorld()
    this.pv.multiplyMatrices(this.cam.projectionMatrix, this.cam.matrixWorldInverse)
    this.cam.matrixWorld.extractBasis(u.uRight.value, u.uUp.value, u.uFwd.value)
    u.uFwd.value.negate()
    u.uEye.value.copy(this.cam.position)
    u.uKey.value.copy(SUN).transformDirection(this.cam.matrixWorldInverse)
    if (this.flat) u.uKey.value.set(-0.35, 0.62, 0.7).normalize()
    // Haze is measured from the middle of the structure, so depth reads the same from any distance.
    u.uDist.value = this.dist + this.tgt.dot(u.uFwd.value) * -1
    u.uReach.value = 1.25
    // morph and dimming
    if (this.morphing) {
      u.uMorph.value = Math.min(1, u.uMorph.value + dt / 2.4)
      if (u.uMorph.value >= 1) this.morphing = false
    }
    if (this.dimming) {
      let more = false
      const step = still ? 255 : Math.ceil(dt * 780)
      for (let i = 0; i < this.n; i++) {
        const o = i * 4 + 3, d = this.want[i] - this.C[o]
        if (d) { this.C[o] += Math.abs(d) <= step ? d : Math.sign(d) * step; more = true }
      }
      this.touch(2)
      this.dimming = more
    }
    u.uUntil.value = this.until === Infinity ? 1e20 : this.until / 1000
    // Structure steps back when you look at something in particular, and waits until the nodes have arrived.
    const quiet = this.cfg.cluster === 'axes' ? 1 : (this.dimmed ? 0.35 : 1) * this.cfg.shell * (this.flat ? 0.7 : 1), ready = !this.stale && !(this.morphing && u.uMorph.value < 0.62)
    const goal = this.until === Infinity && ready ? quiet : 0
    u.uShell.value += (goal - u.uShell.value) * (still ? 1 : Math.min(1, dt * (goal ? 2.4 : 7)))
    if (ready && this.body) u.uGrow.value = still ? 1 : Math.min(1, u.uGrow.value + dt / 1.7)
    if (this.stale && this.next && u.uShell.value < 0.03) this.settleBody()
    if (this.body) this.body.visible = !only && u.uShell.value > 0.01
    // The mirror below, for the styles that stand on one. It disappears when seen from underneath.
    if (this.regions.length && this.tick % 30 === 1) u.uFloor.value = Math.min(...this.regions.map((r) => r.lo[1] - (this.cfg.cluster === 'shells' ? 0.12 : 0.1))) - 0.06
    const fl = this.cfg.floor * (this.cam.position.y > u.uFloor.value ? 1 : 0) * (this.n ? 1 : 0)
    u.uFloorA.value += (fl - u.uFloorA.value) * Math.min(1, dt * 4)
    this.floor.visible = !only && u.uFloorA.value > 0.01
    if (this.mirror) { this.mirror.visible = this.floor.visible; (this.mirror.material as THREE.ShaderMaterial).uniforms.uMirror.value = u.uFloorA.value * 0.75 }
    // Tens of thousands of lights would add up to plain white from a distance.
    const dense = Math.min(1, (7000 / this.n) ** 0.8), near = Math.min(1, Math.max(0, (3 - this.dist) / 2))
    u.uDense.value = this.dimmed ? 1 : dense + (1 - dense) * near
    // Fewer links from far away and when the GPU cannot keep up; the least telling go first.
    if (this.links) {
      const far = this.cfg.lod === false ? 1 : Math.max(0.35, Math.min(1, 3.2 / this.dist + (this.linkCount < 15000 ? 0.6 : 0)))
      const n = Math.round(this.linkCount * far * Math.max(0.3, this.quality))
      ;(this.links.geometry as THREE.InstancedBufferGeometry).instanceCount = n
      u.uEven.value = Math.max(0.03, Math.min(1.1, (620 / (n + 320)) ** 0.52)) * (1 + Math.max(0, 2.2 - this.dist) * 0.9)
      this.drawn = n
    }
    for (const o of [this.nodes, this.halos, this.links, this.pulses, this.ghosts]) if (o) o.visible = !only
    this.comets.visible = !only && this.cfg.comets > 0 && this.style !== 'hole' // nothing distracts from the black hole
    if (this.comets.visible) this.launch(dt)
    if (only || this.tick % 2 === 1 || this.tick < 3) {
      this.r.setRenderTarget(this.skyRT)
      this.r.render(this.sky, this.flatCam)
      this.r.setRenderTarget(null)
    }
    this.bloom.enabled = this.cfg.bloom && !only
    this.bloom.strength = 0.42 * this.cfg.glow
    this.timed(() => this.composer.render())
    if (only) return this.ov.clearRect(0, 0, this.overlay.width, this.overlay.height)
    if (this.tick % 2 === 0 || this.drag) this.labels()
    this.measure(dt, performance.now() - now)
  }
  /** The current view as a picture, with the names that are visible. */
  picture() {
    const c = document.createElement('canvas'), from = this.r.domElement
    c.width = from.width; c.height = from.height
    this.composer.render() // a canvas keeps its picture only until the frame is over
    const x = c.getContext('2d')!
    x.drawImage(from, 0, 0)
    if (getComputedStyle(this.overlay).opacity !== '0') x.drawImage(this.overlay, 0, 0, c.width, c.height)
    return new Promise<Blob>((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error('The picture could not be made'))), 'image/png'))
  }
  /** What a frame costs the graphics card in milliseconds, or 0 when the driver does not say. */
  private cost = 0
  private query: WebGLQuery | null = null
  private timed(draw: () => void) {
    const g = this.r.getContext() as WebGL2RenderingContext, x = g.getExtension('EXT_disjoint_timer_query_webgl2')
    if (this.query && g.getQueryParameter(this.query, g.QUERY_RESULT_AVAILABLE)) {
      if (!g.getParameter(x.GPU_DISJOINT_EXT)) this.cost = g.getQueryParameter(this.query, g.QUERY_RESULT) / 1e6
      g.deleteQuery(this.query); this.query = null
    }
    if (!x || this.query) return draw()
    this.query = g.createQuery()
    g.beginQuery(x.TIME_ELAPSED_EXT, this.query!)
    draw()
    g.endQuery(x.TIME_ELAPSED_EXT)
  }
  private drawn = 0
  private rescale = 0
  private measure(dt: number, ms: number) {
    if (this.mode !== 'full') return void (this.frames = [])
    this.frames.push(dt)
    if (this.frames.length < 45) return
    const fps = this.frames.length / this.frames.reduce((a, b) => a + b, 0)
    this.frames = []
    // Give up detail before giving up smoothness, and take it back when there is room.
    // A window the system slows down is not a slow graphics card, so the real cost decides where it is known.
    const old = this.quality, cap = this.cfg.fpsCap || 60, able = this.cost ? 1000 / Math.max(this.cost, ms) : fps
    if (this.cfg.lod !== false && able < Math.min(40, cap * 0.7)) this.quality = Math.max(0.5, this.quality - 0.15)
    else if (able > cap * (this.cost ? 1.5 : 0.92) && this.quality < 1) this.quality = Math.min(1, this.quality + 0.05)
    if (Math.abs(old - this.quality) > 0.04) this.rescale = this.quality / old
    if (!this.gpu) { const g = this.r.getContext(), x = g.getExtension('WEBGL_debug_renderer_info'); this.gpu = x ? String(g.getParameter(x.UNMASKED_RENDERER_WEBGL)) : 'not reported' }
    this.hooks.stats({ fps, ms, links: this.drawn, nodes: this.n, gpu: this.gpu })
  }
  private gpu = ''

  private hits: { id: number; l: number; t: number; r: number; b: number }[] = []
  private pillAt = 0
  private pills = new Map<number, { x: number; y: number; side: number }>()
  private hitAt(x: number, y: number) { return this.hits.find((h) => x >= h.l && x <= h.r && y >= h.t && y <= h.b)?.id ?? 0 }
  /** The largest subjects are named beside the brain, each joined to its place by a fine line. */
  private callouts(c: CanvasRenderingContext2D, W: number, H: number, boxes: number[][], lit: (i: number) => boolean) {
    const now = performance.now(), f = this.cfg.still ? 1 : 1 - Math.exp((this.pillAt - now) / 110)
    this.pillAt = now
    const list: { id: number; t: string; n: string; s: number[]; w: number; on: boolean; col: string }[] = []
    let lo = Infinity, hi = -Infinity
    // In a closed form the middle of a subject is empty space, so its name points at its best connected document instead.
    const shaped = !PLAIN.includes(this.style) && this.style !== 'burst'
    if (shaped) for (let i = 0; i < this.n; i += Math.ceil(this.n / 160)) { const s = this.project(...this.now(i), 0, 9); if (s) { lo = Math.min(lo, s[0]); hi = Math.max(hi, s[0]) } }
    for (const g of this.regions.slice(0, 10)) {
      const s = shaped ? this.screen(g.hub) : this.project(...g.tip, g.r), t = this.store.clusterOf.get(g.id)?.label
      if (!s || !t) continue
      if (!shaped) lo = Math.min(lo, s[0] - s[2] * 0.8); if (!shaped) hi = Math.max(hi, s[0] + s[2] * 0.8)
      c.font = '560 12px "Geist Variable", system-ui, sans-serif'
      const name = clip(t, 26), n = String(g.list.length)
      list.push({ id: g.id, t: name, n, s, w: c.measureText(name).width + c.measureText(n).width + 42, on: g.list.some(lit), col: this.cfg.colorBy === 'cluster' ? '#' + g.color.getHexString() : '#aeb8c8' })
    }
    this.hits = []
    const mid = (lo + hi) / 2, top = this.inset.t + 24, low = H - this.inset.b - 24
    for (const x of list) { const p = this.pills.get(x.id), side = x.s[0] > mid ? 1 : -1; if (!p) this.pills.set(x.id, { x: x.s[0], y: x.s[1], side }); else if (Math.abs(x.s[0] - mid) > (hi - lo) * 0.07) p.side = side }
    for (const side of [-1, 1]) {
      const col = list.filter((x) => this.pills.get(x.id)!.side === side).sort((a, b) => a.s[1] - b.s[1]), y = col.map((x) => x.s[1])
      for (let k = 1; k < y.length; k++) y[k] = Math.max(y[k], y[k - 1] + 34)
      const over = Math.max(0, (y.at(-1) ?? 0) - low); if (over) for (let k = 0; k < y.length; k++) y[k] -= over
      for (let k = 0; k < y.length; k++) y[k] = Math.max(y[k], top + k * 34)
      col.forEach((x, k) => {
        const p = this.pills.get(x.id)!, edge = side < 0 ? Math.max(this.inset.l + x.w + 14, lo - 34) : Math.min(W - this.inset.r - x.w - 14, hi + 34)
        p.x += (edge - p.x) * f; p.y += (y[k] - p.y) * f
        const l = side < 0 ? p.x - x.w : p.x, t = p.y - 13
        c.globalAlpha = x.on ? 0.55 : 0.12
        c.strokeStyle = x.col; c.lineWidth = 1
        c.beginPath(); c.moveTo(p.x, p.y); c.lineTo(p.x - side * 16, p.y); c.lineTo(x.s[0], x.s[1]); c.stroke()
        c.globalAlpha = x.on ? 1 : 0.4
        c.fillStyle = 'rgba(7,9,12,.82)'; c.beginPath(); c.roundRect(l, t, x.w, 26, 13); c.fill()
        c.globalAlpha *= 0.5; c.stroke(); c.globalAlpha = x.on ? 1 : 0.4
        c.fillStyle = x.col; c.beginPath(); c.arc(l + 13, p.y, 3.5, 0, 7); c.fill()
        c.fillStyle = '#f3f5f8'; c.fillText(x.t, l + 23, p.y + 4.2)
        c.fillStyle = 'rgba(235,240,248,.5)'; c.fillText(x.n, l + x.w - 11 - c.measureText(x.n).width, p.y + 4.2)
        c.globalAlpha = 1
        this.hits.push({ id: x.id, l, t, r: l + x.w, b: t + 26 })
        boxes.push([l, t, l + x.w, t + 26])
      })
    }
  }
  private labels() {
    const c = this.ov, d = window.devicePixelRatio, W = this.overlay.width / d, H = this.overlay.height / d
    c.setTransform(d, 0, 0, d, 0, 0)
    c.clearRect(0, 0, W, H)
    if (this.drag?.mode === 'area' && this.drag.moved) {
      const g = this.drag
      c.fillStyle = 'rgba(140,190,255,.10)'; c.strokeStyle = 'rgba(160,205,255,.7)'
      c.beginPath(); c.roundRect(Math.min(g.sx, g.x), Math.min(g.sy, g.y), Math.abs(g.x - g.sx), Math.abs(g.y - g.sy), 6); c.fill(); c.stroke()
    }
    if (!this.cfg.labels) return
    const boxes: number[][] = [], lit = (i: number) => this.C[i * 4 + 3] > 130 && this.D[i * 4 + 2] <= this.u.uUntil.value
    const text = (t: string, x: number, y: number, size: number, weight: number, col: string, a: number, o: { end?: boolean; dot?: string } = {}) => {
      c.font = `${weight} ${size}px "Geist Variable", system-ui, sans-serif`
      const w = c.measureText(t).width + (o.dot ? 11 : 0), l = o.end ? x - w : x - w / 2, top = y - size / 2
      if (l < this.inset.l + 4 || l + w > W - this.inset.r - 4 || top < this.inset.t + 4 || top + size > H - this.inset.b - 4) return
      if (boxes.some((b) => l < b[2] && l + w > b[0] && top < b[3] && top + size > b[1])) return
      boxes.push([l - 5, top - 3, l + w + 5, top + size + 3])
      c.globalAlpha = a
      c.shadowColor = 'rgba(2,4,10,.95)'; c.shadowBlur = 6
      if (o.dot) { c.fillStyle = o.dot; c.beginPath(); c.arc(l + 3, y + 0.5, 3, 0, 7); c.fill() }
      c.fillStyle = col
      c.fillText(t, l + (o.dot ? 11 : 0), y + size * 0.35)
      c.globalAlpha = 1; c.shadowBlur = 0
    }
    const named = new Set<number>()
    // The selected node and what it touches come first, then the hovered one.
    for (const i of [this.sel, this.hoverIdx]) if (i >= 0 && i < this.n) { const s = this.screen(i); if (s) named.add(i), text(clip(this.store.nodes[i].name, 46), s[0], s[1] - s[2] - 15, 13, 600, '#fff', 1) }
    if (this.sel >= 0 && this.ids[this.sel]) {
      for (const e of this.store.edgesOf(this.ids[this.sel]).slice(0, 60)) {
        const j = this.store.index.get(e.a === this.ids[this.sel] ? e.b : e.a)!, s = this.screen(j)
        if (s && lit(j) && !named.has(j)) named.add(j), text(clip(this.store.nodes[j].name, 34), s[0], s[1] - s[2] - 10, 11, 450, '#dbe6f8', 0.85)
      }
    }
    if (this.cfg.cluster === 'axes' && this.style === 'plot' && !this.morphing) for (const a of this.axisText) { const s = this.project(...a.p); if (s) text(a.t, s[0], s[1], 11, 450, '#b7cce0', 0.85, { end: a.end }) }
    else if (this.dist > 1.25 && !this.morphing) {
      this.callouts(c, W, H, boxes, lit)
    } else this.hits = []
    if (this.dist < 1.9) {
      // Up close, names of the nearest and best connected documents.
      const list: [number, number, number, number][] = []
      for (const i of this.near(W / 2, H / 2, Math.hypot(W, H) / 2)) { if (i >= this.n || !lit(i) || named.has(i)) continue; const s = this.screen(i); if (s && s[2] > 5.5) list.push([s[2] + Math.min(8, this.store.nodes[i].degree * 0.3), i, s[0], s[1] + s[2]]) }
      list.sort((a, b) => b[0] - a[0])
      for (const [z, i, x, y] of list.slice(0, 70)) text(clip(this.store.nodes[i].name, 30), x, y + 10, 10.5, 440, '#c9d6ec', Math.min(0.9, z / 14))
    }
  }
}

const clip = (s: string, n: number) => (s.length > n ? s.slice(0, n - 1) + '…' : s)
export function hash01(x: number) {
  let h = Math.imul(x | 0, 0x9e3779b1) ^ 0x85ebca6b
  h = Math.imul(h ^ (h >>> 15), 0xc2b2ae35)
  h ^= h >>> 13
  return ((h >>> 0) % 1000003) / 1000003
}
/** A soft, repeating cloud texture. Red: billows. Green: large patches of colour. Blue: dust. */
function puff() {
  const N = 256, d = new Uint8Array(N * N * 4)
  const noise = (x: number, y: number, f: number, s: number) => {
    const u = (x / N) * f, v = (y / N) * f, a = Math.floor(u), b = Math.floor(v), sm = (t: number) => t * t * (3 - 2 * t), p = sm(u - a), q = sm(v - b), h = (i: number, j: number) => hash01((i % f) * 313 + (j % f) * 7919 + s * 104729)
    return (h(a, b) * (1 - p) + h(a + 1, b) * p) * (1 - q) + (h(a, b + 1) * (1 - p) + h(a + 1, b + 1) * p) * q
  }
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    let r = 0, k = 0.5
    for (let f = 4; f < 100; f *= 2) { r += k * (1 - Math.abs(noise(x, y, f, f) * 2 - 1)); k *= 0.55 }
    d.set([Math.min(255, (r / 1.05) ** 1.6 * 300), noise(x, y, 3, 1) * 255, noise(x, y, 6, 2) * noise(x, y, 14, 3) * 330, 255], (y * N + x) * 4)
  }
  const t = new THREE.DataTexture(d, N, N, THREE.RGBAFormat)
  t.wrapS = t.wrapT = THREE.RepeatWrapping
  t.magFilter = THREE.LinearFilter
  t.minFilter = THREE.LinearMipmapLinearFilter
  t.generateMipmaps = true
  t.needsUpdate = true
  return t
}
