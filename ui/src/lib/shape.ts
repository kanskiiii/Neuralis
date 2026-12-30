// Bends any constellation. It runs on the finished places, so names, picking and connections all follow.
export const FORM = { twist: 0, swirl: 0, stretch: 0, pinch: 0, bend: 0, wave: 0, hollow: 0, round: 0, mirror: 1, steps: 0, scatter: 0, folds: 1 }
export type Form = typeof FORM
/** Name, range and step of every control. The last value marks what only makes sense in 3D. */
export const CONTROLS: [keyof Form, string, number, number, number, boolean?][] = [
  ['folds', 'Turns and folds', 0.2, 3, 0.05], ['twist', 'Twist', -1, 1, 0.01, true], ['swirl', 'Swirl', -1, 1, 0.01], ['stretch', 'Stretch', -1, 1, 0.01], ['pinch', 'Pinch', -1, 1, 0.01, true], ['bend', 'Bend', -1, 1, 0.01],
  ['wave', 'Waves', 0, 1, 0.01], ['hollow', 'Open the middle', 0, 1, 0.01], ['round', 'Round off', 0, 1, 0.01], ['mirror', 'Kaleidoscope', 1, 12, 1], ['steps', 'Pixels', 0, 1, 0.01], ['scatter', 'Scatter', 0, 1, 0.01],
]
/** The arrangements that have a number of turns or folds to change. */
export const FOLDS = ['helix', 'torus', 'knot', 'mobius', 'shell', 'hourglass', 'ripple', 'jelly', 'tornado', 'urchin', 'spiral']
const rnd = (i: number, k: number) => { const x = Math.sin(i * 12.9898 + k * 78.233) * 43758.5453; return x - Math.floor(x) }
/** Changes the places in `a` directly. `step` is how many numbers belong to one point: three for files, four for lines. */
export function reshape(a: Float32Array, step: 3 | 4, own: Partial<Form> | undefined, spread: number, flat: boolean) {
  const f = { ...FORM, ...own }, side = flat ? 1 : 2, up = flat ? 2 : 1, TAU = Math.PI * 2
  if (spread === 1 && (Object.keys(FORM) as (keyof Form)[]).every((k) => k === 'folds' || f[k] === FORM[k])) return
  const tall = 2 ** (f.stretch * 1.3), n = Math.round(f.mirror), q = f.steps * 0.2, bend = f.bend * 0.8
  const p = [0, 0, 0]
  const turn = (by: number) => { const x = p[0], z = p[side], c = Math.cos(by), s = Math.sin(by); p[0] = x * c - z * s; p[side] = x * s + z * c }
  for (let i = 0; i < a.length; i += step) {
    const j = step === 4 ? Math.floor(a[i + 3] + 0.01) : i / 3 // the lines of a file go where it goes
    p[0] = a[i]; p[1] = a[i + 1]; p[2] = a[i + 2]
    if (f.pinch && !flat) { const k = Math.max(0.06, 1 - f.pinch * (1 - Math.min(1.5, Math.abs(p[1])) * 1.1)); p[0] *= k; p[2] *= k }
    const l = Math.hypot(p[0], p[1], p[2]) || 1e-4
    if (f.round) { const k = 1 + (1.3 / l - 1) * f.round; p[0] *= k; p[1] *= k; p[2] *= k }
    if (f.hollow) { const r = l + (1.3 - l) * f.round, k = Math.sqrt(1 + (f.hollow * 1.1 / r) ** 2); p[0] *= k; p[1] *= k; p[2] *= k }
    if (n > 1) {
      // The whole shape is folded into every wedge, each one the mirror image of its neighbours.
      const r = Math.hypot(p[0], p[side]), t = (Math.atan2(p[side], p[0]) + TAU) % TAU / TAU, k = Math.floor(rnd(j, 1) * n)
      const w = (k + (k % 2 ? 1 - t : t)) / n * TAU
      p[0] = r * Math.cos(w); p[side] = r * Math.sin(w)
    }
    p[1] *= tall
    if (f.twist && !flat) turn(p[1] * f.twist * 2.6)
    if (f.swirl) turn(Math.hypot(p[0], p[side]) * f.swirl * 3)
    if (bend) { const x = p[0] * bend, r = 1 / bend - p[1]; p[0] = Math.sin(x) * r; p[1] = 1 / bend - Math.cos(x) * r }
    if (f.wave) { const [x, y, z] = p, k = f.wave * 0.22; p[0] += k * Math.sin(y * 4.1 + z * 1.7); p[1] += k * Math.sin(x * 3.7 + z * 2.9); p[2] += k * Math.sin(x * 2.3 + y * 4.3) }
    for (let k = 0; k < 3; k++) {
      if (q) p[k] = (Math.round(p[k] / q) + (rnd(j, k + 2) - 0.5) * 0.16) * q
      if (f.scatter) p[k] += (rnd(j, k + 5) + rnd(j, k + 8) - 1) * f.scatter * 0.6
      a[i + k] = flat && k === up ? 0 : p[k] * spread
    }
  }
}
/** Two or three controls at random, gently enough that the shape can still be recognised. */
export function shuffled(flat: boolean): Form {
  const f = { ...FORM }, list = CONTROLS.filter((c) => c[0] !== 'scatter' && !(flat && c[5]))
  for (let i = 0; i < 3; i++) { const [k, , lo, hi] = list[Math.floor(Math.random() * list.length)]; f[k] = k === 'mirror' ? 2 + Math.floor(Math.random() * 6) : k === 'folds' ? 0.5 + Math.random() * 1.7 : (lo < 0 ? Math.random() * 1.3 - 0.65 : Math.random() * 0.6) * Math.min(1, hi) }
  return f
}
