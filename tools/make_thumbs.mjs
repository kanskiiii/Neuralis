// Draws the small pictures of the styles from real arrangements.
// Usage: node tools/make_thumbs.mjs <address printed by "neuralis-cli serve">
import { writeFileSync } from 'node:fs'
const at = new URL(process.argv[2]), token = at.searchParams.get('t'), N = 420, out = {}
const rpc = async (cmd, args) => (await fetch(`${at.origin}/rpc`, { method: 'POST', headers: { Authorization: `Bearer ${token}` }, body: JSON.stringify({ cmd, args }) })).json()
const all = await rpc('app.state', {}), graph = await rpc('graph.get', {}), of = (r) => r.result ?? r.ok ?? r
const subject = new Map(of(graph).nodes?.map((n) => Array.isArray(n) ? [n[0], n] : [n.id, n]))
for (const style of [...of(all).styles.filter((s) => s !== 'minimal'), 'plot']) {
  const r = of(await rpc('graph.layout', { style: style === 'plot' ? 'ridge' : style, flat: true })), b = Buffer.from(r.pos, 'base64'), f = new Float32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length))
  const files = r.ids.flatMap((id, i) => (id > 0 ? [i * 3] : [])), p = Array.from({ length: N }, (_, i) => files[Math.floor(((i + 0.5) / N) * files.length)]).map((i) => [f[i], -f[i + 1]])
  const [w, h] = [0, 1].map((k) => { const v = p.map((q) => q[k]).sort((a, b) => a - b); return [v[4], v[N - 5]] }), s = Math.min(230 / (w[1] - w[0]), 144 / (h[1] - h[0]))
  out[style] = Buffer.from(p.flatMap((q) => [(q[0] - (w[0] + w[1]) / 2) * s + 128, (q[1] - (h[0] + h[1]) / 2) * s + 80].map((x) => Math.max(0, Math.min(255, Math.round(x)))))).toString('base64')
}
writeFileSync(new URL('../ui/src/lib/thumbs.json', import.meta.url), JSON.stringify(out, null, 1) + '\n')
console.log(Object.keys(out).length, 'pictures')
