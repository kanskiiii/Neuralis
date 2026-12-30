// Everything about how the graph can look: styles, environments, relationship families, palettes and presets.
import { EDGES } from './graph'
import { FORM } from './shape'

// ---- styles: how nodes, links and structure are drawn, and which arrangement suits them -------------------------
export const SHAPE = ['sphere', 'crystal', 'cube', 'disc', 'target'] as const
export const MATERIAL = ['matte', 'glass', 'metal', 'light'] as const
export const CLUSTER = ['none', 'orbits', 'clouds', 'shells', 'blocks', 'axes'] as const
type Shape = (typeof SHAPE)[number]
type Material = (typeof MATERIAL)[number]
type Cluster = (typeof CLUSTER)[number]
/** link: 0 nerve fibre, 1 filament, 2 light beam, 3 hairline, 4 circuit. floor: strength of the mirror below. */
export interface Mode { name: string; about: string; arrange: string; flat: string; shape: Shape; material: Material; cluster: Cluster; link: number; width: number; halo: number; spikes: number; size: number; floor: number; bloom: number; tilt: number; az?: number }
/** A constellation drawn by its files. They all share one material, so only their shape sets them apart. */
const shaped = (name: string, about: string, arrange: string, tilt: number, own: Partial<Mode> = {}): Mode => ({ name, about, arrange, flat: arrange, shape: 'sphere', material: 'light', cluster: 'none', link: 1, width: 0.45, halo: 1, spikes: 0, size: 0.32, floor: 0, bloom: 1.3, tilt, ...own })
export const MODES: Record<string, Mode> = {
  organic: { name: 'Brain', about: 'Your files form the folds, your top folders the spine', arrange: 'brain', flat: 'brain', shape: 'sphere', material: 'light', cluster: 'none', link: 1, width: 0.5, halo: 1.15, spikes: 0, size: 0.32, floor: 0, bloom: 1.4, tilt: 0.12 },
  starlight: { name: 'Starlight', about: 'Your best connected document is the sun. The latest changes circle it', arrange: 'core', flat: 'core', shape: 'sphere', material: 'light', cluster: 'orbits', link: 1, width: 0.55, halo: 1.2, spikes: 0.25, size: 0.34, floor: 0, bloom: 1.4, tilt: 0.3 },
  vortex: { name: 'Vortex', about: 'One bright disc of light turning around its core', arrange: 'galaxy', flat: 'galaxy', shape: 'sphere', material: 'light', cluster: 'none', link: 1, width: 0.6, halo: 1.1, spikes: 0.3, size: 0.32, floor: 0, bloom: 1.5, tilt: 0.42 },
  radiant: { name: 'Radiant', about: 'Folders burst into beams that end in documents', arrange: 'burst', flat: 'burst', shape: 'sphere', material: 'light', cluster: 'none', link: 1, width: 0.7, halo: 1.2, spikes: 0.2, size: 0.4, floor: 0, bloom: 1.4, tilt: 0.3 },
  horizon: shaped('Horizon', 'A mountain range per subject. It rises where you changed a lot, newest on the right', 'ridge', 0.42, { az: 0.32, halo: 0.9 }),
  helix: shaped('Helix', 'Two strands from your oldest document to your newest', 'helix', 0.16, { az: 0.16 }),
  wormhole: shaped('Wormhole', 'Two mouths joined by a throat. The newest files on the upper rim, the oldest on the lower one', 'funnel', 0.34),
  bloom: shaped('Bloom', 'A flower whose petals are your subjects, the best connected at its heart', 'bloom', 0.62, { halo: 0.9 }),
  planet: shaped('Planet', 'The best connected are the planet, one band of rings per subject', 'planet', 0.5),
  nova: shaped('Supernova', 'An exploded star. The oldest documents have flown the farthest', 'nova', 0.3),
  sunburst: shaped('Sunburst', 'Rings are your folders, every ray outside is a document', 'sunburst', 1.3),
  blocks: shaped('Blocks', 'Folders as blocks, as large as what they hold. In 3D the towers rise with recent changes', 'blocks', 0.62, { halo: 0.7 }),
  hole: shaped('Black Hole', 'Light trapped around nothing. The newest documents are the closest to falling in', 'hole', 0.26, { az: 0.3, width: 0.15, halo: 0.6 }),
  pulsar: shaped('Pulsar', 'A dead star with two beams. The best connected are its crust', 'pulsar', 0.1),
  orrery: shaped('Orrery', 'Every subject is a planet on its own path', 'orrery', 0.5),
  web: shaped('Cosmic Web', 'Subjects are knots held together by threads of light', 'web', 0.2),
  comets: shaped('Comets', 'One comet per subject, led by its best connected document', 'comets', 0.55),
  collision: shaped('Collision', 'Two galaxies running into each other', 'collision', 0.8, { az: 0.3 }),
  signs: shaped('Star Signs', 'Each subject is a figure of its nine best connected documents', 'signs', 0.2),
  oak: shaped('Tree', 'Subjects are the branches, documents the leaves', 'oak', 0.1),
  dandelion: shaped('Dandelion', 'Every document is a seed, further out the better it is connected', 'dandelion', 0.2),
  jelly: shaped('Jellyfish', 'A bell of light with long arms', 'jelly', 0.12),
  shell: shaped('Seashell', 'A spiral that grows from your smallest subject to the largest', 'shell', 0.35),
  butterfly: shaped('Butterfly', 'One long line that draws two wings', 'butterfly', 0.25, { az: 0.12 }),
  heart: shaped('Heart', 'All documents on the surface of a heart', 'heart', 0.08, { az: 0.35 }),
  globe: shaped('Globe', 'A world with a band for every subject', 'globe', 0.3),
  torus: shaped('Ring', 'A thick ring wrapped in slanted lines', 'torus', 0.6),
  knot: shaped('Knot', 'A rope tied through itself', 'knot', 0.75),
  mobius: shaped('Mobius', 'A band with only one side', 'mobius', 0.5),
  infinity: shaped('Infinity', 'An endless loop', 'infinity', 0.2, { az: 0.3 }),
  hourglass: shaped('Hourglass', 'Straight lines that turn into a curve', 'hourglass', 0.25),
  gem: shaped('Gem', 'A cut stone with eight faces', 'gem', 0.2),
  lattice: shaped('Crystal', 'A grid in space. The layers are subjects', 'lattice', 0.35, { az: 0.55 }),
  hypercube: shaped('Hypercube', 'A cube with a fourth direction', 'hypercube', 0.3, { az: 0.5 }),
  urchin: shaped('Starfish', 'A round body with pointed arms', 'urchin', 1.05),
  lissajous: shaped('Orbit Tangle', 'Three swings of different speed, drawn as one line', 'lissajous', 0.25, { az: 0.4 }),
  lorenz: shaped('Butterfly Effect', 'The path that never repeats. The famous figure of chaos', 'lorenz', 0.08, { az: -0.75 }),
  aizawa: shaped('Chaos Apple', 'A path that circles a ball and dives through its axis', 'aizawa', 0.2, { az: 0.4 }),
  halvorsen: shaped('Chaos Trefoil', 'Three loops that keep swapping places', 'halvorsen', 0.3, { az: 0.8 }),
  magnet: shaped('Magnet', 'Field lines from pole to pole', 'magnet', 0.2),
  ripple: shaped('Ripple', 'A drop falling into still water', 'ripple', 0.5),
  tornado: shaped('Tornado', 'A funnel that sways as it rises', 'tornado', 0.14),
  calendar: shaped('Calendar', 'Every day is a square, every file lies on the day it last changed. In 3D busy days are towers', 'calendar', 0.86, { az: 0.22 }),
  spiral: shaped('Time Spiral', 'Time winds outwards, one turn per month. Every day stands on the line, as high as it was busy', 'spiral', 0.72, { az: 0.2 }),
  weave: shaped('Weave', 'All files in one line, every connection an arch above it. The better connected hang the lower', 'weave', 0.14, { az: 0.34, width: 0.5 }),
  sunrise: shaped('Sunrise', 'Half a sun behind the horizon. Every subject is a bundle of its rays', 'sunrise', 0, { az: 0 }),
  portal: shaped('Portal', 'A ring of your files. The light of each one spirals into the middle', 'portal', 1.45, { az: 0 }),
  multiverse: shaped('Multiverse', 'Every subject is a universe of its own, each with another shape', 'multiverse', 0.42, { az: 0.3, width: 0.4 }),
  neural: { name: 'Neural', about: 'Glowing cells joined by nerve fibres', arrange: 'force', flat: 'force', shape: 'sphere', material: 'light', cluster: 'none', link: 0, width: 1.3, halo: 1.1, spikes: 0, size: 0.45, floor: 0, bloom: 1.2, tilt: 0.22 },
  cosmic: { name: 'Cosmic', about: 'Star clusters in deep space, one per subject', arrange: 'cosmos', flat: 'cosmos', shape: 'sphere', material: 'light', cluster: 'none', link: 1, width: 0.7, halo: 1, spikes: 1, size: 0.36, floor: 0, bloom: 1.15, tilt: 0.24 },
  holographic: { name: 'Holographic', about: 'Glass spheres and beams over a mirror', arrange: 'clusters', flat: 'clusters', shape: 'crystal', material: 'glass', cluster: 'shells', link: 2, width: 0.9, halo: 0.55, spikes: 0, size: 0.65, floor: 0.55, bloom: 1.1, tilt: 0.2 },
  galaxy: { name: 'Galaxy', about: 'Each subject is a spiral galaxy', arrange: 'galaxies', flat: 'galaxies', shape: 'sphere', material: 'light', cluster: 'none', link: 1, width: 0.6, halo: 0.85, spikes: 0.35, size: 0.3, floor: 0, bloom: 1.2, tilt: 0.5 },
  matrix: { name: 'Matrix', about: 'Blocks of cells wired like a circuit', arrange: 'matrix', flat: 'matrix', shape: 'cube', material: 'metal', cluster: 'blocks', link: 4, width: 0.8, halo: 0.25, spikes: 0, size: 0.65, floor: 0.4, bloom: 0.7, tilt: 0.55 },
  scientific: { name: 'Scientific', about: 'A plot. Across is the last change, up the number of connections, and in 3D every subject has its own row', arrange: 'plot', flat: 'plot', shape: 'sphere', material: 'light', cluster: 'axes', link: 3, width: 0.6, halo: 0.9, spikes: 0, size: 0.34, floor: 0, bloom: 0.45, tilt: 0.3 },
  minimal: { name: 'Minimal', about: 'Clean dots and thin lines', arrange: 'force', flat: 'force', shape: 'disc', material: 'matte', cluster: 'none', link: 3, width: 1, halo: 0, spikes: 0, size: 0.45, floor: 0, bloom: 0, tilt: 0.15 },
}
export const GROUPS: Record<string, string[]> = {
  Mind: ['organic', 'neural', 'radiant', 'horizon', 'holographic', 'minimal'],
  Cosmic: ['multiverse', 'portal', 'sunrise', 'starlight', 'vortex', 'galaxy', 'hole', 'nova', 'planet', 'pulsar', 'orrery', 'web', 'comets', 'collision', 'signs', 'cosmic', 'wormhole'],
  Living: ['bloom', 'oak', 'dandelion', 'jelly', 'butterfly', 'shell', 'heart', 'helix', 'urchin'],
  Shapes: ['globe', 'torus', 'knot', 'mobius', 'infinity', 'hourglass', 'gem', 'lattice', 'hypercube'],
  Forces: ['lorenz', 'aizawa', 'halvorsen', 'lissajous', 'magnet', 'ripple', 'tornado'],
  Charts: ['calendar', 'spiral', 'weave', 'sunburst', 'blocks', 'matrix', 'scientific'],
}
export const ARRANGE: [string, string][] = [['auto', 'Made for this style'], ['brain', 'Brain and spine'], ['core', 'Around a sun'], ['burst', 'Beams from each folder'], ['ridge', 'Mountain ranges over time'], ['helix', 'Double helix over time'], ['funnel', 'Wormhole over time'], ['bloom', 'Flower'], ['planet', 'Planet with rings'], ['nova', 'Exploding star'], ['sunburst', 'Sunburst of folders'], ['blocks', 'Blocks of folders'], ['force', 'Related together'], ['cosmos', 'Star clusters'], ['galaxies', 'One galaxy per subject'], ['galaxy', 'One large galaxy'], ['clusters', 'Spheres'], ['matrix', 'Lattice'], ['plot', 'Plot of change and connections'], ['neural', 'Layers from the best connected'], ['orbital', 'Orbits'], ['tree', 'Folder tree'], ['radial', 'Folder tree, centre outwards'], ['minimal', 'Even field'], ...GROUPS.Cosmic.concat(GROUPS.Living, GROUPS.Shapes, GROUPS.Forces, GROUPS.Charts).filter((k) => MODES[k].arrange === k && !['bloom', 'sunburst', 'blocks', 'matrix', 'planet', 'nova', 'helix'].includes(k)).map((k): [string, string] => [k, MODES[k].name])]
export const modeOf = (v: any): Mode => MODES[v?.mode] ?? MODES.organic
export const arrangeOf = (v: any, flat: boolean): string => {
  const own = v?.arrange && v.arrange !== 'auto' ? v.arrange : modeOf(v)[flat ? 'flat' : 'arrange']
  return v?.multi && own !== 'plot' && own !== 'multiverse' ? `multiverse:${own}` : own
}
/** A setting of "auto" means whatever the style was designed with. */
export const pickOf = (v: any, k: 'shape' | 'material' | 'cluster'): string => (v?.[k] && v[k] !== 'auto' ? v[k] : modeOf(v)[k])

