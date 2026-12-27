import { commands } from '~/ipc/bindings'
import type { Dragged } from '~/composables/useKeyDrag'
import type { KeyRef } from '~/composables/useWorkspace'
import { reasonOf } from '~/lib/errors'
import { t } from '~/lib/i18n'

type ControlType = Dragged['type']

interface Copied {
  type: ControlType
  from: KeyRef
  profile: string
  /** Whether it was still there the last time its profile was on the editor. */
  exists: boolean
}

/** What a paste copies: the control itself, so later edits of it are pasted too. */
const copied = shallowRef<Copied | null>(null)
/** A copy onto a configured control, waiting for the user to accept replacing it. */
const replacing = shallowRef<{ type: ControlType, from: KeyRef, to: KeyRef } | null>(null)
let watching = false

function same(a: KeyRef, b: KeyRef) {
  return a.page === b.page && a.index === b.index
}

/** Copying keys, dials and page buttons onto others of their kind, by dragging them or with copy
 * and paste, which also reaches other profiles and docks. */
export function useKeyCopy() {
  const { snapshot } = useEngine()
  const { show } = useToasts()
  const { select } = useWorkspace()

  function configured(slot: KeyRef) {
    return Boolean(snapshot.value?.pages.find(p => p.id === slot.page)?.keys[slot.index])
  }

  function followSnapshot() {
    if (watching) {
      return
    }
    watching = true
    // Outlives the component that copied.
    effectScope(true).run(() => watch(snapshot, (value) => {
      const current = copied.value
      if (!current || value?.active_profile !== current.profile) {
        return
      }
      const exists = configured(current.from)
      if (exists !== current.exists) {
        copied.value = { ...current, exists }
      }
    }))
  }

  function copy(from: KeyRef, type: ControlType) {
    if (!snapshot.value || !configured(from)) {
      return
    }
    copied.value = { type, from, profile: snapshot.value.active_profile, exists: true }
    followSnapshot()
  }

  function canPaste(to: KeyRef, type: ControlType) {
    const current = copied.value
    return Boolean(current?.exists && current.type === type && !same(current.from, to))
  }

  async function paste(to: KeyRef, type: ControlType) {
    if (copied.value && canPaste(to, type)) {
      await copyOnto(type, copied.value.from, to)
    }
  }

  /** Asks first when there is something at the destination. */
  async function copyOnto(type: ControlType, from: KeyRef, to: KeyRef) {
    if (configured(to)) {
      replacing.value = { type, from, to }
      return
    }
    await put(type, from, to)
  }

  /** The copy is what the user goes on with, so it is the key selected. */
  async function put(type: ControlType, from: KeyRef, to: KeyRef) {
    try {
      const leftOut = await call(commands.copyKey(from, to))
      select(to.page, to.index)
      if (leftOut) {
        show(t('dock.copy.leftOutTitle'), t('dock.copy.leftOut'))
      }
    }
    catch (err) {
      show(t(`dock.${type}.errors.copy`), reasonOf(err))
    }
  }

  async function confirmReplace() {
    const pending = replacing.value
    replacing.value = null
    if (pending) {
      await put(pending.type, pending.from, pending.to)
    }
  }

  function cancelReplace() {
    replacing.value = null
  }

  /** A move takes what was copied to `to`, and what was there to `from`. */
  function moved(from: KeyRef, to: KeyRef) {
    const current = copied.value
    if (current && same(current.from, from)) {
      copied.value = { ...current, from: to, exists: true }
    }
    else if (current && same(current.from, to)) {
      copied.value = { ...current, from, exists: true }
    }
  }

  return { replacing, copy, canPaste, paste, copyOnto, confirmReplace, cancelReplace, moved }
}
