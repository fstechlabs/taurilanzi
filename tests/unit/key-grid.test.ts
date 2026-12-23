import { expect, test } from 'bun:test'
import type { DeviceModel } from '../../src-nuxt/app/ipc/bindings'
import { D200_LAYOUT, layoutOf, neighbourKey } from '../../src-nuxt/app/lib/key-grid'

test('moves to the key next to it in each direction', () => {
  expect(neighbourKey(D200_LAYOUT, 6, 'up')?.index).toBe(1)
  expect(neighbourKey(D200_LAYOUT, 6, 'down')?.index).toBe(11)
  expect(neighbourKey(D200_LAYOUT, 6, 'left')?.index).toBe(5)
  expect(neighbourKey(D200_LAYOUT, 6, 'right')?.index).toBe(7)
})

test('stops at the edges of the dock without wrapping', () => {
  expect(neighbourKey(D200_LAYOUT, 0, 'up')).toBeNull()
  expect(neighbourKey(D200_LAYOUT, 5, 'left')).toBeNull()
  expect(neighbourKey(D200_LAYOUT, 4, 'right')).toBeNull()
  expect(neighbourKey(D200_LAYOUT, 11, 'down')).toBeNull()
  expect(neighbourKey(D200_LAYOUT, 13, 'right')).toBeNull()
  expect(neighbourKey(D200_LAYOUT, 13, 'down')).toBeNull()
})

test('the wide key is below both of the keys it spans', () => {
  expect(neighbourKey(D200_LAYOUT, 8, 'down')).toEqual({ index: 13, column: 3 })
  expect(neighbourKey(D200_LAYOUT, 9, 'down')).toEqual({ index: 13, column: 4 })
  expect(neighbourKey(D200_LAYOUT, 12, 'right')?.index).toBe(13)
  expect(neighbourKey(D200_LAYOUT, 13, 'left')?.index).toBe(12)
})

test('leaving the wide key upwards returns the way it was entered, or to its left half', () => {
  expect(neighbourKey(D200_LAYOUT, 13, 'up', 4)?.index).toBe(9)
  expect(neighbourKey(D200_LAYOUT, 13, 'up', 3)?.index).toBe(8)
  expect(neighbourKey(D200_LAYOUT, 13, 'up')?.index).toBe(8)
  expect(neighbourKey(D200_LAYOUT, 13, 'up', 0)?.index).toBe(8)
})

test('an index outside the dock goes nowhere', () => {
  expect(neighbourKey(D200_LAYOUT, 14, 'up')).toBeNull()
})

test('follows the layout it is given', () => {
  const layout = [[0, 1, 2], [3, 4, 5]]
  expect(neighbourKey(layout, 2, 'down')?.index).toBe(5)
  expect(neighbourKey(layout, 2, 'right')).toBeNull()
})

test('page buttons and dials are reached with the arrows like keys', () => {
  const at = (index: number, row: number, column: number, type: string) => ({ index, kind: { type }, cell: { row, column, row_span: 1, column_span: 1 } })
  const model = {
    rows: 2,
    columns: 2,
    controls: [at(0, 0, 0, 'key'), at(1, 0, 1, 'key'), at(15, 1, 0, 'page_button'), at(17, 1, 1, 'dial')],
  } as unknown as DeviceModel
  const layout = layoutOf(model)
  expect(neighbourKey(layout, 0, 'down')?.index).toBe(15)
  expect(neighbourKey(layout, 15, 'right')?.index).toBe(17)
})
