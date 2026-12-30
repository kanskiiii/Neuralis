// Liquid glass: bends what is behind the rim of a panel, the way a thick pane does.
// The bend is computed for the exact size and corner of each element and handed to an SVG filter.
let n = 0
/** The picture that tells the filter how far to bend, kept for the sizes panels come back to. */
const made = new Map<string, Promise<string>>()
function bend(w: number, h: number, r: number, bz: number) {
  const key = [w, h, r, bz].join()
  let url = made.get(key)
  if (url) return url
  // It is soft, so a coarse one is enough. Kept away from the graphics card, which would stand still to hand it back.
  const k = w * h > 160000 ? 0.34 : 0.6, cw = Math.ceil(w * k), ch = Math.ceil(h * k), c = new OffscreenCanvas(cw, ch), g = c.getContext('2d', { willReadFrequently: true })!, im = g.createImageData(cw, ch)
  im.data.fill(128)
  for (let y = 0; y < ch; y++) for (let x = 0; x < cw; x++) {
    const i = (y * cw + x) * 4
    im.data[i + 3] = 255
    if (x === Math.ceil(bz * k) + 1 && y > bz * k + 1 && y < ch - bz * k - 2) { for (; x < cw - bz * k - 2; x++) im.data[(y * cw + x) * 4 + 3] = 255; x--; continue } // nothing bends in the middle
    const px = x / k + 0.5 - w / 2, py = y / k + 0.5 - h / 2, qx = Math.abs(px) - w / 2 + r, qy = Math.abs(py) - h / 2 + r
    const ox = Math.max(qx, 0), oy = Math.max(qy, 0), l = Math.hypot(ox, oy), d = -(Math.min(Math.max(qx, qy), 0) + l - r) // depth inside the edge
    let nx = 0, ny = 0
    if (l > 0) { nx = ox / l; ny = oy / l } else if (qx > qy) nx = 1; else ny = 1
    const m = d < bz ? (1 - d / bz) ** 2.4 : 0
    im.data[i] = 128 - Math.sign(px) * nx * m * 127
    im.data[i + 1] = 128 - Math.sign(py) * ny * m * 127
  }
  g.putImageData(im, 0, 0)
  url = c.convertToBlob().then((b) => new Promise<string>((ok) => { const fr = new FileReader(); fr.onload = () => ok(fr.result as string); fr.readAsDataURL(b) }))
  if (made.size > 60) made.delete(made.keys().next().value!)
  made.set(key, url)
  return url
}
const svg = () => {
  let s = document.getElementById('lenses') as unknown as SVGSVGElement
  if (!s) {
    s = document.createElementNS('http://www.w3.org/2000/svg', 'svg')
    s.id = 'lenses'
    s.setAttribute('style', 'position:absolute;width:0;height:0;overflow:hidden')
    document.body.append(s)
  }
  return s
}
export function lens(el: HTMLElement, o: { depth?: number; bezel?: number; blur?: number } = {}) {
  const id = `lens${++n}`, f = document.createElementNS('http://www.w3.org/2000/svg', 'filter')
  f.id = id
  f.setAttribute('color-interpolation-filters', 'sRGB')
  svg().append(f)
  let t = 0, last = ''
  const draw = () => {
    const w = Math.round(el.offsetWidth), h = Math.round(el.offsetHeight)
    if (!w || !h || document.documentElement.dataset.glass !== 'liquid') return void el.style.removeProperty('--lens')
    if (last === `${w}x${h}`) return void el.style.setProperty('--lens', `url(#${id})`)
    last = `${w}x${h}`
    const r = Math.min(parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0, w / 2, h / 2), bz = Math.min(o.bezel ?? 22, Math.min(w, h) / 2)
    void bend(w, h, r, bz).then((url) => {
      if (last !== `${w}x${h}`) return // it has another size by now
      const s = o.depth ?? 46
      // Blue bends a little more than red, which gives the rim its faint colour fringe.
      f.setAttribute('x', '0'); f.setAttribute('y', '0'); f.setAttribute('width', '100%'); f.setAttribute('height', '100%')
      const one = (sc: number, m: string, out: string) => `<feDisplacementMap in="b" in2="m" scale="${sc}" xChannelSelector="R" yChannelSelector="G" result="d${out}"/><feColorMatrix in="d${out}" values="${m}" result="${out}"/>`
      f.innerHTML = `<feImage href="${url}" x="0" y="0" width="${w}" height="${h}" preserveAspectRatio="none" result="m"/><feGaussianBlur in="SourceGraphic" stdDeviation="${o.blur ?? 5}" result="b"/>` +
        (w * h < 140000 ? one(s, '1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0', 'r') + one(s * 1.07, '0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0', 'g') + one(s * 1.14, '0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0', 'bl') + '<feBlend in="r" in2="g" mode="screen" result="rg"/><feBlend in="rg" in2="bl" mode="screen"/>'
          : `<feDisplacementMap in="b" in2="m" scale="${s}" xChannelSelector="R" yChannelSelector="G"/>`)
      el.style.setProperty('--lens', `url(#${id})`)
    })
  }
  const soon = () => { clearTimeout(t); t = window.setTimeout(draw, 90) }
  const ro = new ResizeObserver(soon), mo = new MutationObserver(() => { last = ''; soon() })
  ro.observe(el)
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-glass'] })
  return { destroy() { ro.disconnect(); mo.disconnect(); f.remove() } }
}
