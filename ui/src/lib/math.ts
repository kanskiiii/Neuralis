// LaTeX to MathML. The window draws MathML by itself, so formulas need no library, no fonts and no internet.
const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
const list = (s: string) => Object.fromEntries(s.trim().split(/\s+/).map((x) => x.split('=') as [string, string]))

/** Letters and signs that stand for themselves. */
const LETTER = list(`alpha=α beta=β gamma=γ delta=δ epsilon=ϵ varepsilon=ε zeta=ζ eta=η theta=θ vartheta=ϑ iota=ι kappa=κ varkappa=ϰ lambda=λ mu=μ nu=ν xi=ξ omicron=ο pi=π varpi=ϖ rho=ρ varrho=ϱ sigma=σ varsigma=ς tau=τ upsilon=υ phi=ϕ varphi=φ chi=χ psi=ψ omega=ω
  Gamma=Γ Delta=Δ Theta=Θ Lambda=Λ Xi=Ξ Pi=Π Sigma=Σ Upsilon=Υ Phi=Φ Psi=Ψ Omega=Ω hbar=ℏ ell=ℓ Re=ℜ Im=ℑ aleph=ℵ beth=ℶ wp=℘ imath=ı jmath=ȷ infty=∞ emptyset=∅ varnothing=∅ partial=∂ nabla=∇ angle=∠ triangle=△ square=□ Box=□ blacksquare=■ checkmark=✓ degree=° top=⊤ bot=⊥ complement=∁ clubsuit=♣ diamondsuit=♢ heartsuit=♡ spadesuit=♠ sharp=♯ flat=♭ natural=♮ dagger=† ddagger=‡ S=§ P=¶ pounds=£ euro=€ ldots=… dots=… cdots=⋯ dotsc=… dotsb=⋯ vdots=⋮ ddots=⋱`)
const SIGN = list(`pm=± mp=∓ times=× div=÷ cdot=⋅ ast=∗ star=⋆ circ=∘ bullet=∙ oplus=⊕ ominus=⊖ otimes=⊗ oslash=⊘ odot=⊙ wedge=∧ land=∧ vee=∨ lor=∨ cap=∩ cup=∪ sqcap=⊓ sqcup=⊔ uplus=⊎ setminus=∖ smallsetminus=∖ amalg=⨿ wr=≀ diamond=⋄ ltimes=⋉ rtimes=⋊
  le=≤ leq=≤ leqslant=⩽ ge=≥ geq=≥ geqslant=⩾ ll=≪ gg=≫ ne=≠ neq=≠ equiv=≡ sim=∼ simeq=≃ approx=≈ approxeq=≊ cong=≅ propto=∝ doteq=≐ asymp=≍ prec=≺ succ=≻ preceq=⪯ succeq=⪰ lesssim=≲ gtrsim=≳ triangleq=≜ coloneqq=≔ parallel=∥ nparallel=∦ perp=⊥ mid=∣ nmid=∤ models=⊨ vdash=⊢ dashv=⊣ vDash=⊨ bowtie=⋈ smile=⌣ frown=⌢
  in=∈ notin=∉ ni=∋ subset=⊂ supset=⊃ subseteq=⊆ supseteq=⊇ subsetneq=⊊ supsetneq=⊋ nsubseteq=⊈ sqsubseteq=⊑ sqsupseteq=⊒ forall=∀ exists=∃ nexists=∄ neg=¬ lnot=¬ therefore=∴ because=∵ colon=:
  to=→ rightarrow=→ leftarrow=← gets=← uparrow=↑ downarrow=↓ updownarrow=↕ leftrightarrow=↔ Rightarrow=⇒ Leftarrow=⇐ Uparrow=⇑ Downarrow=⇓ Leftrightarrow=⇔ iff=⟺ implies=⟹ impliedby=⟸ mapsto=↦ longmapsto=⟼ longrightarrow=⟶ longleftarrow=⟵ longleftrightarrow=⟷ Longrightarrow=⟹ Longleftarrow=⟸ Longleftrightarrow=⟺ hookrightarrow=↪ hookleftarrow=↩ rightharpoonup=⇀ rightharpoondown=⇁ leftharpoonup=↼ rightleftharpoons=⇌ leftrightarrows=⇆ rightrightarrows=⇉ nearrow=↗ searrow=↘ swarrow=↙ nwarrow=↖ rightsquigarrow=⇝ leadsto=⇝ nrightarrow=↛
  surd=√ prime=′ backslash=∖`)
