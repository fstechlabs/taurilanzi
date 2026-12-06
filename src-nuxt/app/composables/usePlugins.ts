import { open } from '@tauri-apps/plugin-dialog'
import type { DeepReadonly } from 'vue'
import { commands } from '~/ipc/bindings'
import { pluginEntries, pluginSections } from '~/lib/actions/catalog'
import { catalogOf } from '~/lib/actions/plugins'
import { failure, reasonOf } from '~/lib/errors'
import { t } from '~/lib/i18n'
import type { PluginCatalog, PluginInfo } from '~/types/engine'

/** What plugin packages come as: ZIP files, renamed by the Stream Dock and the Stream Deck. */
const PACKAGE_FILES = ['zip', 'sdPlugin', 'streamDockPlugin', 'streamDeckPlugin']

/** Whether they run changes on its own: checked again every few seconds while the app is in view. */
const POLL_MS = 5000

const catalog = ref<PluginCatalog | null>(null)
/** Why the plugins could not be read, if they could not. */
const catalogError = ref<string | null>(null)
let started = false

async function refresh() {
  try {
    const fresh = await call(commands.pluginCatalog())
    catalog.value = fresh
    const { sections, entries } = catalogOf(fresh, () => useEngine().model.value?.id ?? null)
    pluginSections.value = sections
    pluginEntries.value = entries
    catalogError.value = null
  }
  catch (err) {
    catalog.value = null
    catalogError.value = failure(t('plugins.list.failed'), err)
  }
}

/** Passive plugins and those that could not start have no process to restart. */
export function canRestart(plugin: DeepReadonly<PluginInfo>) {
  return !['passive', 'unavailable'].includes(plugin.run.state)
}

/** The plugins installed in the app, and what can be done with them. */
export function usePlugins() {
  if (!started && import.meta.client) {
    started = true
    refresh()
    setInterval(() => {
      if (document.visibilityState === 'visible') {
        refresh()
      }
    }, POLL_MS)
  }

  /** A package from a store, or the `.ulanziPlugin` or `.sdPlugin` folder itself. Returns the id, or null if the
   * user gave up. */
  async function install(kind: 'zip' | 'folder') {
    const path = await open(kind === 'zip'
      ? { filters: [{ name: t('plugins.list.zipFilter'), extensions: PACKAGE_FILES }] }
      : { directory: true })
    if (typeof path !== 'string') {
      return null
    }
    const id = await call(commands.installPlugin(path))
    await refresh()
    return id
  }

  async function uninstall(id: string) {
    await call(commands.uninstallPlugin(id))
    await refresh()
  }

  /** Runs `work`, telling the user what failed and why if it does. */
  async function attempt(work: () => Promise<unknown>, what: string) {
    try {
      await work()
    }
    catch (err) {
      useToasts().show(t(what), reasonOf(err))
    }
  }

  async function restart(id: string) {
    await attempt(() => call(commands.restartPlugin(id)), 'plugins.errors.restart')
    await refresh()
  }

  async function reload() {
    await attempt(() => call(commands.reloadPlugins()), 'plugins.errors.reload')
    await refresh()
  }

  async function showFolder() {
    await attempt(() => call(commands.showPluginsFolder()), 'plugins.errors.folder')
  }

  return { catalog: readonly(catalog), catalogError: readonly(catalogError), refresh, install, uninstall, restart, reload, showFolder }
}
