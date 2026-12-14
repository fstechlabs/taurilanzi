import { Puzzle } from '@lucide/vue'
import type { CatalogEntry, Section } from '~/lib/actions/catalog'
import { ref } from 'vue'
import type { DeepReadonly } from 'vue'
import type { Action, PluginActionInfo, PluginCatalog, PluginInfo } from '~/types/engine'
// Relative, not `~`: the unit tests import this file and bun does not know that alias.
import { t } from '../i18n'

type Catalog = DeepReadonly<PluginCatalog>
type Plugin = DeepReadonly<PluginInfo>
type PluginAction = DeepReadonly<PluginActionInfo>

/** Images of a plugin's package, served by the engine. */
const IMAGES = typeof navigator !== 'undefined' && navigator.userAgent.includes('Windows') ? 'http://deck.localhost' : 'deck://localhost'

function encodePath(path: string) {
  return path.replace(/^\.?\//, '').split('/').map(encodeURIComponent).join('/')
}

export function pluginImage(plugin: string, path: string | null | undefined) {
  return path ? `${IMAGES}/plugin/${encodeURIComponent(plugin)}/${encodePath(path)}` : undefined
}

/** An icon or screenshot of a plugin store, fetched by the engine. */
export function storeImage(url: string | null | undefined) {
  return url ? `${IMAGES}/store?url=${encodeURIComponent(url)}` : undefined
}

/** The key an inspector is for, as plugins know it. */
export interface InspectedKey {
  /** Its column and row, `2_1`. */
  key: string
  /** The dock's model, by the name Ulanzi's plugins filter actions with. */
  model: string
  /** The known dock, which Stream Deck plugins are told. */
  device: string
  /** On a dial rather than a key. */
  dial?: boolean
}

/** The property inspector page of an action, with the query Ulanzi Studio gives it. */
export function inspectorUrl(catalog: Catalog, plugin: Plugin, action: PluginAction, at: InspectedKey, actionid: string, settings: unknown = {}) {
  if (!action.inspector) {
    return null
  }
  const query = new URLSearchParams({
    address: '127.0.0.1',
    port: String(catalog.port),
    // Some inspectors read the port by this name, or assume Ulanzi Studio's.
    wsport: String(catalog.port),
    uuid: action.uuid,
    key: at.key,
    actionid,
    // Some SDKs copied from Ulanzi's read it with a capital I.
    actionId: actionid,
    language: catalog.language,
    controller: at.dial ? 'Encoder' : 'Keypad',
    device: at.model,
    deviceId: at.device,
  })
  // Stream Deck inspectors are handed the settings of their key as they connect.
  if (plugin.protocol === 'stream_deck') {
    query.set('settings', JSON.stringify(settings ?? {}))
  }
  return `http://127.0.0.1:${catalog.port}/plugins/${encodeURIComponent(plugin.folder)}/${encodePath(action.inspector)}?${query}`
}

/** By the actions each plugin has: their ids do not always start with the plugin's. */
export function findAction(catalog: Catalog | null, uuid: string) {
  for (const plugin of catalog?.plugins ?? []) {
    const action = plugin.actions.find(a => a.uuid === uuid)
    if (action) {
      return { plugin, action }
    }
  }
  return null
}

export function newPluginAction(uuid: string, settings: unknown = {}): Action {
  return { type: 'plugin', action: uuid, id: crypto.randomUUID(), settings: structuredClone(settings) }
}

/** Whether the actions are being picked for a dial, which takes other plugin actions than keys. */
export const editingDial = ref(false)

/** One section per plugin, with its actions; those it cannot run here show why. `model` is the
 * dock the actions would go on, by model id. */
export function catalogOf(catalog: Catalog, model: () => string | null = () => null): { sections: Section[], entries: CatalogEntry[] } {
  const sections = catalog.plugins
    .filter(plugin => plugin.actions.some(action => action.visible))
    .map((plugin): Section => ({
      id: `plugin:${plugin.id}`,
      name: plugin.category || plugin.name,
      get description() {
        return plugin.author ? t('actions.plugins.sectionBy', { author: plugin.author }) : t('actions.plugins.section')
      },
    }))
  const entries = catalog.plugins.flatMap(plugin => plugin.actions.map((action): CatalogEntry => ({
    id: `plugin:${action.uuid}`,
    section: `plugin:${plugin.id}`,
    name: action.name,
    description: action.tooltip || plugin.name,
    icon: Puzzle,
    image: pluginImage(plugin.id, action.icon ?? plugin.icon),
    keywords: ['plugin', plugin.name, plugin.author],
    plugin: true,
    hidden: !action.visible,
    modal: true,
    get soon() {
      return unavailable(plugin, action, model(), editingDial.value)
    },
    create: () => newPluginAction(action.uuid, action.settings),
    matches: candidate => candidate.type === 'plugin' && candidate.action === action.uuid,
  })))
  return { sections, entries }
}

function unavailable(plugin: Plugin, action: PluginAction, model: string | null, dial: boolean) {
  const models = dial ? action.dial_models : action.models
  if (!models.length) {
    return t(dial ? 'actions.plugins.forKeys' : 'actions.plugins.forDials')
  }
  if (model && !models.includes(model)) {
    return t('actions.plugins.otherDock')
  }
  return plugin.run.state === 'unavailable' ? plugin.run.reason : undefined
}