// ---- environments: none brings points of light of its own, because every light is a file ------------------------------------------------------------------------------------------------
export interface Env { name: string; effect: string; ambient: string; dust: string; css: string }
export const ENVS: Record<string, Env> = {
  space: { name: 'Deep Space', effect: 'none', ambient: '#5f8dff', dust: '#cfe0ff', css: 'radial-gradient(circle at 70% 25%, #26356e, transparent 55%), radial-gradient(circle at 20% 80%, #3a1f55, transparent 50%), #060812' },
  void: { name: 'Neural Void', effect: 'none', ambient: '#7f9cf0', dust: '#a9c0ff', css: 'repeating-radial-gradient(ellipse at 30% 120%, #2b4684 0 1px, transparent 2px 11px), #080b15' },
  aurora: { name: 'Aurora', effect: 'none', ambient: '#58d9b4', dust: '#d8fff2', css: 'linear-gradient(165deg, transparent 20%, #1a9c7b 46%, #4a42b8 66%, transparent 82%), #070d17' },
  nebula: { name: 'Cosmic Nebula', effect: 'none', ambient: '#d08cff', dust: '#ffe3f4', css: 'radial-gradient(circle at 62% 38%, #c1548e, transparent 42%), radial-gradient(circle at 30% 65%, #2f63b4, transparent 52%), #0a0914' },
  snow: { name: 'Falling Snow', effect: 'snow', ambient: '#a9c6ea', dust: '#eaf1fd', css: 'radial-gradient(circle at 25% 30%, #fff 1px, transparent 2px), radial-gradient(circle at 65% 60%, #fff 1.4px, transparent 2.4px), radial-gradient(circle at 80% 22%, #fff 1px, transparent 2px), linear-gradient(#24344e, #53698a)' },
  glass: { name: 'Dark Glass', effect: 'none', ambient: '#9fb4c9', dust: '#e4edf7', css: 'linear-gradient(118deg, transparent 32%, #51606f 46%, #2a333d 53%, transparent 66%), #0b0e12' },
  grid: { name: 'Holographic Grid', effect: 'none', ambient: '#3fd6ee', dust: '#8deeff', css: 'linear-gradient(transparent 56%, rgba(5,14,22,.2)), repeating-linear-gradient(90deg, #1b6f82 0 1px, transparent 1px 12px), repeating-linear-gradient(#1b6f82 0 1px, transparent 1px 12px), #05131b' },
  black: { name: 'Minimal Black', effect: 'none', ambient: '#8b9bb5', dust: '#ffffff', css: '#020203' },
  lab: { name: 'Scientific Field', effect: 'none', ambient: '#8fb7d9', dust: '#c6dcf0', css: 'repeating-radial-gradient(circle at 78% 40%, transparent 0 9px, #274257 10px 10.7px), linear-gradient(#0a1219, #111c26)' },
  glow: { name: 'Soft glow', effect: 'none', ambient: '#1a8a68', dust: '#cfe9de', css: 'radial-gradient(circle at 50% 45%, color-mix(in srgb, var(--accent) 42%, #05080a), #030506 78%)' },
  custom: { name: 'Custom', effect: 'none', ambient: '#3b5bff', dust: '#cfe0ff', css: 'conic-gradient(from 90deg, #3b5bff, #63dcc0, #ffd479, #ff8fb8, #3b5bff)' },
  pillars: { name: 'Pillars of Dust', effect: 'none', ambient: '#7fb0b0', dust: '#ffe9cf', css: 'radial-gradient(ellipse 13% 62% at 34% 88%, #0b0a0c 60%, #8a4f22 78%, transparent 92%), radial-gradient(ellipse 10% 46% at 62% 92%, #0b0a0c 58%, #8a4f22 78%, transparent 94%), linear-gradient(#0c2f38, #2a5a58 55%, #7a4d20)' },
  veil: { name: 'Veil', effect: 'none', ambient: '#69c3cf', dust: '#ffd9dc', css: 'radial-gradient(ellipse 80% 40% at 20% 110%, transparent 62%, #35b3bd 65%, transparent 70%), radial-gradient(ellipse 90% 60% at 30% 120%, transparent 66%, #b32c44 69%, transparent 74%), radial-gradient(ellipse 100% 80% at 40% 130%, transparent 70%, #2b8f9c 72%, transparent 77%), #06080f' },
  milkyway: { name: 'Milky Way', effect: 'none', ambient: '#a9a4c4', dust: '#fff0dc', css: 'linear-gradient(118deg, transparent 30%, #2b3252 41%, #a98a6a 47%, #1a1310 50%, #8d7360 53%, #2c3456 60%, transparent 70%), #05070e' },
  edge: { name: 'Planet Edge', effect: 'none', ambient: '#7fa9e8', dust: '#e4efff', css: 'radial-gradient(circle at 50% 175%, #04070d 0 61%, #9cc4ff 62.5%, #2d63b8 65%, transparent 78%), #05070f' },
  cosmicweb: { name: 'Threads of Matter', effect: 'none', ambient: '#8b86e0', dust: '#e6e0ff', css: 'radial-gradient(circle at 24% 30%, #b99bd0 0 2%, transparent 12%), radial-gradient(circle at 74% 64%, #b99bd0 0 2%, transparent 13%), linear-gradient(32deg, transparent 47%, #4a43a0 50%, transparent 53%), linear-gradient(-38deg, transparent 46%, #3a4f9c 50%, transparent 54%), linear-gradient(80deg, transparent 63%, #3b3788 66%, transparent 69%), #06060f' },
  andromeda: { name: 'Andromeda', effect: 'none', ambient: '#9aa6dc', dust: '#ffeeda', css: 'radial-gradient(ellipse 12% 9% at 50% 50%, #ffe2ba, transparent), radial-gradient(ellipse 46% 17% at 50% 50%, #8c7a86, #33477f 55%, transparent 78%), #05070f' },
  eclipse: { name: 'Eclipse', effect: 'none', ambient: '#a7adc6', dust: '#fff4e4', css: 'radial-gradient(circle at 50% 50%, #030406 0 21%, #fff1d8 22.5%, #8b91ac 27%, #2a3046 44%, transparent 68%), #05060b' },
  storm: { name: 'Ion Storm', effect: 'none', ambient: '#7f9dff', dust: '#dfe6ff', css: 'radial-gradient(circle at 66% 34%, #9fc4ff 0 2%, #3a56b8 16%, transparent 46%), radial-gradient(circle at 28% 66%, #6a2f9c, transparent 48%), #060814' },
}
export const ENV_KEYS = Object.keys(ENVS)
export const EFFECT = ['stars', 'snow', 'motes', 'data', 'none']

