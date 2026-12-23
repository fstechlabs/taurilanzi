import { $, $$, browser, expect } from '@wdio/globals'
import { Key } from 'webdriverio'
import type { LayerConfig, Widget } from '../../../src-nuxt/app/ipc/bindings'
import {
  button,
  chooseOption,
  chooseType,
  clickOn,
  done,
  fill,
  homePage,
  node,
  pngSize,
  saved,
  settingsDialog,
  shot,
  state,
} from '../helpers'
import { engineText, t } from '../../texts'

const WIDE_KEY = 13
const HOME = engineText('defaults.homePage')
const PREVIEW = 'aside img[src^="deck://localhost/preview/"]'

async function wideLayers(): Promise<LayerConfig[]> {
  return homePage(await state()).keys[WIDE_KEY]!.appearance.layers
}

async function widget(): Promise<Widget | undefined> {
  const layer = (await wideLayers()).find(l => l.type === 'widget')
  return layer?.type === 'widget' ? layer.widget : undefined
}

async function toggle(name: string) {
  const view = t('widgets.fields.view')
  const item = $(`//button[@aria-label="${view}" or ancestor::*[@aria-label="${view}"]][normalize-space()="${name}"]`)
  await item.scrollIntoView({ block: 'center' })
  await clickOn(item)
}

async function keyImage(): Promise<string> {
  const snapshot = await state()
  return browser.execute(async (page, index) => {
    const bytes = new Uint8Array(await (await fetch(`deck://localhost/key/${page}/${index}?live=${Date.now()}`)).arrayBuffer())
    let binary = ''
    bytes.forEach((b) => { binary += String.fromCharCode(b) })
    return btoa(binary)
  }, snapshot.home_page, WIDE_KEY)
}

async function keyImageSize() {
  return pngSize(Buffer.from(await keyImage(), 'base64'))
}

