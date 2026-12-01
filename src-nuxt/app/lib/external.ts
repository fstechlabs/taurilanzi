import { isTauri } from '@tauri-apps/api/core'
import { commands } from '~/ipc/bindings'
import { call } from '~/composables/useEngine'

/** Opens a link in the default browser instead of inside the Panel window. */
export async function openExternal(url: string) {
  if (isTauri()) {
    await call(commands.openExternal(url))
  }
  else {
    window.open(url, '_blank', 'noopener')
  }
}