// ---- relationships -----------------------------------------------------------------------------------------------
export const FAMILY = ['direct', 'semantic', 'topic', 'structure', 'active', 'problem'] as const
export const FAMILY_INFO: Record<string, { name: string; about: string; kinds: string[] }> = {
  direct: { name: 'Direct links', about: 'Written in a document or added by you', kinds: ['link', 'reference', 'user'] },
  semantic: { name: 'Similar meaning', about: 'Found by comparing text, or suggested by AI', kinds: ['similar', 'ai', 'suggested'] },
  topic: { name: 'Shared topics', about: 'The same tag, metadata or name', kinds: ['tag', 'meta', 'name'] },
  structure: { name: 'Folders and projects', about: 'Where a document is kept', kinds: ['folder', 'project'] },
  active: { name: 'Recently active', about: 'Both ends changed in the last days', kinds: [] },
  problem: { name: 'Needs attention', about: 'Broken links and files that could not be read', kinds: [] },
}
export const FAMILY_OF: number[] = EDGES.map((k) => FAMILY.findIndex((f) => FAMILY_INFO[f].kinds.includes(k)))

// ---- palettes ----------------------------------------------------------------------------------------------------
export const PALETTES: Record<string, { name: string; list: string[] }> = {
  mono: { name: 'White', list: ['#ffffff', '#c9cfd9', '#9aa3b1', '#eceff4', '#b4bcc8', '#7f8896'] },
  whitered: { name: 'White and red', list: ['#ffffff', '#ff2438', '#c9cfd9', '#f1f3f6', '#a5adba', '#d3152a', '#e6e9ee', '#8d96a4', '#ff5663', '#ffffff'] },
  whiteblue: { name: 'White and blue', list: ['#ffffff', '#2a74ff', '#c9cfd9', '#f1f3f6', '#a5adba', '#1a50d8', '#e6e9ee', '#8d96a4', '#5a97ff', '#ffffff'] },
  whitegold: { name: 'White and gold', list: ['#ffffff', '#f5b335', '#cfcbc2', '#f6f3ec', '#aca79c', '#c98a1c', '#ebe7de', '#938e84', '#ffd074', '#ffffff'] },
  ice: { name: 'Blue', list: ['#2a74ff', '#a9caff', '#1a50d8', '#d9e7ff', '#5a97ff', '#1638a0', '#82b2ff', '#3f83f5'] },
  red: { name: 'Red', list: ['#ff2438', '#ffa5ab', '#c21226', '#ffdcde', '#f4505d', '#8c0d1c', '#ff7c86', '#e03443'] },
  aurora: { name: 'Green', list: ['#1cc48e', '#aeeed6', '#0e8a63', '#def7ed', '#55d8ad', '#0a5f45', '#83e3c3', '#2fae85'] },
  synth: { name: 'Violet', list: ['#8558ff', '#cfbfff', '#5e33d6', '#ebe4ff', '#a385ff', '#43219c', '#b8a1ff', '#7347ea'] },
  blaze: { name: 'Ember', list: ['#ff7429', '#ffcfa8', '#cf4c10', '#ffefe2', '#ff9a5a', '#983609', '#ffb585', '#ea6522'] },
  redblue: { name: 'Red and blue', list: ['#ff2438', '#2a74ff', '#ffffff', '#1a50d8', '#c21226', '#a9caff', '#ff8a92'] },
  violetcyan: { name: 'Violet and cyan', list: ['#7c4dff', '#22cfe8', '#eae4ff', '#0f8fa8', '#4f27c0', '#a4effa', '#b8a1ff'] },
  goldblue: { name: 'Gold and blue', list: ['#f5b335', '#2a5fe0', '#fff1d2', '#1a3c9c', '#c17f12', '#93b2ff', '#ffd98c'] },
  rosemint: { name: 'Rose and mint', list: ['#ff5585', '#4fdcae', '#ffe6ee', '#1a9670', '#b82a55', '#b7f3de', '#ff9dba'] },
  rainbow: { name: 'Rainbow', list: ['#ff3340', '#ff8420', '#ffd028', '#86dd2e', '#1fd190', '#20c6e4', '#2a7bff', '#5a4dff', '#9d3dff', '#ec3fd2', '#ff3d88', '#f4f5f7'] },
  spectrum: { name: 'Dusk', list: ['#8ea6ee', '#dc94ae', '#92c7b8', '#b3a0e2', '#dcb78e', '#d28e89', '#93bddb', '#c5a0cd', '#aec397', '#d9cda2', '#7ea6b0', '#a3a1db'] },
  ember: { name: 'Copper', list: ['#ff7a45', '#ffc46b', '#ff4f6d', '#ffe2a8', '#d9694a', '#ff9fa0', '#c98b5e', '#ffb03b'] },
  tide: { name: 'Tide', list: ['#36c5f0', '#5af0c8', '#4a86ff', '#a6f3ff', '#2fa8a0', '#8fb6ff', '#74dfb0', '#c4e7ff'] },
  orchid: { name: 'Orchid', list: ['#c98bff', '#ff7ac6', '#8e7dff', '#ffb8e4', '#a95cf0', '#f59bff', '#7fa2ff', '#e9ccff'] },
  meadow: { name: 'Meadow', list: ['#9be564', '#f4d35e', '#5fc58a', '#e6f29a', '#48a9a6', '#ee964b', '#b8d8a0', '#7bd389'] },
  frost: { name: 'Frost', list: ['#e8f1ff', '#a9c8f0', '#7fa4d6', '#cfe0f5', '#90b8c8', '#b9c3de', '#6f8fb8', '#dbeaf0'] },
}
export const palette: { list: string[] } = $state({ list: PALETTES.mono.list })
export const usePalette = (g: any) => {
  const l = g.palette === 'custom' ? g.customPalette : PALETTES[g.palette]?.list
  if (l?.length && l.join() !== palette.list.join()) palette.list = [...l]
}
export const clusterColor = (c: number) => (c > 0 ? palette.list[(c - 1) % palette.list.length] : '#93a0b8')
/** The same colour for small symbols and words: dark ones are lifted until they can be read on glass. */
export const inkColor = (c: number) => `oklch(from ${clusterColor(c)} max(l, .66) c h)`
/** Kinds of files in the colours of the theme, unless the brain itself is coloured by kind. Notes, the most common, have the accent. */
export const kindColor = (g: any, k: string) => (g.colorBy === 'kind' ? g.kindColors[k] : k === 'note' ? 'var(--accent)' : palette.list[Object.keys(g.kindColors).indexOf(k) % palette.list.length])

