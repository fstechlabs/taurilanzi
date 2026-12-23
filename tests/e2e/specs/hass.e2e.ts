import { $, browser, expect } from '@wdio/globals'
import { Key } from 'webdriverio'
import type { Action, Widget } from '../../../src-nuxt/app/ipc/bindings'
import { FakeHass } from '../fake-hass'
import { addAction, button, clickOn, dialog, homePage, KEY_COUNT, newKey, saved, shot, state, text, tryFailure } from '../helpers'
import { t } from '../../texts'

const HASS_PORT = 39074
const TOKEN = 'token-e2e'

const hass = new FakeHass(HASS_PORT, TOKEN, {
  'cover.salon': { state: 'open', attributes: { friendly_name: 'Cortina del salón', device_class: 'curtain', current_position: 40 } },
  'switch.enchufe': { state: 'on', attributes: { friendly_name: 'Enchufe del café', device_class: 'outlet' }, device: 'enchufe' },
  'sensor.enchufe_potencia': { state: '35.2', attributes: { friendly_name: 'Potencia del enchufe', device_class: 'power', unit_of_measurement: 'W' }, device: 'enchufe' },
  'climate.salon': { state: 'heat', attributes: { friendly_name: 'Termostato', current_temperature: 20, temperature: 22, min_temp: 10, max_temp: 30 } },
})

async function emptyKeys(count: number) {
  const home = homePage(await state())
  return [...Array(KEY_COUNT).keys()].reverse().filter(i => !home.keys[i]).slice(0, count)
}

async function storedKey(index: number) {
  return homePage(await state()).keys[index]
}

async function newKeyOf(index: number, type: string) {
  await newKey(homePage(await state()).name, index, type)
}

async function until(check: () => Promise<boolean>, timeoutMsg: string) {
  await browser.waitUntil(check, { timeoutMsg, timeout: 15_000 })
}

/** The live content the key shows, once it is of `kind`. */
async function widgetOf<K extends Widget['kind']>(index: number, kind: K) {
  let found: Extract<Widget, { kind: K }> | undefined
  await until(async () => {
    const layer = (await storedKey(index))?.appearance.layers.find(l => l.type === 'widget')
    found = layer?.type === 'widget' && layer.widget.kind === kind ? layer.widget as Extract<Widget, { kind: K }> : undefined
    return Boolean(found)
  }, `the key does not show a ${kind}`)
  return found!
}

/** Picks an entity in the entity field named `label`, found by searching its name. */
async function chooseEntity(label: string, search: string, entity: string) {
  const field = $(`button[data-hass-entity][aria-label="${label}"]`)
  await field.scrollIntoView({ block: 'center' })
  await clickOn(field)
  const input = $(`input[aria-label="${t('actions.hass.searchEntity')}"]`)
  await input.waitForDisplayed()
  await input.setValue(search)
  const item = $(`[data-entity="${entity}"]`)
  await item.waitForDisplayed()
  await clickOn(item)
  // A click may pick it already; Enter picks the one it focused otherwise.
  await browser.pause(200)
  if (await item.isExisting()) {
    await browser.keys(Key.Enter)
  }
  await item.waitForExist({ reverse: true })
  await expect($('[data-action-dialog]')).toBeDisplayed()
}

/** Picks an option of a select of the action's dialog: the inspector behind it has the same. */
async function chooseInDialog(trigger: string, option: string) {
  await clickOn(dialog().$(`[aria-label="${trigger}"]`))
  const item = $(`//*[@role="option"][normalize-space()="${option}"]`)
  await item.waitForDisplayed()
  await clickOn(item)
  await browser.keys(Key.Enter)
  await item.waitForExist({ reverse: true })
}

async function closeAction() {
  await button(t('actions.details.done'), dialog()).click()
  await $('[data-action-dialog]').waitForExist({ reverse: true })
}

