import { describe, expect, test } from 'bun:test'
import { Glob } from 'bun'
import { join } from 'node:path'
import { LOCALES, i18n } from '../../src-nuxt/app/lib/i18n'

type Texts = Map<string, string>

function texts(node: unknown, prefix = '', all: Texts = new Map()): Texts {
  if (typeof node !== 'object' || node === null) {
    return all.set(prefix, String(node))
  }
  for (const [key, value] of Object.entries(node)) {
    texts(value, prefix ? `${prefix}.${key}` : key, all)
  }
  return all
}

/** The placeholders of each plural form of a message. */
function forms(text: string) {
  return text.split('|').map(form => [...form.matchAll(/\{(\w+)\}/g)].map(m => m[1]!).sort())
}

const placeholders = (text: string) => [...new Set(forms(text).flat())].sort()

const english = texts(i18n.global.getLocaleMessage('en'))

test('every locale file is a language of the app', () => {
  const files = [...new Glob('*.json').scanSync(join(import.meta.dir, '../../src-nuxt/app/locales'))]
  expect(files.sort()).toEqual(LOCALES.map(locale => `${locale}.json`).sort())
})

describe.each(LOCALES)('%s', (locale) => {
  const messages = texts(i18n.global.getLocaleMessage(locale))

  test('has the same keys as the others', () => {
    expect([...messages.keys()].sort()).toEqual([...english.keys()].sort())
  })

  test('has no empty message', () => {
    expect([...messages].filter(([, text]) => !text.trim()).map(([key]) => key)).toEqual([])
  })

  test('has the same placeholders as the others', () => {
    const wrong = [...messages].filter(([key, text]) => placeholders(text).join() !== placeholders(english.get(key) ?? '').join())
    expect(wrong.map(([key]) => key)).toEqual([])
  })

  // vue-i18n picks among two forms (one, many) or three (none, one, many).
  test('has only plurals of two or three forms, none empty', () => {
    const wrong = [...messages].filter(([, text]) => {
      const plural = text.split('|')
      return plural.length > 3 || (plural.length > 1 && plural.some(form => !form.trim()))
    })
    expect(wrong.map(([key]) => key)).toEqual([])
  })
})
