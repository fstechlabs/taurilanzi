import type { DeepReadonly } from 'vue'
import { commands } from '~/ipc/bindings'
import type { Action, Appearance, Key, Page, Position } from '~/types/engine'
import type { KeyRef } from '~/composables/useWorkspace'
import type { NewKeyStyle } from '~/lib/new-key'
import { hasScreen, screenlessKey } from '~/lib/dock'
import { nextPagePosition } from '~/lib/page-placement'
import { kindOf } from '~/composables/useKeyEditor'

const NAVIGATION = new Set<Action['type']>(['open_page', 'back', 'home', 'previous_page', 'next_page', 'switch_profile', 'previous_profile', 'next_profile'])

export function isNavigation(action: Action) {
  return NAVIGATION.has(action.type)
}

/** The line drawn on the canvas replaces the key's navigation, or goes first if it had none:
 * right after what the key is, on a key whose first action is its type. */
export function withLink(actions: Action[], target: string, afterFirst = false): Action[] {
  const link: Action = { type: 'open_page', page: target }
  const at = actions.findIndex(isNavigation)
  if (at !== -1) {
    return actions.map((a, i) => (i === at ? link : a))
  }
  return afterFirst ? [actions[0]!, link, ...actions.slice(1)] : [link, ...actions]
}

/** Page and line edits from the canvas, saved straight away. */
export function usePages() {
  const { snapshot, refresh, model } = useEngine()

  function page(id: string): DeepReadonly<Page> | undefined {
    return snapshot.value?.pages.find(p => p.id === id)
  }

  function newKeyStyle() {
    return snapshot.value!.preferences.new_keys as NewKeyStyle
  }

  async function create(position: Position, name?: string) {
    return await call(commands.createPage(name ?? null, position))
  }

  async function update(id: string, changes: { name?: string, position?: Position }) {
    await call(commands.updatePage(id, { name: changes.name ?? null, position: changes.position ?? null }))
  }

  async function duplicate(id: string) {
    return await call(commands.duplicatePage(id))
  }

  async function remove(id: string) {
    await call(commands.deletePage(id))
  }

  async function setHome(id: string) {
    await call(commands.setHomePage(id))
  }

  async function show(id: string) {
    await call(commands.showPage(id))
  }

  async function saveKey(pageId: string, index: number, key: Key) {
    await call(commands.setKey(pageId, index, key))
  }

  async function dressed(pageId: string, index: number, appearance: Appearance, before: Action | null, after: Action) {
    return await call(commands.dressKey({ page: pageId, index }, appearance, before, after))
  }

  /** A key that becomes the way to the target takes its name and icon, unless it has its own. */
  async function link(pageId: string, index: number, target: string) {
    const existing = page(pageId)?.keys[index]
    let key: Key
    if (!hasScreen(model.value, index)) {
      key = {
        ...screenlessKey(),
        ...(structuredClone(toRaw(existing)) as Key | undefined),
        actions: withLink(JSON.parse(JSON.stringify(existing?.actions ?? [])) as Action[], target),
      }
    }
    else if (existing) {
      const { kind, actions } = kindOf(existing)
      key = { ...(structuredClone(toRaw(existing)) as Key), kind, actions: withLink(JSON.parse(JSON.stringify(actions)) as Action[], target, kind === 'action') }
      if (kind === 'action' && !key.second_state) {
        key.appearance = await dressed(pageId, index, key.appearance, actions[0] as Action, key.actions[0]!)
      }
    }
    else {
      const open: Action = { type: 'open_page', page: target }
      const blank: Appearance = { background: { type: 'solid', color: { ...newKeyStyle().background } }, layers: [] }
      key = {
        kind: 'action',
        appearance: await dressed(pageId, index, blank, null, open),
        actions: [open],
        double_press: [],
        long_press: [],
        second_state: null,
      }
    }
    await saveKey(pageId, index, key)
  }

  /** Copies a key to the nearest free place of its page, or to a new page when its page is
   * full. Answers where the copy went. */
  async function duplicateKey(from: KeyRef) {
    const to = await call(commands.duplicateKey(from, nextPagePosition(snapshot.value?.pages ?? [])))
    if (to.page !== from.page) {
      await refresh()
    }
    return to
  }

  /** Deleting a key takes its line with it, and the other way round. */
  async function removeKey(pageId: string, index: number) {
    await call(commands.clearKey(pageId, index))
  }

  /** Saves the points the user placed on the line of a key. */
  async function setWaypoints(pageId: string, index: number, waypoints: Position[]) {
    const existing = page(pageId)?.keys[index]
    if (!existing) {
      return
    }
    const rounded = waypoints.map(p => ({ x: Math.round(p.x), y: Math.round(p.y) }))
    const actions = (existing.actions as Action[]).map(a => (a.type === 'open_page' ? { ...a, waypoints: rounded } : a))
    await saveKey(pageId, index, { ...(structuredClone(toRaw(existing)) as Key), actions })
  }

  return { page, create, update, duplicate, remove, setHome, show, link, duplicateKey, removeKey, setWaypoints }
}