// ---- themes: background, palette and accent that belong together ------------------------------------------------
const glow = (bg: string, ambient: string, particle: string) => ({ id: 'glow', custom: { bg, ambient, particle } })
export const THEMES: Record<string, { name: string; accent: string; theme: any }> = {
  mono: { name: 'White', accent: '#e9edf3', theme: { id: 'black' } },
  whitered: { name: 'White, red', accent: '#ff3b4d', theme: glow('#020102', '#3d0b14', '#ffe3e5') },
  whiteblue: { name: 'White, blue', accent: '#4f8dff', theme: glow('#010204', '#0d2452', '#e2ecff') },
  whitegold: { name: 'White, gold', accent: '#f7bf55', theme: glow('#030201', '#3a2809', '#fff3da') },
  ice: { name: 'Blue', accent: '#4f8dff', theme: glow('#010206', '#0c2c6e', '#d3e4ff') },
  red: { name: 'Red', accent: '#ff3b4d', theme: glow('#040101', '#560d19', '#ffd6d9') },
  aurora: { name: 'Green', accent: '#36cf9d', theme: glow('#010403', '#0b4231', '#d3f2e6') },
  synth: { name: 'Violet', accent: '#9673ff', theme: glow('#020106', '#2b1467', '#e6deff') },
  blaze: { name: 'Ember', accent: '#ff8440', theme: glow('#040201', '#56230a', '#ffe2cd') },
  redblue: { name: 'Red, blue', accent: '#5a93ff', theme: glow('#020207', '#1c1040', '#f0ecff') },
  violetcyan: { name: 'Violet, cyan', accent: '#37d3ea', theme: glow('#010307', '#1a1856', '#dff6ff') },
  goldblue: { name: 'Gold, blue', accent: '#f7bf55', theme: glow('#010207', '#10204e', '#fff1d6') },
  rosemint: { name: 'Rose, mint', accent: '#ff7299', theme: glow('#040204', '#2c1024', '#ffeaf1') },
  rainbow: { name: 'Rainbow', accent: '#f0f2f5', theme: { id: 'black' } },
  spectrum: { name: 'Dusk', accent: '#a9b8ee', theme: glow('#020206', '#1b2142', '#e3e8f7') },
}