const FENCE = list(`{={ }=} |=‖ lbrace={ rbrace=} langle=⟨ rangle=⟩ lceil=⌈ rceil=⌉ lfloor=⌊ rfloor=⌋ lvert=| rvert=| vert=| lVert=‖ rVert=‖ Vert=‖ lbrack=[ rbrack=] ulcorner=⌜ urcorner=⌝`)
const BIG = list(`sum=∑ prod=∏ coprod=∐ bigcup=⋃ bigcap=⋂ bigoplus=⨁ bigotimes=⨂ bigodot=⨀ bigvee=⋁ bigwedge=⋀ biguplus=⨄ bigsqcup=⨆`)
const INT = list(`int=∫ iint=∬ iiint=∭ oint=∮ oiint=∯`)
const NAMES = new Set('arccos arcsin arctan arg cos cosh cot coth csc deg dim exp hom ker lg ln log sec sin sinh tan tanh sgn'.split(' ')), LIMITS = new Set('lim limsup liminf max min sup inf det gcd Pr argmax argmin'.split(' '))
const ACCENT = list(`hat=^ widehat=^ check=ˇ tilde=~ widetilde=~ acute=´ grave=\` dot=˙ ddot=¨ dddot=⃛ breve=˘ bar=¯ vec=→ mathring=˚ overline=‾ overrightarrow=→ overleftarrow=← overleftrightarrow=↔ overbrace=⏞`)
const UNDER = list(`underline=_ underbrace=⏟ underrightarrow=→ underleftarrow=←`)
const SPACE: Record<string, number> = { ',': 0.167, ':': 0.222, '>': 0.222, ';': 0.278, '!': -0.167, ' ': 0.25, quad: 1, qquad: 2, enspace: 0.5, thinspace: 0.167 }
/** Letter styles are separate characters in Unicode: the place of A, a and 0, and the few letters that were there before. */
const STYLE: Record<string, [number, number, number, Record<string, string>?]> = {
  bf: [0x1d400, 0x1d41a, 0x1d7ce], bb: [0x1d538, 0x1d552, 0x1d7d8, list('C=ℂ H=ℍ N=ℕ P=ℙ Q=ℚ R=ℝ Z=ℤ')], cal: [0x1d49c, 0x1d4b6, 0, list('B=ℬ E=ℰ F=ℱ H=ℋ I=ℐ L=ℒ M=ℳ R=ℛ e=ℯ g=ℊ o=ℴ')],
  frak: [0x1d504, 0x1d51e, 0, list('C=ℭ H=ℌ I=ℑ R=ℜ Z=ℨ')], sf: [0x1d5a0, 0x1d5ba, 0x1d7e2], tt: [0x1d670, 0x1d68a, 0x1d7f6], bi: [0x1d468, 0x1d482, 0x1d7ce],
}
const FONT: Record<string, string> = { mathbf: 'bf', textbf: 'bf', bf: 'bf', boldsymbol: 'bi', bm: 'bi', mathbb: 'bb', Bbb: 'bb', mathcal: 'cal', mathscr: 'cal', cal: 'cal', mathfrak: 'frak', mathsf: 'sf', mathtt: 'tt', mathrm: 'rm', rm: 'rm', mathit: 'it', mathnormal: 'it' }
const styled = (s: string, f: string) => { const [A, a, n, own] = STYLE[f] ?? []; return A ? [...s].map((c) => own?.[c] ?? (/[A-Z]/.test(c) ? String.fromCodePoint(A + c.charCodeAt(0) - 65) : /[a-z]/.test(c) ? String.fromCodePoint(a! + c.charCodeAt(0) - 97) : /\d/.test(c) && n ? String.fromCodePoint(n + +c) : c)).join('') : s }
const EDGE: Record<string, [string, string]> = { matrix: ['', ''], pmatrix: ['(', ')'], bmatrix: ['[', ']'], Bmatrix: ['{', '}'], vmatrix: ['|', '|'], Vmatrix: ['‖', '‖'], smallmatrix: ['', ''], cases: ['{', ''], rcases: ['', '}'] }
const ROWS = /^(align|aligned|alignat|alignedat|gather|gathered|equation|split|multline|eqnarray|array)\*?$/

