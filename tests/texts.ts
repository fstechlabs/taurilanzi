import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { LOCALES, i18n, setLocale, t as message } from '../src-nuxt/app/lib/i18n'
import type { Locale } from '../src-nuxt/app/lib/i18n'

type Values = Record<string, unknown>

/** The language the tests run in. None may depend on which one: `TAURILANZI_LANGUAGE=es` runs
 * them in another. */
export const LANGUAGE = (process.env.TAURILANZI_LANGUAGE ?? 'en') as Locale
if (!LOCALES.includes(LANGUAGE)) {
  throw new Error(`the app has no language ${LANGUAGE}`)
}
setLocale(LANGUAGE)

function language(): Locale {
  return i18n.global.locale.value as Locale
}

/** A text of the UI by its key, in the language set now. */
export function t(key: string, values?: Values | number): string {
  if (!i18n.global.te(key)) {
    throw new Error(`the UI has no text ${key}`)
  }
  return message(key, values)
}

/** The fixed pieces of a text of the UI, for when what fills its placeholders is not known. */
export function pieces(key: string): string[] {
  const names = [...String(lookUp(i18n.global.getLocaleMessage(language()), key)).matchAll(/\{(\w+)\}/g)].map(m => m[1]!)
  return t(key, Object.fromEntries(names.map(name => [name, '\n']))).split('\n').map(piece => piece.trim()).filter(Boolean)
}

/** A text of the engine (menus, errors, what it draws and names) by its key, as `trf!` gives it. */
export function engineText(key: string, values: Values = {}): string {
  const file = join(import.meta.dirname, '..', 'src-tauri', 'locales', `${language()}.json`)
  const text = lookUp(JSON.parse(readFileSync(file, 'utf8')), key)
  if (typeof text !== 'string') {
    throw new TypeError(`the engine has no text ${key}`)
  }
  return Object.entries(values).reduce((out, [name, value]) => out.replaceAll(`{${name}}`, String(value)), text)
}

function lookUp(messages: unknown, key: string): unknown {
  return key.split('.').reduce<unknown>((node, part) => (node as Record<string, unknown> | undefined)?.[part], messages)
}
