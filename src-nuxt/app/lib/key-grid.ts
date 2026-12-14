import type { DeviceModel } from '~/types/engine'

export type Direction = 'up' | 'down' | 'left' | 'right'

/** Which key is in each row and column of a dock; a key spanning columns appears in each, and a
 * cell with nothing to select (a page button) is empty. */
export type KeyLayout = readonly (readonly (number | undefined)[])[]

/** The D200's keys as they sit on the dock: the wide key (13) takes the last two columns. */
export const D200_LAYOUT: KeyLayout = [
  [0, 1, 2, 3, 4],
  [5, 6, 7, 8, 9],
  [10, 11, 12, 13, 13],
]

/** The keys and dials of a model where they sit in its grid. */
export function layoutOf(model: DeviceModel): KeyLayout {
  const rows: (number | undefined)[][] = Array.from({ length: model.rows }, () => Array.from({ length: model.columns }, () => undefined))
  for (const control of model.controls) {
    if (control.kind.type === 'page_button') {
      continue
    }
    const { row, column, row_span, column_span } = control.cell
    for (let r = row; r < row + row_span; r++) {
      for (let c = column; c < column + column_span; c++) {
        rows[r]![c] = control.index
      }
    }
  }
  return rows
}

export const ARROW_DIRECTIONS: Record<string, Direction> = {
  ArrowUp: 'up',
  ArrowDown: 'down',
  ArrowLeft: 'left',
  ArrowRight: 'right',
}

function place(layout: KeyLayout, index: number) {
  const row = layout.findIndex(r => r.includes(index))
  if (row === -1) {
    return null
  }
  const columns = layout[row]!.flatMap((key, column) => (key === index ? [column] : []))
  return { row, first: columns[0]!, last: columns.at(-1)! }
}

/**
 * The key next to `index` in that direction, or null at the edge of the dock. `column` is the
 * column a vertical move came through, so going down into the wide key and back up returns to
 * the key it started from instead of always to the one above its left half.
 */
export function neighbourKey(layout: KeyLayout, index: number, direction: Direction, column?: number): { index: number, column: number } | null {
  const at = place(layout, index)
  if (!at) {
    return null
  }
  if (direction === 'left' || direction === 'right') {
    const next = direction === 'left' ? at.first - 1 : at.last + 1
    const key = layout[at.row]![next]
    return key === undefined ? null : { index: key, column: next }
  }
  const through = column !== undefined && column >= at.first && column <= at.last ? column : at.first
  const key = layout[at.row + (direction === 'up' ? -1 : 1)]?.[through]
  return key === undefined ? null : { index: key, column: through }
}
