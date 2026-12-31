// Finds the part of a note that a link names: "#Heading" or "#^block".
/** Headings and links to them are compared without marks, extra spaces and capitals. */
export const plain = (s: string) => s.replace(/\[\[(?:[^\]|]*\|)?([^\]]*)\]\]/g, '$1').replace(/[#|^:[\]*_`%$\\]/g, ' ').replace(/\s+/g, ' ').trim()
export const norm = (s: string) => plain(s).toLowerCase()
export interface Mark { line: number; depth: number; name: string }
/** All headings (depth 1 to 6) and named blocks (depth 0) of a note. */
export function marks(text: string): Mark[] {
  const out: Mark[] = []
  let fence = '', top = /^---\s*$/.test(text.split('\n', 1)[0])
  text.split('\n').forEach((l, line) => {
    if (top) { if (line && /^---\s*$/.test(l)) top = false; return }
    const f = /^\s*(```+|~~~+)/.exec(l)?.[1]
    if (f) { if (!fence) fence = f; else if (f.startsWith(fence)) fence = ''; return }
    if (fence) return
    const h = /^ {0,3}(#{1,6})\s+(.+?)\s*#*\s*$/.exec(l), b = /(?:^|\s)\^([A-Za-z0-9-]+)\s*$/.exec(l)
    if (h) out.push({ line, depth: h[1].length, name: h[2] })
    else if (b) out.push({ line, depth: 0, name: b[1] })
  })
  return out
}
const find = (list: Mark[], at: string) => { const k = at.split('#').pop()!; return k[0] === '^' ? list.find((m) => !m.depth && m.name.toLowerCase() === k.slice(1).toLowerCase()) : list.find((m) => m.depth && norm(m.name) === norm(k)) }
/** The number of the line a link leads to, or -1. */
export const line = (text: string, at: string) => find(marks(text), at)?.line ?? -1
/** The text under a heading up to the next one of its kind, or the block with a name. */
export function part(text: string, at: string): string {
  const all = marks(text), m = find(all, at), lines = text.split('\n')
  if (!m) return ''
  if (m.depth) return lines.slice(m.line, all.find((x) => x.line > m.line && x.depth && x.depth <= m.depth)?.line).join('\n')
  const blank = (i: number) => !lines[i]?.trim() || /^( {0,3}#{1,6}\s|---\s*$)/.test(lines[i]), item = /^(\s*)(?:[-*+]|\d+[.)])\s/
  let a = m.line, z = m.line
  if (/^\s*\^/.test(lines[a])) { a--; while (a > 0 && blank(a)) a-- } // the name stands alone below its block
  const li = item.exec(lines[a])
  if (li) while (!blank(z + 1) && z + 1 < lines.length && /^\s*/.exec(lines[z + 1])![0].length > li[1].length) z++
  else { while (a > 0 && !blank(a - 1) && !item.test(lines[a])) a--; while (z + 1 < lines.length && !blank(z + 1)) z++ }
  return lines.slice(a, z + 1).join('\n')
}