describe('Home Assistant', () => {
  let keys: number[]
  let server: string

  before(async () => {
    await hass.start()
    keys = await emptyKeys(5)
  })

  after(async () => {
    await hass.stop()
  })

  it('draws a curtain as open as it is on a smart tile', async () => {
    await newKeyOf(keys[0]!, 'home_assistant:tile')
    await button(t('integrations.add', { kind: t('integrations.kinds.hass') })).click()
    const add = dialog(t('integrations.new.hass'))
    await add.$(`[aria-label="${t('integrations.hass.url')}"]`).setValue(hass.url)
    await add.$(`[aria-label="${t('integrations.hass.token')}"]`).setValue(TOKEN)
    await button(t('integrations.save'), add).click()
    await until(async () => (await state()).integrations.some(i => i.kind === 'home_assistant'), 'the server was not added')
    server = (await state()).integrations.find(i => i.kind === 'home_assistant')!.id
    await until(async () => (await state()).hass[server]?.status.state === 'connected', 'Home Assistant did not connect')
    await button(t('integrations.close'), add).click()
    await add.waitForExist({ reverse: true })

    await chooseEntity(t('actions.hass.entity'), 'Cortina', 'cover.salon')
    const tile = await widgetOf(keys[0]!, 'hass_tile')
    expect(tile).toMatchObject({ server, entity: 'cover.salon', drawing: 'auto', extra: null })
    await expect(dialog().$('[data-look="tile"]')).toHaveAttribute('data-state', 'on')
    await expect(dialog().$(`[aria-label="${t('widgets.hass.drawing')}"]`)).toHaveText(expect.stringContaining(t('widgets.hass.autoDrawing', { drawing: t('widgets.hass.drawings.curtain') })))

    await chooseInDialog(t('widgets.hass.drawing'), t('widgets.hass.drawings.shutter'))
    await expect($('[data-action-dialog]')).toBeDisplayed()
    await button(t('actions.hass.tile.nothing'), dialog()).click()
    await shot('hass-tile')
    await closeAction()
    await saved()
    const key = (await storedKey(keys[0]!))!
    expect(key.actions).toEqual([{ type: 'home_assistant', server, command: { kind: 'tile', entity: 'cover.salon', press: 'nothing' } }])
    expect(await widgetOf(keys[0]!, 'hass_tile')).toMatchObject({ drawing: 'shutter' })
  })

  it('shows what a plug draws and switches it when pressed', async () => {
    await newKeyOf(keys[1]!, 'home_assistant:tile')
    await chooseEntity(t('actions.hass.entity'), 'Enchufe', 'switch.enchufe')
    expect(await widgetOf(keys[1]!, 'hass_tile')).toMatchObject({ entity: 'switch.enchufe', extra: 'sensor.enchufe_potencia' })
    await expect($(`//button[normalize-space()="${t('actions.hass.tile.does.switch', { on: t('actions.hass.switch.onOff.on'), off: t('actions.hass.switch.onOff.off') })}"]`)).toHaveAttribute('data-state', 'on')
    await closeAction()
    await saved()
    expect((await storedKey(keys[1]!))!.actions).toEqual([
      { type: 'home_assistant', server, command: { kind: 'tile', entity: 'switch.enchufe', press: 'auto' } },
    ])

    await button(t('editor.inspector.tryKey')).waitForEnabled()
    await button(t('editor.inspector.tryKey')).click()
    await until(async () => hass.calls.some(c => c.domain === 'switch' && c.service === 'toggle'), 'the plug was not switched')
    expect(hass.calls.at(-1)!.target).toEqual({ entity_id: 'switch.enchufe' })
  })

  it('only shows a thermostat as a tile, without asking Home Assistant for anything', async () => {
    await newKeyOf(keys[2]!, 'home_assistant:show')
    await chooseEntity(t('actions.hass.entity'), 'Termostato', 'climate.salon')
    expect(await widgetOf(keys[2]!, 'hass_tile')).toMatchObject({ entity: 'climate.salon', drawing: 'auto' })
    await expect(dialog().$('[data-look="tile"]')).toHaveAttribute('data-state', 'on')
    await expect(dialog().$(`[aria-label="${t('widgets.hass.drawing')}"]`)).toHaveText(expect.stringContaining(t('widgets.hass.drawings.gauge')))
    await shot('hass-display-only')
    await clickOn(dialog().$('[data-look="card"]'))
    expect(await widgetOf(keys[2]!, 'hass_entity')).toMatchObject({ entity: 'climate.salon' })
    await clickOn(dialog().$('[data-look="tile"]'))
    await widgetOf(keys[2]!, 'hass_tile')
    await closeAction()
    await saved()
    const show: Action = { type: 'home_assistant', server, command: { kind: 'show', entity: 'climate.salon' } }
    expect((await storedKey(keys[2]!))!.actions).toEqual([show])

    const before = hass.calls.length
    await button(t('editor.inspector.tryKey')).waitForEnabled()
    await button(t('editor.inspector.tryKey')).click()
    await browser.pause(1000)
    expect(hass.calls.length).toBe(before)
    await expect(tryFailure()).not.toBeExisting()
  })

  it('switches a plug as one more action, without changing how the key looks', async () => {
    await newKeyOf(keys[3]!, 'basic')
    await addAction('home_assistant:switch')
    await chooseEntity(t('actions.hass.entity'), 'Enchufe', 'switch.enchufe')
    await expect($('[data-hass-look]')).not.toBeExisting()
    await closeAction()
    await saved()
    const key = (await storedKey(keys[3]!))!
    expect(key.kind).toBe('basic')
    expect(key.actions).toEqual([{ type: 'home_assistant', server, command: { kind: 'switch', entity: 'switch.enchufe', mode: 'toggle' } }])
    expect(key.appearance.layers.some(l => l.type === 'widget')).toBe(false)
    expect(key.second_state).toBeNull()
  })

  it('keeps the value of a template at the size set for it, or as large as it fits', async () => {
    await newKeyOf(keys[4]!, 'widget:hass_template')
    expect((await widgetOf(keys[4]!, 'hass_template')).style.value_size ?? null).toBeNull()
    const automatic = $(`button[role="switch"][aria-label="${t('widgets.fields.automaticSize')}"]`)
    await automatic.scrollIntoView({ block: 'center' })
    await expect(automatic).toHaveAttribute('data-state', 'checked')
    await expect($(`[aria-label="${t('widgets.fields.valueSize')}"]`)).not.toBeExisting()

    await clickOn(automatic)
    await until(async () => (await widgetOf(keys[4]!, 'hass_template')).style.value_size === 40, 'the size was not set')
    await expect($(`[aria-label="${t('widgets.fields.valueSize')}"]`)).toBeDisplayed()
    await shot('hass-value-size')

    await clickOn(automatic)
    await until(async () => (await widgetOf(keys[4]!, 'hass_template')).style.value_size === null, 'the size is still set')
    await expect($(`[aria-label="${t('widgets.fields.valueSize')}"]`)).not.toBeExisting()
    await saved()
  })
})
