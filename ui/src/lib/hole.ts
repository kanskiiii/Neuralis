import { st } from './state.svelte'
/** Marks the part of a page that stays free for the live brain behind it. */
export function hole(el: HTMLElement, on: boolean) {
  const f = () => { const r = el.getBoundingClientRect(); if (on && r.width) st.hole = { l: r.left, t: r.top + 8, r: innerWidth - r.right, b: innerHeight - r.bottom + 8 } }
  const o = new ResizeObserver(f), off = () => { if (on) st.hole = null }
  o.observe(el)
  addEventListener('resize', f)
  setTimeout(f, 450) // panels have finished sliding
  return { update(v: boolean) { if (on && !v) st.hole = null; on = v; f(); setTimeout(f, 450) }, destroy() { off(); o.disconnect(); removeEventListener('resize', f) } }
}
