/** How much light reaches each document, 0 to 1. `pos` holds four values per node. `skip` marks nodes that take no part, such as folders. */
export function shade(pos: Float32Array, skip: Uint8Array, res: number): Float32Array {
  const n = skip.length, lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity]
  let used = 0
  for (let i = 0; i < n; i++) if (!skip[i]) { used++; for (let k = 0; k < 3; k++) { const v = pos[i * 4 + k]; if (v < lo[k]) lo[k] = v; if (v > hi[k]) hi[k] = v } }
  const light = new Float32Array(n).fill(1)
  if (!used) return light
  const span = Math.max(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2], 0.12)
  // The softer the field, the more neighbouring documents flow together. Sparse vaults need more of it.
  const gap = Math.cbrt(((hi[0] - lo[0] + 0.05) * (hi[1] - lo[1] + 0.05) * (hi[2] - lo[2] + 0.05)) / used)
  const soft = Math.min(span * 0.16, Math.max(gap * 0.7, (span / res) * 1.5)), pad = soft * 3, cell = (span + pad * 2) / res
  const D = [0, 1, 2].map((k) => Math.max(6, Math.ceil((hi[k] - lo[k] + pad * 2) / cell) + 1)), [X, Y, Z] = D, N = X * Y * Z, XY = X * Y
  const V = new Float32Array(N)
  for (let i = 0; i < n; i++) {
    if (skip[i]) continue
    const g = [0, 1, 2].map((k) => (pos[i * 4 + k] - lo[k] + pad) / cell), b = g.map(Math.floor), f = g.map((v, k) => v - b[k])
    for (let c = 0; c < 8; c++) {
      const w = (c & 1 ? f[0] : 1 - f[0]) * (c & 2 ? f[1] : 1 - f[1]) * (c & 4 ? f[2] : 1 - f[2]), o = b[0] + (c & 1) + (b[1] + ((c >> 1) & 1)) * X + (b[2] + (c >> 2)) * XY
      V[o] += w
    }
  }
  // Three box blurs per axis come very close to a Gaussian and cost the same for any width.
  const r = Math.max(1, Math.round((soft / cell) * 0.9)), line = new Float32Array(Math.max(X, Y, Z))
  for (let pass = 0; pass < 3; pass++) for (const [len, step, a, sa, b, sb] of [[X, 1, Y, X, Z, XY], [Y, X, X, 1, Z, XY], [Z, XY, X, 1, Y, X]]) {
    for (let i = 0; i < a; i++) for (let j = 0; j < b; j++) {
      const o = i * sa + j * sb
      let s = 0
      for (let k = 0; k < len; k++) line[k] = V[o + k * step]
      for (let k = 0; k <= r && k < len; k++) s += line[k]
      for (let k = 0; k < len; k++) { V[o + k * step] = s / (2 * r + 1); if (k + r + 1 < len) s += line[k + r + 1]; if (k - r >= 0) s -= line[k - r] }
    }
  }
  const at = (x: number, y: number, z: number) => {
    const a = Math.min(X - 2, Math.max(0, Math.floor(x))), b = Math.min(Y - 2, Math.max(0, Math.floor(y))), c = Math.min(Z - 2, Math.max(0, Math.floor(z))), u = x - a, v = y - b, w = z - c, o = a + b * X + c * XY
    const m = (p: number, q: number, t: number) => p + (q - p) * t
    return m(m(m(V[o], V[o + 1], u), m(V[o + X], V[o + X + 1], u), v), m(m(V[o + XY], V[o + XY + 1], u), m(V[o + XY + X], V[o + XY + X + 1], u), v), w)
  }
  const grid = (i: number) => [0, 1, 2].map((k) => (pos[i * 4 + k] - lo[k] + pad) / cell)
  const own: number[] = []
  for (let i = 0; i < n; i++) if (!skip[i]) own.push(at(...(grid(i) as [number, number, number])))
  const sorted = Float32Array.from(own).sort(), typical = sorted[sorted.length >> 1] || 1
  // Shadow: how much lies between a document and the light above it.
  for (let i = 0; i < n; i++) {
    const g = grid(i), step = Math.max(1, (span / cell) * 0.045)
    let s = 0
    for (let k = 1; k <= 12; k++) { const x = g[0] + 0.28 * k * step, y = g[1] + 0.93 * k * step, z = g[2] + 0.22 * k * step; if (x < 0 || y < 0 || z < 0 || x > X - 1 || y > Y - 1 || z > Z - 1) break; s += at(x, y, z) }
    light[i] = Math.exp((-s / typical) * 0.17)
  }
  return light
}
