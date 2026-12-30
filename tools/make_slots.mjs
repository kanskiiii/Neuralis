// Writes assets/slots.bin: 60 000 places for documents on the folded surface of a brain. There is no model to draw,
// only places, so the brain is visible exactly where there are documents. Run: node tools/make_slots.mjs
import { writeFileSync } from 'node:fs'
let seed = 11
const R = () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296 }
const { hypot, abs, max, min, sin, cos } = Math, clamp = (x, a, b) => min(b, max(a, x))
function ell(x, y, z, c, r, rot = 0) {
  x -= c[0]; y -= c[1]; z -= c[2]
  if (rot) { const s = sin(rot), k = cos(rot); [y, z] = [k * y - s * z, s * y + k * z] }
  const a = hypot(x / r[0], y / r[1], z / r[2]), b = hypot(x / r[0] ** 2, y / r[1] ** 2, z / r[2] ** 2) + 1e-9
  return (a * (a - 1)) / b
}
const smin = (a, b, k) => { const h = clamp(0.5 + (0.5 * (b - a)) / k, 0, 1); return b * (1 - h) + a * h - k * h * (1 - h) }, smax = (a, b, k) => -smin(-a, -b, k)
const capsule = (x, y, z, a, b, ra, rb) => { const d = b.map((v, i) => v - a[i]), p = [x - a[0], y - a[1], z - a[2]], t = clamp((p[0] * d[0] + p[1] * d[1] + p[2] * d[2]) / (d[0] ** 2 + d[1] ** 2 + d[2] ** 2), 0, 1); return hypot(p[0] - d[0] * t, p[1] - d[1] * t, p[2] - d[2] * t) - (ra + (rb - ra) * t) }
function cerebrum(x, y, z) {
  const q = abs(x)
  let d = ell(q, y, z, [0.27, 0.22, -0.02], [0.43, 0.54, 0.9])
  d = smin(d, ell(q, y, z, [0.26, 0.08, 0.46], [0.36, 0.42, 0.5]), 0.16)
  d = smin(d, ell(q, y, z, [0.25, 0.06, -0.56], [0.34, 0.4, 0.44]), 0.16)
  d = smax(d, -(y + 0.15 + 0.1 * z), 0.12) // flat underside
  d = smin(d, ell(q, y, z, [0.45, -0.21, 0.1], [0.245, 0.215, 0.57], 0.16), 0.02) // temporal lobe
  d = smax(d, -capsule(q, y, z, [0.66, -0.1, 0.62], [0.72, 0.09, -0.22], 0.06, 0.03), 0.03) // the furrow above it
  return smax(d, 0.022 + 0.04 * clamp(y - 0.45, 0, 1) - q, 0.035) // the two halves
}
const cerebellum = (x, y, z) => smin(ell(abs(x), y, z, [0.23, -0.4, -0.6], [0.32, 0.215, 0.29], -0.25), ell(abs(x), y, z, [0, -0.38, -0.6], [0.12, 0.19, 0.24]), 0.06)
const stem = (x, y, z) => smin(capsule(x, y, z, [0, -0.05, -0.08], [0, -0.64, -0.27], 0.13, 0.075), ell(x, y, z, [0, -0.4, -0.13], [0.155, 0.13, 0.14]), 0.05)
// Waves of one length from every direction add up to a labyrinth, which is what cortical folds look like.
const waves = Array.from({ length: 44 }, () => { const u = R() * 2 - 1, a = R() * 6.2832, m = Math.sqrt(1 - u * u), k = 6.2832 / (0.235 + 0.05 * R()); return [k * m * cos(a), k * u, k * m * sin(a) * 0.86, R() * 6.2832] })
const wave = (x, y, z) => waves.reduce((s, w) => s + cos(x * w[0] + y * w[1] + z * w[2] + w[3]), 0) / Math.sqrt(waves.length / 2)

const WANT = 60000, P = []
for (let tries = 0; P.length < WANT && tries < 4e7; tries++) {
  const x = R() * 1.7 - 0.85, y = R() * 1.6 - 0.72, z = R() * 2.1 - 1.05
  const c = cerebrum(x, y, z), b = cerebellum(x, y, z), s = stem(x, y, z)
  if (c > -0.06 && c < 0.04 && b > 0.01) {
    const g = clamp((abs(wave(x, y, z)) - 0.27) / 0.45, 0, 1) // 0 in a furrow, 1 on top of a fold
    if (g > 0 && abs(c + 0.032 - 0.05 * g) < 0.011 && R() < 0.35 + 0.65 * g) P.push([x, y, z, 0])
  } else if (abs(b + 0.012) < 0.009 && c > 0.012) {
    if (cos((y + 0.1 * z + 0.35 * x * x) * 118) < 0.35) P.push([x, y, z, 1])
  } else if (abs(s + 0.01) < 0.009 && c > 0.01 && b > 0.01 && y > -0.62) P.push([x, y, z, 2])
}
if (P.length < WANT) throw new Error(`only ${P.length} places`)
// Farthest place first, so any number of documents covers the whole brain evenly.
const far = new Float32Array(WANT).fill(9), order = []
let at = 0
for (let i = 0; i < 16000; i++) {
  order.push(at)
  const [a, b, c] = P[at]
  let best = 0, far1 = -1
  far[at] = -1
  for (let j = 0; j < WANT; j++) { if (far[j] < 0) continue; const p = P[j], d = (p[0] - a) ** 2 + (p[1] - b) ** 2 + (p[2] - c) ** 2; if (d < far[j]) far[j] = d; if (far[j] > far1) { far1 = far[j]; best = j } }
  at = best
}
const done = new Set(order)
for (let j = 0; j < WANT; j++) if (!done.has(j)) order.push(j)
const out = new Int16Array(WANT * 4)
order.forEach((j, i) => out.set([...P[j].slice(0, 3).map((v) => Math.round((v / 1.5) * 32767)), P[j][3]], i * 4))
writeFileSync(new URL('../assets/slots.bin', import.meta.url), new Uint8Array(out.buffer))
console.log([0, 1, 2].map((k) => P.filter((p) => p[3] === k).length))
