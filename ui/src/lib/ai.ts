export const PROVIDER: Record<string, { name: string; who: string; about: string }> = {
  'claude-code': { name: 'Claude', who: 'Anthropic', about: 'Uses the Claude Code program on this computer with the account you are signed in to there.' },
  anthropic: { name: 'Claude API', who: 'Anthropic', about: 'Uses an API key from console.anthropic.com. It is billed separately from a Claude subscription.' },
  openai: { name: 'OpenAI', who: 'OpenAI', about: 'Uses an API key from platform.openai.com. It is billed separately from a ChatGPT subscription.' },
  codex: { name: 'Codex', who: 'OpenAI', about: 'Uses the Codex program on this computer with the account you are signed in to there.' },
  ollama: { name: 'Ollama', who: 'your own computer', about: 'Models that run on this computer. Nothing leaves it.' },
  custom: { name: 'Custom', who: 'the server you entered', about: 'Any server that speaks the OpenAI chat format, such as LM Studio or OpenRouter.' },
}
export const isLocal = (b: string) => /^https?:\/\/(localhost|127\.0\.0\.1|\[::1\])(:\d+)?(\/|$)/.test(b)
export const LEVELS = ['Off', 'Read only', 'Read and suggest changes', 'Read and create new files', 'Read, create and edit files', 'Full vault management']

// ---- models and effort -------------------------------------------------------------------------------------------
export interface Model { id: string; name: string; note?: string }
export const EFFORT: Record<string, { name: string; about: string }> = {
  low: { name: 'Low', about: 'The quickest and cheapest answers, for simple questions' },
  medium: { name: 'Medium', about: 'A good balance for most work' },
  high: { name: 'High', about: 'Thinks longer, for difficult questions' },
  xhigh: { name: 'Extra high', about: 'For long and demanding work' },
  max: { name: 'Maximum', about: 'As thorough as the model can be. Slow, and uses the most' },
}
const CLAUDE: Model[] = [
  { id: 'claude-fable-5-2', name: 'Fable 5.2', note: 'The most capable' },
  { id: 'claude-opus-5-6', name: 'Opus 5.6', note: 'The newest Opus' },
  { id: 'claude-opus-5-5', name: 'Opus 5.5', note: 'Can run fast' },
  { id: 'claude-opus-5', name: 'Opus 5' },
  { id: 'claude-opus-4-8', name: 'Opus 4.8' },
  { id: 'claude-sonnet-5-6', name: 'Sonnet 5.6', note: 'Quick and capable' },
  { id: 'claude-sonnet-5-5', name: 'Sonnet 5.5' },
  { id: 'claude-sonnet-5', name: 'Sonnet 5' },
  { id: 'claude-haiku-5-5', name: 'Haiku 5.5', note: 'The quickest' },
  { id: 'claude-haiku-4-5', name: 'Haiku 4.5' },
]
/** The programs cannot be asked for their models, so these are listed here. Any other can be typed in. */
export const KNOWN: Record<string, Model[]> = {
  'claude-code': [{ id: '', name: 'Default for your plan' }, ...CLAUDE],
  codex: [{ id: '', name: 'Its own default' }, { id: 'gpt-6.3-astra', name: 'GPT-6.3 Astra', note: 'For hard tasks' }, { id: 'gpt-6.2-sol', name: 'GPT-6.2 Sol', note: 'For every day' }, { id: 'gpt-6.1-terra', name: 'GPT-6.1 Terra' }, { id: 'gpt-6-luna', name: 'GPT-6 Luna' }],
}
/** Family and version of a Claude model, also from a name with a date or a context size behind it. */
const claude = (id: string) => { const m = /^claude-([a-z]+)-(\d+)(?:-(\d{1,2})(?!\d))?/.exec(id); return m && { family: m[1], v: +m[2] + +(m[3] ?? 0) / 10 } }
/** "claude-opus-5-6" is "Opus 5.6"; other names stay as they are. */
export function nice(id: string) {
  const m = claude(id), k = Object.values(KNOWN).flat().find((x) => x.id === id)
  return !id ? '' : k ? k.name : m ? `${m.family[0].toUpperCase()}${m.family.slice(1)} ${m.v}` : { opus: 'Opus', sonnet: 'Sonnet', haiku: 'Haiku', fable: 'Fable' }[id] ?? id
}
/** The efforts a model understands. */
export function efforts(provider: string, model: string): string[] {
  const all = Object.keys(EFFORT), m = claude(model)
  if (provider === 'claude-code' || provider === 'anthropic') return !m ? (provider === 'anthropic' ? [] : all) : m.v >= 4.7 ? all : m.v === 4.6 ? all.filter((e) => e !== 'xhigh') : m.family === 'opus' && m.v === 4.5 ? all.slice(0, 3) : []
  return provider === 'codex' ? all : provider === 'openai' ? all.slice(0, 4) : all.slice(0, 3)
}
/** What a model does when no effort is chosen, where that is known. */
export function usual(provider: string, model: string) {
  const m = claude(model)
  if (!m || !efforts(provider, model).length) return ''
  if (provider === 'claude-code') return m.v === 4.7 ? 'xhigh' : (m.family === 'fable' ? m.v >= 5.2 : m.v >= 5.5) ? 'medium' : 'high'
  return m.family !== 'fable' && (m.family === 'sonnet' ? m.v >= 5.6 : m.v >= 5.5) ? 'medium' : 'high'
}
/** Models with a fast mode. It costs more, and with a subscription it is paid from usage credits. */
export const canFast = (provider: string, model: string) => ['claude-code', 'anthropic'].includes(provider) && /^claude-(opus-5-5|fable-5-2)$/.test(model)