// ---- presets: a whole look in one press --------------------------------------------------------------------------
const base = { arrange: 'auto', shape: 'auto', material: 'auto', cluster: 'auto', nodeSize: 1, links: 0.6, thick: 1, curve: 0.5, glow: 0.5, light: 1, reflect: 0.6, shell: 0.75, depth: 0.5, fov: 42, spread: 1, form: FORM }
const sky = { effects: true, effect: 'auto', density: 1, speed: 1, brightness: 1, contrast: 1 }
export interface Look { name: string; graph3d: any; theme: any; graph: any }
const ready = (name: string, mode: string, t: string, own: any = {}, id = ''): Look => ({ name, graph3d: { ...base, mode, ...own }, theme: { ...sky, ...THEMES[t].theme, ...(id && { id }) }, graph: { palette: t, colorBy: 'cluster', linkColor: 'node' } })
export const PRESETS: Look[] = [
  ready('White Matter', 'organic', 'mono'), ready('First Star', 'starlight', 'mono'), ready('Red Shift', 'vortex', 'whitered'), ready('Far Range', 'horizon', 'mono'), ready('Deep Blue', 'organic', 'ice'), ready('Time Strand', 'helix', 'whiteblue'), ready('Event Horizon', 'wormhole', 'blaze'), ready('Night Flower', 'bloom', 'whitered'), ready('Saturn', 'planet', 'whitegold'), ready('Last Light', 'nova', 'redblue'), ready('Sun Dial', 'sunburst', 'rainbow'), ready('Night City', 'blocks', 'violetcyan'), ready('Frostburst', 'radiant', 'ice'),
  ready('Point of No Return', 'hole', 'whitegold'), ready('Lighthouse', 'pulsar', 'violetcyan'), ready('Year in Light', 'calendar', 'aurora'), ready('Gateway', 'portal', 'rainbow'), ready('First Morning', 'sunrise', 'blaze'), ready('Many Worlds', 'multiverse', 'violetcyan'), ready('Zodiac', 'signs', 'mono'), ready('First Contact', 'collision', 'redblue'), ready('Spring', 'oak', 'rosemint'), ready('Deep Water', 'jelly', 'ice'), ready('Edge of Chaos', 'lorenz', 'whitered'),
  ready('Synapse', 'neural', 'synth'), ready('Observatory', 'cosmic', 'spectrum', { depth: 0.65, fov: 50 }), ready('Island Universes', 'galaxy', 'spectrum'), ready('Glasshouse', 'holographic', 'ice', { reflect: 0.9 }), ready('Mainboard', 'matrix', 'aurora', { reflect: 0.8 }), ready('Field Notes', 'scientific', 'mono'), ready('Winter Mind', 'organic', 'ice'),
  ready('Einstein Bridge', 'wormhole', 'violetcyan', {}, 'storm'), ready('Totality', 'hole', 'whitegold', {}, 'eclipse'), ready('Low Orbit', 'planet', 'ice', {}, 'edge'), ready('Stellar Nursery', 'organic', 'goldblue', {}, 'pillars'), ready('Next Door', 'vortex', 'whiteblue', {}, 'andromeda'), ready('Home Galaxy', 'multiverse', 'whitegold', {}, 'milkyway'), ready('Old Light', 'nova', 'rosemint', {}, 'veil'), ready('Deep Field', 'web', 'synth', {}, 'cosmicweb'),
]
/** The part of the settings that a saved look holds. */
export const lookOf = (s: any, name: string): Look => {
  const some = (o: any, keys: string[]) => Object.fromEntries(keys.filter((k) => o[k] !== undefined).map((k) => [k, o[k]]))
  return JSON.parse(JSON.stringify({ name, graph3d: some(s.graph3d, ['mode', ...Object.keys(base)]), theme: some(s.theme, ['id', ...Object.keys(sky), 'custom']), graph: some(s.graph, ['palette', 'customPalette', 'colorBy', 'linkColor', 'linkColors', 'sizeBy']) }))
}

// ---- quality -----------------------------------------------------------------------------------------------------
export const QUALITY: Record<string, { name: string; about: string; set: any }> = {
  low: { name: 'Low', about: 'Laptops and integrated graphics', set: { lowPower: true, bloom: false, pixelRatio: 1, samples: 0, maxEdges: 12000, lod: true } },
  balanced: { name: 'Balanced', about: 'Entry-level graphics cards', set: { lowPower: false, bloom: true, pixelRatio: 1, samples: 2, maxEdges: 30000, lod: true } },
  high: { name: 'High', about: 'RTX 4060 Ti and similar', set: { lowPower: false, bloom: true, pixelRatio: 1.5, samples: 4, maxEdges: 60000, lod: true } },
  ultra: { name: 'Ultra', about: 'Everything on, for the fastest cards', set: { lowPower: false, bloom: true, pixelRatio: 2, samples: 8, maxEdges: 150000, lod: true } },
}
export const qualityOf = (p: any) => Object.keys(QUALITY).find((k) => Object.entries(QUALITY[k].set).every(([x, v]) => p[x] === v)) ?? ''
