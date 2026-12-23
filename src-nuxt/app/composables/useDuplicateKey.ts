import type { Dragged } from '~/composables/useKeyDrag'
import type { KeyRef } from '~/composables/useWorkspace'
import { reasonOf } from '~/lib/errors'

/** Duplicates what is on a control and selects the copy; one that lands on a new page brings that
 * page into view. */
export function useDuplicateKey() {
  const { t } = useI18n()
  const { show } = useToasts()
  const { focus, select } = useWorkspace()
  const { duplicateKey } = usePages()

  return async (from: KeyRef, type: Dragged['type']) => {
    try {
      const to = await duplicateKey(from)
      select(to.page, to.index)
      if (to.page !== from.page) {
        focus(to.page)
      }
    }
    catch (err) {
      show(t(`dock.${type}.errors.duplicate`), reasonOf(err))
    }
  }
}