const row = (x: string[]) => (x.length === 1 ? x[0] : `<mrow>${x.join('')}</mrow>`)
const op = (c: string, more = '') => `<mo${more}>${esc(c)}</mo>`

class Reader {
  t: string[]
  i = 0
  font = ''
  depth = 0
  block: boolean
  constructor(tex: string, block: boolean) { this.block = block; this.t = tex.replace(/(^|[^\\])%.*$/gm, '$1').match(/\\(?:[A-Za-z]+\*?|[\s\S])|\d+(?:[.,]\d+)*|\s+|[\s\S]/gu) ?? [] }
  get peek() { while (/^\s/.test(this.t[this.i] ?? '')) this.i++; return this.t[this.i] }
  next() { const c = this.peek; this.i++; return c }
  /** The text of a group exactly as written, for \text{…} and names. */
  raw(): string {
    if (this.peek !== '{') return this.next() ?? ''
    let d = 0, s = ''
    for (; this.i < this.t.length; this.i++) { const c = this.t[this.i]; if (c === '{' && d++ === 0) continue; if (c === '}' && --d === 0) { this.i++; break } s += c }
    return s
  }
  /** Everything up to one of the given ends, which stays unread. */
  until(...ends: string[]): string[] {
    const out: string[] = [], font = this.font
    if (++this.depth > 60) throw new Error('This formula is nested too deeply')
    while (this.peek !== undefined && !ends.includes(this.peek)) {
      if (this.peek === '}') throw new Error('There is a } too many')
      const x = this.scripts()
      if (x) out.push(x)
    }
    this.depth--
    this.font = font
    if (this.peek === undefined && !ends.includes('')) throw new Error(ends[0] === '}' ? 'A } is missing' : `${ends[0]} is missing`)
    return out
  }
  arg(): string {
    if (this.peek === undefined) throw new Error('Something is missing at the end')
    if (/^\d./.test(this.peek)) this.t.splice(this.i, 1, this.peek[0], this.peek.slice(1)) // \frac12 is one half, x^10 is x¹0
    if (this.peek !== '{') return this.atom() || '<mrow></mrow>'
    this.i++
    const x = this.until('}')
    this.i++
    return row(x)
  }
  opt() { if (this.peek !== '[') return ''; this.i++; const x = this.until(']'); this.i++; return row(x) }
  /** One thing with what stands above and below it. */
  scripts(): string {
    const at = this.peek
    let base = at === '^' || at === '_' ? '<mrow></mrow>' : this.atom(), sub = '', sup = '', limits = !!at && (LIMITS.has(at.slice(1)) || (this.block && (at.slice(1) in BIG))) || /^\\(overbrace|underbrace|operatorname\*)$/.test(at ?? ''), prime = ''
    for (;;) {
      const c = this.peek
      if (c === '\\limits' || c === '\\nolimits') { limits = c === '\\limits'; this.i++ }
      else if (c === "'") { prime += '′'; this.i++ }
      else if (c === '_' && !sub) { this.i++; sub = this.arg() }
      else if (c === '^' && !sup) { this.i++; sup = this.arg() }
      else break
    }
    if (prime) sup = sup ? `<mrow>${op(prime)}${sup}</mrow>` : op(prime)
    if (!sub && !sup) return base
    const [a, b] = limits ? ['munder', 'mover'] : ['msub', 'msup']
    return sub && sup ? `<${a}${limits ? 'over' : 'sup'}>${base}${sub}${sup}</${a}${limits ? 'over' : 'sup'}>` : sub ? `<${a}>${base}${sub}</${a}>` : `<${b}>${base}${sup}</${b}>`
  }
  fence(): string { const c = this.next() ?? ''; return c === '.' ? '' : c[0] === '\\' ? (FENCE[c.slice(1)] ?? SIGN[c.slice(1)] ?? '') : c === '<' ? '⟨' : c === '>' ? '⟩' : c }
  table(env: string): string {
    const cols = env.startsWith('array') ? this.raw().replace(/[^lcr]/g, '') : '', [a, z] = EDGE[env.replace('*', '')] ?? ['', '']
    if (/^align(ed)?at/.test(env)) this.raw()
    const pairs = /align|split|eqnarray/.test(env), rows: string[] = []
    let cells: string[] = []
    const cell = (x: string[]) => { const k = cells.length, side = cols[k] ? { l: 'left', c: 'center', r: 'right' }[cols[k]] : pairs ? (k % 2 ? 'left' : 'right') : /cases/.test(env) ? 'left' : 'center'; cells.push(`<mtd style="text-align:${side}${pairs ? `;padding:.25em ${k % 2 ? '.9em .25em 0' : '0 .25em 0'}` : ''}">${x.join('')}</mtd>`) }
    for (;;) {
      cell(this.until('&', '\\\\', '\\cr', '\\end'))
      const c = this.next()
      if (c === '&') continue
      if (!(c === '\\end' && rows.length && cells.length === 1 && /><\/mtd>$/.test(cells[0]))) rows.push(`<mtr>${cells.join('')}</mtr>`)
      cells = []
      if (c === '\\end') break
      if (this.peek === '[') { this.i++; while (this.next() !== ']' && this.i < this.t.length); }
    }
    if (this.raw() !== env) throw new Error(`\\end{${env}} is missing`)
    const t = `<mtable${pairs || /gather/.test(env) ? ' displaystyle="true"' : ''}>${rows.join('')}</mtable>`
    return a || z ? `<mrow>${a ? op(a, ' fence="true" stretchy="true"') : ''}${t}${z ? op(z, ' fence="true" stretchy="true"') : ''}</mrow>` : t
  }
  atom(): string {
    const c = this.next()
    if (c === undefined) return ''
    if (c === '{') { const x = this.until('}'); this.i++; return `<mrow>${x.join('')}</mrow>` }
    if (/^\d/.test(c)) return `<mn>${styled(c, this.font)}</mn>`
    if (c === '~') return '<mspace width=".25em"></mspace>'
    if (c === '&') return ''
    if (c === '-') return op('−')
    if (c === '*') return op('∗')
    if (/^[()[\]|]$/.test(c)) return op(c, ' stretchy="false"')
    if (/^\p{L}$/u.test(c)) return this.font === 'rm' ? `<mi mathvariant="normal">${c}</mi>` : `<mi>${styled(c, this.font)}</mi>`
    if (c[0] !== '\\') return op(c)
    const n = c.slice(1)
    if (LETTER[n]) return `<mi${/^[A-Z]|infty|partial|dots|empty|nothing/.test(n) ? ' mathvariant="normal"' : ''}>${LETTER[n]}</mi>`
    if (SIGN[n]) return op(SIGN[n])
    if (BIG[n]) return op(BIG[n], ' largeop="true" movablelimits="false"')
    if (INT[n]) return op(INT[n], ' largeop="true"')
    if (FENCE[n]) return op(FENCE[n], ' stretchy="false"')
    if (/^[%$#&_]$/.test(n)) return `<mi mathvariant="normal">${esc(n)}</mi>`
    if (n in SPACE || /^\s$/.test(n)) return `<mspace width="${SPACE[n] ?? 0.25}em"></mspace>`
    if (NAMES.has(n) || LIMITS.has(n)) return `<mrow><mi mathvariant="normal">${n.replace(/^(lim)(sup|inf)$|^(arg)(max|min)$/, (_, a, b, d, e) => `${a ?? d} ${b ?? e}`)}</mi>${this.peek === '(' || this.peek === '^' || this.peek === '_' || this.peek === undefined || this.peek === '}' ? '' : '<mspace width=".167em"></mspace>'}</mrow>`
    if (ACCENT[n]) return `<mover${/over|wide/.test(n) ? '' : ' accent="true"'}>${this.arg()}${op(ACCENT[n], /over|wide/.test(n) ? ' stretchy="true"' : ' stretchy="false"')}</mover>`
    if (UNDER[n]) return `<munder>${this.arg()}${op(UNDER[n], ' stretchy="true"')}</munder>`
    if (FONT[n]) {
      const was = this.font
      this.font = FONT[n]
      if (/^(bf|rm|cal)$/.test(n)) return '' // lasts until the group ends
      const x = this.arg()
      this.font = was
      return x
    }
    switch (n) {
      case 'frac': case 'dfrac': case 'tfrac': case 'cfrac': { const f = `<mfrac>${this.arg()}${this.arg()}</mfrac>`; return n === 'frac' ? f : `<mstyle displaystyle="${n !== 'tfrac'}">${f}</mstyle>` }
      case 'binom': case 'dbinom': case 'tbinom': return `<mrow>${op('(', ' stretchy="true"')}<mfrac linethickness="0">${this.arg()}${this.arg()}</mfrac>${op(')', ' stretchy="true"')}</mrow>`
      case 'sqrt': { const r = this.opt(), x = this.arg(); return r ? `<mroot>${x}${r}</mroot>` : `<msqrt>${x}</msqrt>` }
      case 'text': case 'textrm': case 'mbox': case 'textit': case 'textsf': return `<mtext>${esc(this.raw()).replace(/^\s|\s$/g, '\u00a0')}</mtext>`
      case 'operatorname': case 'operatorname*': return `<mi mathvariant="normal">${esc(this.raw().replace(/\\[,;: ]/g, ' '))}</mi>`
      case 'left': {
        const a = this.fence(), parts: string[] = []
        for (;;) { parts.push(...this.until('\\right', '\\middle')); if (this.next() === '\\right') break; parts.push(op(this.fence(), ' stretchy="true"')) }
        const z = this.fence()
        return `<mrow>${a && op(a, ' fence="true" stretchy="true"')}${parts.join('')}${z && op(z, ' fence="true" stretchy="true"')}</mrow>`
      }
      case 'begin': { const env = this.raw(); if (env.replace('*', '') in EDGE || ROWS.test(env)) return this.table(env); throw new Error(`\\begin{${env}} is not known`) }
      case 'not': { const x = this.atom(); return x.replace(/<\/(mo|mi)>$/, '̸</$1>') }
      case 'overset': case 'stackrel': { const a = this.arg(); return `<mover>${this.arg()}${a}</mover>` }
      case 'underset': { const a = this.arg(); return `<munder>${this.arg()}${a}</munder>` }
      case 'xrightarrow': case 'xleftarrow': { const u = this.opt(), o = this.arg(), m = op(n[1] === 'r' ? '→' : '←', ' stretchy="true"'); return u ? `<munderover>${m}${u}${o}</munderover>` : `<mover>${m}${o}</mover>` }
      case 'pmod': return `<mrow><mspace width=".5em"></mspace>${op('(')}<mi mathvariant="normal">mod</mi><mspace width=".25em"></mspace>${this.arg()}${op(')')}</mrow>`
      case 'bmod': case 'mod': return '<mrow><mspace width=".22em"></mspace><mi mathvariant="normal">mod</mi><mspace width=".22em"></mspace></mrow>'
      case 'boxed': case 'fbox': return `<mrow style="border:1px solid;padding:.25em .4em">${this.arg()}</mrow>`
      case 'phantom': case 'hphantom': case 'vphantom': return `<mphantom>${this.arg()}</mphantom>`
      case 'color': case 'textcolor': { const k = this.raw(); return `<mrow${/^#?\w+$/.test(k) ? ` style="color:${k}"` : ''}>${n === 'color' ? this.until('}', '').join('') : this.arg()}</mrow>` }
      case 'tag': case 'tag*': return `<mspace width="2em"></mspace><mtext>(${esc(this.raw())})</mtext>`
      case 'label': this.raw(); return ''
      case 'displaystyle': case 'textstyle': case 'scriptstyle': return `<mstyle displaystyle="${n[0] === 'd'}"${n[0] === 's' ? ' scriptlevel="1"' : ''}>${this.until('}', '&', '\\\\', '\\end', '\\right', '').join('')}</mstyle>`
      case 'nonumber': case 'notag': case 'hline': return ''
      case '\\': return '<mspace linebreak="newline"></mspace>'
    }
    if (/^[bB]igg?[lrm]?$/.test(n)) { const s = { big: 1.2, Big: 1.8, bigg: 2.4, Bigg: 3 }[n.replace(/[lrm]$/, '')]; return op(this.fence(), ` stretchy="true" symmetric="true" minsize="${s}em" maxsize="${s}em"`) }
    throw new Error(`${c} is not known`)
  }
}
/** A formula as MathML. What cannot be read is shown as it was written, with the reason. */
export function math(tex: string, block = false): string {
  try {
    // Lines without an environment are set below each other, as in Obsidian.
    const src = block && /\\\\/.test(tex) && !/\\begin/.test(tex) ? `\\begin{gathered}${tex}\\end{gathered}` : tex
    const r = new Reader(src, block), x = r.until('').join('')
    return `<math display="${block ? 'block' : 'inline'}"><mrow>${x}</mrow></math>`
  } catch (e) {
    return `<code class="odd" title="${esc((e as Error).message).replace(/"/g, '&quot;')}">${esc(tex)}</code>`
  }
}