describe('live content on the wide key', () => {
  before(async () => {
    await clickOn(node(HOME).$(`button[aria-label="${t('dock.key.label', { n: WIDE_KEY + 1 })}"]`))
    await expect($(`//*[normalize-space()="${t('editor.inspector.wideKey')} · ${HOME}"]`)).toBeDisplayed()
  })

  it('makes the key a clock under its text and keeps the preview ticking', async () => {
    await chooseType('widget:digital_clock')
    await settingsDialog()
    await saved()
    expect(homePage(await state()).keys[WIDE_KEY]!.kind).toBe('widget')
    expect((await wideLayers()).map(l => l.type)).toEqual(['widget', 'text'])
    expect(await widget()).toMatchObject({ kind: 'digital_clock', seconds: false, hour12: false })

    const toggleSeconds = $(`[aria-label="${t('widgets.fields.showSeconds')}"]`)
    await toggleSeconds.scrollIntoView({ block: 'center' })
    await toggleSeconds.click()
    await saved()
    expect(await widget()).toMatchObject({ kind: 'digital_clock', seconds: true })

    const first = await $(PREVIEW).getAttribute('src')
    await browser.waitUntil(async () => (await $(PREVIEW).getAttribute('src')) !== first, {
      timeout: 4000,
      timeoutMsg: 'the preview of a clock did not refresh',
    })
    expect(await keyImageSize()).toEqual([452, 196])
    await shot('widget-clock')
  })

  it('shows the system monitor as a graph over a period typed in minutes', async () => {
    await expect($(`[aria-label="${t('widgets.fields.live')}"]`)).not.toBeExisting()
    await done()
    await chooseType('widget:system_monitor')
    await settingsDialog()
    await saved()
    expect(await widget()).toMatchObject({ kind: 'system_monitor', graph: false })

    await toggle(t('widgets.fields.graph'))
    await saved()
    expect(await widget()).toMatchObject({ kind: 'system_monitor', graph: true, minutes: 5 })

    const minutes = $(`[aria-label="${t('widgets.fields.graphMinutes')}"]`)
    await fill(minutes, '90')
    await saved()
    expect(await widget()).toMatchObject({ graph: true, minutes: 90 })
    await expect($('//*[normalize-space()="· 1 h 30 min"]')).toBeDisplayed()

    await fill(minutes, '5000')
    await saved()
    expect(await widget()).toMatchObject({ minutes: 1440 })
    await shot('widget-monitor-graph')

    await toggle(t('widgets.fields.bars'))
    await saved()
    expect(await widget()).toMatchObject({ graph: false })
  })

  it('switches to another live content and shows the network as a graph', async () => {
    await done()
    await chooseType('widget:analog_clock')
    await settingsDialog()
    await saved()
    expect(await widget()).toMatchObject({ kind: 'analog_clock', seconds: true, date: true })

    await done()
    await chooseType('widget:network')
    await settingsDialog()
    await saved()
    await toggle(t('widgets.fields.graph'))
    await saved()
    expect(await widget()).toMatchObject({ kind: 'network', graph: true, minutes: 5 })
    expect(await keyImageSize()).toEqual([452, 196])
    await shot('widget-network-graph')
  })

  it('counts down to a date with its own label', async () => {
    await done()
    await chooseType('widget:countdown')
    await settingsDialog()
    await fill($(`[aria-label="${t('widgets.fields.countdownTarget')}"]`), '2099-12-31T23:59')
    await fill($(`[aria-label="${t('widgets.fields.countdownLabel')}"]`), 'Fin de siglo')
    await saved()
    expect(await widget()).toMatchObject({ kind: 'countdown', target: '2099-12-31T23:59', label: 'Fin de siglo' })
  })

  it('shows several live contents as a carousel, the next one on each press', async () => {
    const kinds = async () => (await wideLayers()).flatMap(l => (l.type === 'widget' ? [l.widget.kind] : []))
    await done()
    await chooseType('carousel')
    await settingsDialog()
    await saved()
    expect(homePage(await state()).keys[WIDE_KEY]!.kind).toBe('carousel')
    expect(await kinds()).toEqual(['digital_clock', 'calendar'])
    await expect($('[data-key-type-name]')).toHaveText(t('actions.catalog.entries.carousel.name'))

    await clickOn($(`//button[@role="tab"][normalize-space()="2. ${t('widgets.kinds.calendar')}"]`))
    await chooseOption(t('widgets.fields.live'), t('widgets.kinds.moon'))
    await saved()
    expect(await kinds()).toEqual(['digital_clock', 'moon'])
    await clickOn(button(t('widgets.fields.addLabel')))
    await saved()
    expect(await kinds()).toHaveLength(3)
    await expect($$('[data-widget-tab]')).toBeElementsArrayOfSize(3)
    await shot('widget-carousel')

    await clickOn($(`[aria-label="${t('widgets.fields.live')}"]`))
    await expect($(`//*[@role="option"][normalize-space()="${t('widgets.kinds.timer')}"][@data-disabled]`)).toExist()
    await browser.keys(Key.Escape)
    await clickOn($$('[data-widget-tab] button:not([role="tab"])')[2]!)
    await saved()
    expect(await kinds()).toEqual(['digital_clock', 'moon'])
    await done()

    const clock = await keyImage()
    await clickOn(button(t('editor.inspector.tryKey')))
    await browser.waitUntil(async () => (await keyImage()) !== clock, {
      timeout: 4000,
      timeoutMsg: 'a press did not move on to the moon',
    })
    await shot('widget-several')

    await $('[data-configure-type]').click()
    await settingsDialog()
    await clickOn(button(t('widgets.fields.removeWidget', { name: t('widgets.kinds.moon') })))
    await saved()
    expect(await kinds()).toEqual(['digital_clock'])
    await expect($$('[data-widget-tab]')).toBeElementsArrayOfSize(1)
    await expect($$('[data-widget-tab] button:not([role="tab"])')).toBeElementsArrayOfSize(0)
  })

  it('leaves the rest of the key when it changes type', async () => {
    await done()
    await chooseType('basic')
    await saved()
    expect(homePage(await state()).keys[WIDE_KEY]!.kind).toBe('basic')
    expect((await wideLayers()).map(l => l.type)).toEqual(['text'])
    await expect(button(t('editor.inspector.clearKey'))).toBeDisplayed()
  })
})
