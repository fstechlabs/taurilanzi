import { join } from 'node:path'
import { $, browser, expect } from '@wdio/globals'
import type { PluginCatalog } from '../../../src-nuxt/app/ipc/bindings'
import { KEY_COUNT, clickOn, engine, homePage, inInspector, inspectorOpen, node, saved, state, fixtureTexts } from '../helpers'
import { t } from '../../texts'

const PLUGIN = 'com.taurilanzi.e2e.page'
const READ = `${PLUGIN}.read`
const FIXTURE = join(import.meta.dirname, '..', 'fixtures', `${PLUGIN}.ulanziPlugin`)
const STORED = 'guardado por la página principal'

async function catalog() {
  return await engine<PluginCatalog>('plugin_catalog')
}

async function key(index: number) {
  return node(homePage(await state()).name).$(`button[aria-label="${t('dock.key.label', { n: index + 1 })}"]`)
}

describe('the window of a plugin\'s settings', () => {
  let index: number

  before(async () => {
    expect(await engine<string>('install_plugin', { path: FIXTURE })).toBe(PLUGIN)
    await browser.waitUntil(async () => (await catalog()).plugins.some(p => p.id === PLUGIN && p.connected), { timeout: 15_000, timeoutMsg: 'the plugin did not connect' })
    const home = homePage(await state())
    index = [...Array(KEY_COUNT).keys()].reverse().find(i => !home.keys[i])!
  })

  after(async () => {
    await engine('close_plugin_inspector')
    if ((await catalog()).plugins.some(p => p.id === PLUGIN)) {
      await engine('uninstall_plugin', { id: PLUGIN })
    }
  })

  it('opens instead of a dialog, sharing what the plugin\'s main page stored, as in Ulanzi Studio', async () => {
    await clickOn(await key(index))
    await $('[data-change-type]').click()
    await $(`[data-section="plugin:${PLUGIN}"]`).click()
    await $(`[data-entry="plugin:${READ}"]`).click()
    await browser.waitUntil(inspectorOpen, { timeoutMsg: 'the settings window did not open' })
    await expect($('[data-action-dialog]')).not.toBeExisting()
    await saved()
    await inInspector(async () => {
      await expect($('#local')).toHaveText(STORED)
      await expect($('#indexed')).toHaveText(STORED)
    })
  })

  it('leaves the plugin\'s website in the type of the key', async () => {
    await expect($('[data-plugin-website]')).toHaveText(t('actions.pluginInspector.website', { name: fixtureTexts(`${PLUGIN}.ulanziPlugin`).Name }))
  })

  it('closes when another key is chosen, and opens again from the type of the key', async () => {
    await clickOn(await key(index - 1))
    await browser.waitUntil(async () => !(await inspectorOpen()), { timeoutMsg: 'the settings window stayed open' })
    await clickOn(await key(index))
    await $('[data-configure-type]').click()
    await inInspector(async () => {
      await expect($('#local')).toHaveText(STORED)
    })
  })

  it('closes when its plugin is removed', async () => {
    await engine('uninstall_plugin', { id: PLUGIN })
    await browser.waitUntil(async () => !(await inspectorOpen()), { timeoutMsg: 'the settings window stayed open' })
  })
})
