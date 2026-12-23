import { $, browser, expect } from '@wdio/globals'
import type { Preferences } from '../../../src-nuxt/app/ipc/bindings'
import { LOCALES, setLocale } from '../../../src-nuxt/app/lib/i18n'
import { KEY_COUNT, button, chooseOption, clickOn, engine, homePage, node, shot, state } from '../helpers'
import { LANGUAGE, t } from '../../texts'

const OTHER = LOCALES.find(locale => locale !== LANGUAGE)!
/** Each language is called by its own name in the settings, whatever the one of the app. */
function ownName(locale: string) {
  const name = new Intl.DisplayNames(locale, { type: 'language' }).of(locale)!
  return name.charAt(0).toLocaleUpperCase(locale) + name.slice(1)
}

async function tab(name: string) {
  await clickOn($(`//*[@role="tab"][normalize-space()="${name}"]`))
  await $(`//*[@role="tab"][normalize-space()="${name}"][@aria-selected="true"]`).waitForExist()
}

describe('the app in another language', () => {
  after(async () => {
    const preferences: Preferences = { ...(await state()).preferences, language: 'system' }
    await engine('set_preferences', { preferences })
    setLocale(LANGUAGE)
  })

  it('switches language from the settings', async () => {
    await $('a[href="/settings"]').click()
    await expect($(`h1=${t('settings.title')}`)).toBeDisplayed()
    await chooseOption(t('settings.general.language'), ownName(OTHER))
    await browser.waitUntil(async () => (await state()).language === OTHER, { timeoutMsg: 'the engine did not switch' })
    setLocale(OTHER)
    await expect($(`h1=${t('settings.title')}`)).toBeDisplayed()
    await expect($(`[aria-label="${t('settings.general.language')}"]`)).toBeExisting()
    await shot('language-settings-general')
    for (const name of ['dock', 'presses', 'new-keys', 'idle', 'profiles', 'integrations']) {
      await tab(t(`settings.tabs.${name}`))
      await shot(`language-settings-${name}`)
    }
  })

  it('shows the editor and its catalogs in it', async () => {
    const search = `[aria-label="${t('actions.picker.search')}"]`
    await clickOn($('[data-profile][aria-current="true"]'))
    const home = homePage(await state())
    const empty = [...Array(KEY_COUNT).keys()].reverse().find(i => !home.keys[i])!
    const key = (index: number) => node(home.name).$(`button[aria-label="${t('dock.key.label', { n: index + 1 })}"]`)
    await clickOn(key(0))
    await shot('language-inspector')
    await clickOn(key(empty))
    await expect($('[data-choose-type]')).toHaveText(expect.stringContaining(t('editor.type.choose')))
    await $('[data-change-type]').click()
    await $(search).waitForDisplayed()
    await shot('language-type-picker')
    await $('[data-entry="basic"]').click()
    await $(search).waitForExist({ reverse: true })
    await expect(button(t('actions.list.add'))).toBeDisplayed()
    await shot('language-new-key')
    await browser.pause(300)
    await button(t('actions.list.add')).click()
    await shot('language-action-picker')
    await browser.keys('Escape')
    await button(t('plugins.list.add')).click()
    await expect($('[data-store-dialog]')).toHaveText(expect.stringContaining(t('plugins.store.reload')))
    await shot('language-plugin-store')
    await browser.keys('Escape')
  })
})
