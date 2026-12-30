// New versions come from the project's releases on GitHub. The core of the app never goes online for this, only the window does.
import { invoke } from '@tauri-apps/api/core'
import { desktop, on, openUrl } from './api'
import { ask, set, settle, st, toast } from './state.svelte'

export const HOME = 'https://github.com/kanskiiii/Neuralis'
class Update {
  version = $state('')
  notes = ''
  busy = $state(false)
  part = $state(0)
}
export const up = new Update()
on('update', (part: number) => (up.part = part))

/** Looks for a newer version. Says something only when `aloud`, so being offline never bothers anyone. */
export async function check(aloud = false) {
  if (!desktop || up.busy) return
  try {
    const u = await invoke<{ version: string; notes?: string } | null>('update_check')
    up.version = u?.version ?? ''
    up.notes = u?.notes ?? ''
    if (aloud && !u) toast('This is the newest version', 'ok')
  } catch {
    if (aloud) toast('Could not look for a new version. Check the internet connection and try again.', 'error')
  }
}
export async function install() {
  if (up.busy || !(await ask(`Update to ${up.version}?`, (up.notes ? `${up.notes}\n\n` : '') + 'Neuralis closes, updates itself and opens again. Your notes and settings stay as they are.', 'Update now'))) return
  if (!(await settle())) return
  up.busy = true
  up.part = 0
  try {
    await invoke('update_install')
  } catch (e) {
    toast(`The update did not work: ${e}`, 'error')
    up.busy = false
  }
}
/** After the start and then every six hours, as long as the setting is on. */
export function watch() {
  const before = st.s.ui.version, now = st.info.version
  if (before && before !== now) toast(`Neuralis is now version ${now}`, 'ok', { label: 'What is new', run: () => openUrl(`${HOME}/releases/tag/v${now}`) })
  if (before !== now) set({ ui: { version: now } })
  const look = () => void (st.s.general.checkUpdates && check())
  setTimeout(look, 4000)
  setInterval(look, 6 * 3600_000)
}
