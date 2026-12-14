import type { Position } from '~/types/engine'

const CARD = { width: 320, height: 240 }
const GAP = 80

/** New pages go to the right of the rightmost one, so they never cover another. */
export function nextPagePosition(pages: readonly { position: Position }[]): Position {
  const right = pages.reduce<{ position: Position } | undefined>((max, p) => (!max || p.position.x > max.position.x ? p : max), undefined)
  return right ? { x: right.position.x + CARD.width + GAP, y: right.position.y } : { x: 0, y: 0 }
}
