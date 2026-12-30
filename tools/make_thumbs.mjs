// Draws the small pictures of the constellations from real layouts.
// Usage: node tools/make_thumbs.mjs <address printed by "neuralis-cli serve">
import { writeFileSync } from 'node:fs'
const at = new URL(process.argv[2]), token = at.searchParams.get('t'), N = 420, out = {}
const rpc = async (cmd, args) => (await fetch(`${at.origin}/rpc`, { method: 'POST', headers: { Authorization: `Bearer ${token}` }, body: JSON.stringify({ cmd, args }) })).json()
const all = await rpc('app.state', {}), styles = (all.result ?? all.ok ?? all).styles
for (const style of styles.slice(styles.indexOf('hole'))) {
  const r = await rpc('graph.layout', { style, flat: true }), b = Buffer.from((r.result ?? r.ok ?? r).specks, 'base64'), f = new Float32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length))
  const tile = (i) => [i % 28, Math.floor(i / 28) % 7].map((x) => x + (Math.floor(i / 196) - 0.5) * 0.35)
  const p = style === 'calendar' ? Array.from({ length: N }, (_, i) => tile(i)) : Array.from({ length: N }, (_, i) => Math.floor(((i + 0.5) / N) * (f.length / 4)) * 4).map((i) => [f[i], -f[i + 1]])
  const [w, h] = [0, 1].map((k) => { const v = p.map((q) => q[k]).sort((a, b) => a - b); return [v[4], v[N - 5]] }), s = Math.min(230 / (w[1] - w[0]), 144 / (h[1] - h[0]))
  out[style] = Buffer.from(p.flatMap((q) => [(q[0] - (w[0] + w[1]) / 2) * s + 128, (q[1] - (h[0] + h[1]) / 2) * s + 80].map((x) => Math.max(0, Math.min(255, Math.round(x)))))).toString('base64')
}
writeFileSync(new URL('../ui/src/lib/thumbs.json', import.meta.url), JSON.stringify(out, null, 1) + '\n')
console.log(Object.keys(out).length, 'pictures')
