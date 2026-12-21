import { commands } from '~/ipc/bindings'
import { findAction, inspectorUrl } from '~/lib/actions/plugins'
import { t } from '~/lib/i18n'
import type { Action } from '~/types/engine'

/** The action whose property inspector the window shows, while it is open. */
const shown = ref<string | null>(null)

/**
 * The settings pages of plugins, which open in a window of their own over the app's: in its own
 * window the page shares what it stores in the browser with the plugin's main page, as in Ulanzi
 * Studio, and framed by the app's window it would not.
 */
export function usePluginInspector() {
  const { catalog } = usePlugins()
  const { show } = useToasts()

  /** Whether the action is set up in a page of its plugin. */
  function hasPage(action: Action) {
    return action.type === 'plugin' && Boolean(findAction(catalog.value, action.action)?.action.inspector)
  }

  /** Shows the page of an action of the key at `index`. */
  async function open(action: Action, index: number) {
    if (action.type !== 'plugin' || !catalog.value) {
      return
    }
    const found = findAction(catalog.value, action.action)
    const url = found && inspectorUrl(catalog.value, found.plugin, found.action, index, action.id, action.settings)
    if (!found || !url) {
      return
    }
    if (!found.plugin.connected) {
      show(found.plugin.name, found.plugin.run.state === 'unavailable' ? found.plugin.run.reason : t('actions.pluginInspector.notRunning'))
    }
    try {
      await call(commands.openPluginInspector(url, t('actions.pluginInspector.settingsOf', { name: found.action.name }), found.plugin.protocol === 'stream_deck'))
      shown.value = action.id
    }
    catch (err) {
      show(t('actions.pluginInspector.openFailed'), err instanceof Error ? err.message : String(err))
    }
  }

  function close() {
    if (shown.value) {
      shown.value = null
      commands.closePluginInspector()
    }
  }

  return { shown: readonly(shown), hasPage, open, close }
}

