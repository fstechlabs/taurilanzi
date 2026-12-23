import { expect, test } from 'bun:test'
import { failure, reasonOf } from '../../src-nuxt/app/lib/errors'

test('an error says what failed and why', () => {
  const refused = new Error('It has no neighbour.')
  expect(failure('It did not move.', refused)).toBe('It did not move: It has no neighbour.')
  expect(failure('It did not move', 'offline')).toBe('It did not move: offline')
})

test('without a reason the error says what failed', () => {
  expect(failure('It was not saved.', new Error(' '))).toBe('It was not saved.')
  expect(reasonOf(42)).toBe('42')
})
