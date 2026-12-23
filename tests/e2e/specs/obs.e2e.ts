import { readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { $, $$, browser, expect } from '@wdio/globals'
import { Key } from 'webdriverio'
import {
  KEY_COUNT,
  addAction,
  button,
  chooseType,
  clickOn,
  dialog,
  fill,
  homePage,
  newKey,
  saved,
  shot,
  state,
  unsaved,
} from '../helpers'
import { pieces, t } from '../../texts'

const PASSWORD = 'secreto-e2e'

async function emptyKeys(count: number) {
  const home = homePage(await state())
  return [...Array(KEY_COUNT).keys()].reverse().filter(i => !home.keys[i]).slice(0, count)
}

async function storedKey(index: number) {
  return homePage(await state()).keys[index]
}

async function until(check: () => Promise<boolean>, timeoutMsg: string) {
  await browser.waitUntil(check, { timeoutMsg })
}

describe('OBS', () => {
  let keys: number[]
  let server: string

  before(async () => {
    keys = await emptyKeys(2)
  })

  it('offers every action of the OBS plugin in the catalog', async () => {
    await newKey(homePage(await state()).name, keys[0]!)
    await button(t('actions.list.add')).click()
    await $('[data-section="obs"]').click()
    const entries = await $$('[data-entry^="obs:"]')
    expect(entries.length).toBe(18)
    for (const entry of entries) {
      await expect(entry).toHaveAttribute('aria-disabled', 'false')
    }
    await shot('obs-catalog')
    await browser.keys(Key.Escape)
    await $(`[aria-label="${t('actions.picker.search')}"]`).waitForExist({ reverse: true })
  })

  it('records with a key that shows when OBS is recording', async () => {
    await chooseType('obs:record')
    await expect($(`//*[normalize-space()="${t('integrations.none', { kind: t('integrations.kinds.obs') })}"]`)).toBeDisplayed()
    await button(t('integrations.add', { kind: t('integrations.kinds.obs') })).click()
    const add = dialog(t('integrations.new.obs'))
    await expect(add.$(`[aria-label="${t('integrations.name')}"]`)).toHaveValue('OBS')
    await button(t('integrations.save'), add).click()
    await until(async () => (await state()).integrations.some(i => i.kind === 'obs'), 'the server was not added')
    server = (await state()).integrations.find(i => i.kind === 'obs')!.id
    await button(t('integrations.close'), add).click()
    await add.waitForExist({ reverse: true })
    await saved()
    const record = { type: 'obs', server, command: { kind: 'record', mode: 'toggle' } }
    expect((await storedKey(keys[0]!))!.kind).toBe('action')
    expect((await storedKey(keys[0]!))!.actions).toEqual([record])
    for (const piece of pieces('actions.obs.typeByHand').filter(piece => /\w/.test(piece))) {
      await expect($(`//*[contains(normalize-space(), "${piece}")]`)).toBeDisplayed()
    }

    await button(t('actions.obs.showOnKey')).click()
    await saved()
    const stored = (await storedKey(keys[0]!))!
    expect(stored.second_state?.actions).toEqual([record])
    expect(stored.second_state?.appearance.background).not.toEqual(stored.appearance.background)
    await expect($(`//*[normalize-space()="${t('actions.obs.follows', { state: t('actions.obs.while.record') })}"]`)).toBeDisplayed()
    await shot('obs-follow')
  })

  it('switches scenes, as one more action, by a name typed without OBS', async () => {
    await newKey(homePage(await state()).name, keys[1]!)
    await addAction('obs:scene')
    await expect($('[data-save-status]')).toHaveText(expect.stringContaining(unsaved('actions.obs.errors.scene')))
    await fill($(`input[aria-label="${t('actions.obs.scene')}"]`), 'Juego')
    // One more action does not change how the key looks.
    await expect(button(t('actions.obs.showOnKey'))).not.toBeExisting()
    await saved()
    expect((await storedKey(keys[1]!))!.actions).toEqual([
      { type: 'obs', server, command: { kind: 'scene', scene: 'Juego', preview: false } },
    ])
  })

  it('keeps the password out of the configuration', async () => {
    await $('a[href="/settings"]').click()
    await clickOn($(`//*[@role="tab"][normalize-space()="${t('settings.tabs.integrations')}"]`))
    await button(t('integrations.editServer', { name: 'OBS' })).click()
    const edit = dialog(t('integrations.edit.obs'))
    await expect(edit.$(`[aria-label="${t('integrations.obs.host')}"]`)).toHaveValue('127.0.0.1')
    await expect(edit.$(`[aria-label="${t('integrations.obs.port')}"]`)).toHaveValue('4455')

    await edit.$(`[aria-label="${t('integrations.obs.password')}"]`).setValue(PASSWORD)
    await button(t('integrations.save'), edit).click()
    await until(async () => Boolean((await state()).obs[server]?.password_set), 'the password was not stored')
    const data = process.env.TAURILANZI_E2E_DATA!
    expect(readFileSync(join(data, 'secrets.json'), 'utf8')).toContain(PASSWORD)
    if (process.platform !== 'win32') {
      expect(statSync(join(data, 'secrets.json')).mode & 0o777).toBe(0o600)
    }
    expect(readFileSync(join(data, 'config.json'), 'utf8')).not.toContain(PASSWORD)
    await shot('obs-settings')

    await button(t('integrations.removeSecret'), edit).click()
    await until(async () => !(await state()).obs[server]?.password_set, 'the password was not removed')
    await button(t('integrations.close'), edit).click()
  })
})
