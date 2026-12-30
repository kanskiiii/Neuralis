export interface Line { t: ' ' | '+' | '-' | '…'; s: string; a?: number; b?: number }
/** Line diff (Myers-style LCS on the changed middle), folding long unchanged stretches. */
export function diff(a: string, b: string, around = 3): Line[] {
  const A = a.split('\n'), B = b.split('\n')
  let s = 0
  while (s < A.length && s < B.length && A[s] === B[s]) s++
  let e = 0
  while (e < A.length - s && e < B.length - s && A[A.length - 1 - e] === B[B.length - 1 - e]) e++
  const x = A.slice(s, A.length - e), y = B.slice(s, B.length - e), out: Line[] = []
  A.slice(0, s).forEach((l, i) => out.push({ t: ' ', s: l, a: i + 1, b: i + 1 }))
  if (x.length * y.length > 4e6) {
    // Too different to align cheaply: show it as replaced.
    x.forEach((l, i) => out.push({ t: '-', s: l, a: s + i + 1 })); y.forEach((l, i) => out.push({ t: '+', s: l, b: s + i + 1 }))
  } else {
    const w = y.length + 1, L = new Uint32Array((x.length + 1) * w)
    for (let i = x.length - 1; i >= 0; i--) for (let j = y.length - 1; j >= 0; j--) L[i * w + j] = x[i] === y[j] ? L[(i + 1) * w + j + 1] + 1 : Math.max(L[(i + 1) * w + j], L[i * w + j + 1])
    let i = 0, j = 0
    while (i < x.length || j < y.length) {
      if (i < x.length && j < y.length && x[i] === y[j]) out.push({ t: ' ', s: x[i], a: s + ++i, b: s + ++j })
      else if (i < x.length && (j >= y.length || L[(i + 1) * w + j] >= L[i * w + j + 1])) out.push({ t: '-', s: x[i], a: s + ++i })
      else out.push({ t: '+', s: y[j], b: s + ++j })
    }
  }
  for (let k = 0; k < e; k++) out.push({ t: ' ', s: A[A.length - e + k], a: A.length - e + k + 1, b: B.length - e + k + 1 })
  const keep = new Uint8Array(out.length)
  out.forEach((l, i) => { if (l.t !== ' ') for (let k = Math.max(0, i - around); k <= Math.min(out.length - 1, i + around); k++) keep[k] = 1 })
  const r: Line[] = []
  for (let i = 0; i < out.length; i++) {
    if (keep[i]) r.push(out[i])
    else { let n = 0; while (i < out.length && !keep[i]) { n++; i++ } i--; r.push({ t: '…', s: `${n} unchanged lines` }) }
  }
  return r
}
