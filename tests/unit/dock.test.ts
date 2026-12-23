import { expect, test } from 'bun:test'
import type { DeviceModel } from '../../src-nuxt/app/ipc/bindings'
import { dialNumber, hasScreen, isDial, isWide, keyAspect, keySize, pageStep, placement } from '../../src-nuxt/app/lib/dock'

const square = {
  index: 0,
  kind: { image: { width: 196, height: 196 } },
  cell: { row: 0, column: 0, row_span: 1, column_span: 1 },
  bounds: { x: 0, y: 0, width: 196, height: 196 },
}
const wide = {
  index: 13,
  kind: { image: { width: 452, height: 196 } },
  cell: { row: 2, column: 3, row_span: 1, column_span: 2 },
  bounds: { x: 768, y: 512, width: 452, height: 196 },
}
const d200 = { panel: { width: 1220, height: 708 }, controls: [square, wide] } as unknown as DeviceModel

test('keys take their size and shape from their dock', () => {
  expect(keySize(d200, 13)).toEqual({ width: 452, height: 196 })
  expect(keyAspect(d200, 0)).toBe(1)
  expect(isWide(d200, 13)).toBe(true)
  expect(isWide(d200, 0)).toBe(false)
  expect(keySize(null, 3)).toEqual({ width: 196, height: 196 })
})

test('a key sits where its dock has it, in proportion to the panel', () => {
  const at = placement(d200, wide as DeviceModel['controls'][number])
  expect(Number.parseFloat(at.left)).toBeCloseTo(768 / 1220 * 100)
  expect(Number.parseFloat(at.top)).toBeCloseTo(512 / 708 * 100)
  expect(Number.parseFloat(at.width)).toBeCloseTo(452 / 1220 * 100)
})

test('tells keys, page buttons and dials apart', () => {
  const at = (index: number, kind: object) => ({ ...square, index, kind })
  const d200x = {
    ...d200,
    controls: [
      at(0, { type: 'key', image: { width: 196, height: 196 } }),
      at(15, { type: 'page_button', step: -1 }),
      at(16, { type: 'page_button', step: 1 }),
      at(17, { type: 'dial' }),
      at(18, { type: 'dial' }),
    ],
  } as unknown as DeviceModel
  expect([0, 15, 17].map(i => hasScreen(d200x, i))).toEqual([true, false, false])
  expect([0, 15, 16, 17].map(i => pageStep(d200x, i))).toEqual([null, -1, 1, null])
  expect([0, 15, 17].map(i => isDial(d200x, i))).toEqual([false, false, true])
  expect(dialNumber(d200x, 18)).toBe(2)
  expect(hasScreen(null, 3)).toBe(true)
})
