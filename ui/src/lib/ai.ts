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
