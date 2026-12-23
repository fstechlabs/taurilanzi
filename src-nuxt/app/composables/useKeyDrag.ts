import { commands } from '~/ipc/bindings'
import type { KeyRef } from '~/composables/useWorkspace'
import { reasonOf } from '~/lib/errors'
import { t } from '~/lib/i18n'

/** Pixels the pointer must travel before a press on a key becomes a drag. */
const THRESHOLD = 5

/** What is dragged. Each only goes onto another of its kind. */
export type Dragged =
  | { type: 'key', image: string, /** Width over height. */ aspect: number }
  | { type: 'dial' }
  | { type: 'pageButton', step: number }

const SLOTS: Record<Dragged['type'], string> = {
  key: '[data-key-slot]',
  dial: '[data-dial-slot]',
  pageButton: '[data-page-button-slot]',
}

interface Drag {
  from: KeyRef
  what: Dragged
  x: number
  y: number
  over: KeyRef | null
  /** Dropping leaves the key where it was and puts a copy at the destination. */
  copy: boolean
}

const drag = shallowRef<Drag | null>(null)
/** A copy dropped on a configured control, waiting for the user to accept replacing it. */
const replacing = shallowRef<{ type: Dragged['type'], from: KeyRef, to: KeyRef } | null>(null)
let pending: { from: KeyRef, what: Dragged, x: number, y: number } | null = null
/** A drag ends with a click on the key it started from; that click must not select it. */
let swallowClick = false

function copying(event: { shiftKey: boolean }) {
  return event.shiftKey
}

/** The modifier can be pressed or let go while the key is held still. */
function modifierChanged(event: KeyboardEvent) {
  if (drag.value && drag.value.copy !== copying(event)) {
    drag.value = { ...drag.value, copy: copying(event) }
  }
}

function listenToModifier(on: boolean) {
  for (const type of ['keydown', 'keyup'] as const) {
    if (on) {
      window.addEventListener(type, modifierChanged)
    }
    else {
      window.removeEventListener(type, modifierChanged)
    }
  }
}

function slotAt(x: number, y: number, type: Dragged['type']): KeyRef | null {
  const el = document.elementFromPoint(x, y)?.closest<HTMLElement>(SLOTS[type])
  if (!el?.dataset.page || el.dataset.index === undefined) {
    return null
  }
  return { page: el.dataset.page, index: Number(el.dataset.index) }
}

/** Moving keys, dials and page buttons by dragging them onto another place of any page on the
 * canvas, or copying them there with Shift held. */
export function useKeyDrag() {
  const { snapshot } = useEngine()
  const { show } = useToasts()
  const { select } = useWorkspace()

  function press(event: PointerEvent, from: KeyRef, what: Dragged | null) {
    // The click after a drag may never come, and must not take the next one with it.
    swallowClick = false
    if (event.button !== 0 || !what) {
      return
    }
    pending = { from, what, x: event.clientX, y: event.clientY }
    ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  }

  function move(event: PointerEvent) {
    if (!pending && !drag.value) {
      return
    }
    if (pending && Math.hypot(event.clientX - pending.x, event.clientY - pending.y) < THRESHOLD) {
      return
    }
    const { from, what } = drag.value ?? pending!
    if (!drag.value) {
      listenToModifier(true)
    }
    pending = null
    drag.value = {
      from,
      what,
      x: event.clientX,
      y: event.clientY,
      over: slotAt(event.clientX, event.clientY, what.type),
      copy: copying(event),
    }
  }

  async function release(event?: PointerEvent) {
    pending = null
    const done = drag.value
    if (!done) {
      return
    }
    drag.value = null
    listenToModifier(false)
    swallowClick = true
    const to = done.over
    if (!to || (to.page === done.from.page && to.index === done.from.index)) {
      return
    }
    // A cancelled pointer says nothing of the keys; the last thing seen of them stands.
    const copy = event?.type === 'pointerup' ? copying(event) : done.copy
    if (copy && snapshot.value?.pages.find(p => p.id === to.page)?.keys[to.index]) {
      replacing.value = { type: done.what.type, from: done.from, to }
      return
    }
    await drop(done.what.type, copy, done.from, to)
  }

  /** The copy is what the user goes on with, so it is the key selected. */
  async function drop(type: Dragged['type'], copy: boolean, from: KeyRef, to: KeyRef) {
    try {
      await call(copy ? commands.copyKey(from, to) : commands.moveKey(from, to))
      if (copy) {
        select(to.page, to.index)
      }
    }
    catch (err) {
      show(t(`dock.${type}.errors.${copy ? 'copy' : 'move'}`), reasonOf(err))
    }
  }

  async function confirmReplace() {
    const pending = replacing.value
    replacing.value = null
    if (pending) {
      await drop(pending.type, true, pending.from, pending.to)
    }
  }

  function cancelReplace() {
    replacing.value = null
  }

  /** True once for the click that follows a drag. */
  function consumeClick() {
    const swallow = swallowClick
    swallowClick = false
    return swallow
  }

  function isOver(slot: KeyRef) {
    const over = drag.value?.over
    return Boolean(over && over.page === slot.page && over.index === slot.index)
  }

  function isDragging(slot: KeyRef) {
    const from = drag.value?.from
    return Boolean(from && from.page === slot.page && from.index === slot.index)
  }

  function isCopying() {
    return Boolean(drag.value?.copy)
  }

  return { drag, replacing, press, move, release, consumeClick, isOver, isDragging, isCopying, confirmReplace, cancelReplace }
}
