import { cubicOut } from 'svelte/easing'
import { slide } from 'svelte/transition'
/** How things open, close and change places. All of it stands still when the person wants no motion. */
const still = () => document.documentElement.dataset.still === 'true'
const back = (t: number) => 1 + 2.2 * (t - 1) ** 3 + 1.2 * (t - 1) ** 2 // a little past the goal, then home
/** Menus, dialogs and messages grow out of the side they belong to (`y`) and shrink back into it, quicker than they came. */
export const pop = (_: Element, o: { y?: number; from?: number; ms?: number } = {}) => ({ direction }: { direction?: string } = {}) => ({ duration: still() ? 0 : (o.ms ?? 300) * (direction === 'out' ? 0.6 : 1), css: (t: number) => { const k = back(t); return `opacity:${Math.min(1, t * 1.8)};transform:translateY(${(1 - k) * (o.y ?? -10)}px) scale(${1 - (1 - k) * (1 - (o.from ?? 0.92))})` } })
/** Only the colour behind a dialog fades. Fading the layer itself would switch the glass off meanwhile. */
export const shade = (e: Element) => { const c = getComputedStyle(e).backgroundColor; return { duration: still() ? 0 : 240, css: (t: number) => `background-color:color-mix(in srgb, ${c} ${t * 100}%, transparent)` } }
export const fold = (e: Element) => slide(e, { duration: still() ? 0 : 300, easing: cubicOut })
/** New contents in the same place come in softly: use:swap={what is shown}. */
export const swap = (e: HTMLElement, _: unknown) => ({ update: () => void (still() || e.animate([{ opacity: 0, transform: 'translateY(9px)' }, { opacity: 1, transform: 'none' }], { duration: 360, easing: 'cubic-bezier(.32,.72,0,1)' })) })
