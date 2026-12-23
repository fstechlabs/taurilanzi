import { $, $$, browser, expect } from '@wdio/globals'
import { Key } from 'webdriverio'
import {
  KEY_COUNT,
  addAction,
  chooseType,
  done,
  newKey,
  saved,
  setColor,
  assetBytes,
  button,
  center,
  clickOn,
  dialog,
  dragPoints,
  homePage,
  menuItem,
  named,
  node,
  photoPng,
  pickFile,
  pngSize,
  shot,
  state,
  text,
  unsaved,
} from '../helpers'
import { pieces, t } from '../../texts'

const PREVIEW = 'aside img[src^="deck://localhost/preview/"]'

async function previewSrc() {
  const image = $(PREVIEW)
  await expect(image).toBeDisplayed()
  return await image.getAttribute('src')
}

async function previewChange(previous: string | null) {
  await browser.waitUntil(async () => (await $(PREVIEW).getAttribute('src')) !== previous, {
    timeoutMsg: 'the preview did not change',
  })
  return await previewSrc()
}

async function storedKey(index: number) {
  return homePage(await state()).keys[index]
}

/** A row of the list of additional actions, by its place and its name in the catalog. */
function actionRow(n: number, entry: string) {
  return `[aria-label="${t('actions.list.actionLabel', { n, name: t(`actions.catalog.entries.${entry}.name`) })}"]`
}

describe('the key editor', () => {
  let index: number
  let homeName: string

  before(async () => {
    const home = homePage(await state())
    homeName = home.name
    index = [...Array(KEY_COUNT).keys()].reverse().find(i => !home.keys[i])!
  })

  after(async () => {
    if (await storedKey(index)) {
      await browser.execute(
        (page, index) => (window as any).__TAURI_INTERNALS__.invoke('clear_key', { page, index }),
        (await state()).home_page,
        index,
      )
    }
  })

  it('creates a key with a gradient, an icon, a title and actions', async () => {
    await node(homeName).$(`button[aria-label="${t('dock.key.label', { n: index + 1 })}"]`).click()
    await expect($('[data-choose-type]')).toBeDisplayed()
    await expect($('[data-section="actions"]')).not.toBeExisting()
    await expect($('[data-section="look"]')).not.toBeExisting()
    await shot('0-choose-type')
    await newKey(homeName, index)
    await expect($('[data-key-type-name]')).toHaveText(t('actions.catalog.entries.basic.name'))
    let src = await previewSrc()
    await shot('1-new')

    await text(t('editor.background.gradient')).click()
    await setColor(t('editor.background.from'), '#ff0066')
    await setColor(t('editor.background.to'), '#3300cc')
    src = await previewChange(src)

    const picker = dialog()
    const results = () => picker.$$('button[aria-label*=":"]')
    await button(t('editor.image.searchIcon')).click()
    const search = $(`input[aria-label="${t('icons.picker.search')}"]`)
    await search.setValue('github')
    await browser.waitUntil(async () => (await results().length) > 0, { timeout: 15_000 })
    const firstImage = (await results())[0]!.$('img')
    await browser.waitUntil(async () => await firstImage.getProperty('complete') === true, { timeout: 15_000 })
    expect(await firstImage.getProperty('naturalWidth')).toBeGreaterThan(0)
    await shot('2-icon-search')

    await text(t('icons.picker.multicolor'), picker).click()
    await browser.waitUntil(async () => (await results().length) > 0, { timeout: 15_000 })
    await text(t('icons.picker.stroke'), picker).click()
    await text(t('icons.picker.anyStyle'), picker).click()
    await button(t('icons.picker.clearFilters'), picker).click()
    await expect(text(t('icons.picker.anyColor'), picker)).toHaveAttribute('data-state', 'on')

    await search.setValue('logos:github-icon')
    await picker.$('button[aria-label="logos:github-icon"]').click()
    await expect(picker).not.toBeDisplayed()
    await expect(named(t('editor.image.iconColor'))).not.toBeExisting()

    await button(t('editor.image.searchIcon')).click()
    await expect(text(t('icons.picker.recent'), picker)).toBeDisplayed()
    await expect(picker.$('button[aria-label="logos:github-icon"]')).toBeDisplayed()
    await button(t('icons.collections.label'), picker).click()
    await $(`input[aria-label="${t('icons.collections.searchLabel')}"]`).setValue('lucide')
    await $('//*[@role="option"][contains(normalize-space(), "Lucide")]').click()
    await expect(button(t('icons.collections.label'), picker)).toHaveText(expect.stringContaining('Lucide'))
    await browser.waitUntil(async () => (await results().length) > 0, { timeout: 15_000 })
    const before = await results().length
    await picker.$(`//button[${pieces('icons.picker.loadMore').map(piece => `contains(normalize-space(), "${piece}")`).join(' and ')}]`).click()
    await browser.waitUntil(async () => (await results().length) > before, { timeout: 15_000 })
    await shot('2b-icon-browse')

    await search.setValue('mdi:home')
    await picker.$('button[aria-label="mdi:home"]').click()
    await expect(picker).not.toBeDisplayed()
    await expect(text('mdi:home')).toBeDisplayed()
    await setColor(t('editor.image.iconColor'), '#00ff88')
    src = await previewChange(src)

    await named(t('editor.text.content')).setValue('E2E')
    src = await previewChange(src)

    await clickOn($(`[data-color-picker][aria-label="${t('editor.text.color')}"]`))
    await $('[data-swatch="#22c55e"]').click()
    await browser.pause(300)
    await shot('2c-color-picker')
    await browser.keys(Key.Escape)
    src = await previewChange(src)
    await setColor(t('editor.text.color'), '#ffffff')

    await chooseType('open_url')
    const url = $(`input[aria-label="${t('actions.details.address')}"]`)
    await url.waitForDisplayed()
    await url.setValue('ftp://example.org')
    await expect($$(`//*[normalize-space()="${t('editor.validation.urlScheme')}"]`)[0]).toBeDisplayed()
    await expect($('[data-save-status]')).toHaveText(expect.stringContaining(unsaved('editor.validation.urlScheme')))
    await url.setValue('https://example.org')
    await done()
    await expect($('[data-key-type-name]')).toHaveText(t('actions.catalog.entries.openUrl.name'))
    await expect($('[data-key-type]')).toHaveText(expect.stringContaining(t('actions.summary.openUrl', { url: 'https://example.org' })))

    await addAction('home')
    await expect($(actionRow(1, 'home'))).toBeDisplayed()
    await button(t('actions.list.add')).click()
    await expect($('[data-entry="back"]')).toHaveAttribute('aria-disabled', 'true')
    await browser.keys(Key.Escape)
    await $(`[aria-label="${t('actions.picker.search')}"]`).waitForExist({ reverse: true })
    await addAction('stop_sounds')
    const handle = await center($(`[aria-label="${t('actions.list.dragLabel', { n: 1 })}"]`))
    const below = await center($(actionRow(2, 'stopSounds')))
    await dragPoints(handle, { x: handle.x, y: below.y + 15 })
    await expect($(actionRow(2, 'home'))).toBeDisplayed()
    await shot('3-icon-edited')
    await saved()
    const stored = (await storedKey(index))!
    expect(stored.kind).toBe('action')
    expect(stored.actions).toEqual([{ type: 'open_url', url: 'https://example.org' }, { type: 'stop_sounds' }, { type: 'home' }])
    expect(stored.appearance.background.type).toBe('linear_gradient')
    expect(stored.appearance.layers.map(l => l.type)).toEqual(['image', 'text'])
    const [icon, title] = stored.appearance.layers
    expect(icon).toMatchObject({ icon: 'mdi:home', tint: { r: 0, g: 255, b: 136 } })
    expect(title).toMatchObject({ content: 'E2E', position: 'bottom' })
    await expect(node(homeName).$(`button[aria-label="${t('dock.key.label', { n: index + 1 })}"] img`)).toBeDisplayed()
  })

  it('edits an icon and keeps it vector with its tint', async () => {
    const editor = dialog(t('editor.imageEditor.title'))
    const apply = button(t('editor.imageEditor.apply'), editor)
    await button(t('editor.image.edit')).click()
    await expect(apply).toBeEnabled()
    await button(t('editor.imageEditor.rotateRight'), editor).click()
    await apply.click()
    await expect(editor).not.toBeDisplayed()
    await saved()
    const layer = (await storedKey(index))!.appearance.layers[0]!
    if (layer.type !== 'image') {
      throw new Error('the first layer should be the icon')
    }
    expect(layer.crop?.rotation).toBe(90)
    expect(layer.source).not.toBe(layer.asset)
    const svg = (await assetBytes(layer.asset)).toString()
    expect(svg.startsWith('<svg') && svg.includes('currentColor')).toBe(true)
    expect(layer).toMatchObject({ icon: 'mdi:home', tint: { r: 0, g: 255, b: 136 } })
  })

  it('frames an uploaded photo and keeps the original next to the edited copy', async () => {
    const photo = photoPng()
    const editor = dialog(t('editor.imageEditor.title'))
    const apply = button(t('editor.imageEditor.apply'), editor)
    let src = await previewSrc()

    await pickFile($('input[type=file]'), photo, 'photo.png', 'image/png')
    await expect(editor).toBeDisplayed()
    await expect(apply).toBeEnabled()
    const stage = editor.$(`[aria-label="${t('editor.imageEditor.stage')}"]`)
    const middle = await center(stage)
    await dragPoints(middle, { x: middle.x + 60, y: middle.y + 3 }, 6, true)
    await browser.action('wheel').scroll({ x: middle.x, y: middle.y, deltaY: -200 }).perform()
    await button(t('editor.imageEditor.flipX'), editor).click()
    await button(t('editor.imageEditor.rotateRight'), editor).click()
    await editor.$(`[aria-label="${t('editor.imageEditor.straighten')}"] [role="slider"]`).click()
    await browser.keys([Key.ArrowRight, Key.ArrowRight, Key.ArrowRight])
    const zoomText = await editor.$('.//*[contains(text(), "%")]').getText()
    await shot('4-editor')
    await apply.click()
    await expect(editor).not.toBeDisplayed()
    await expect(text(t('editor.image.edited'))).toBeDisplayed()
    src = await previewChange(src)
    await saved()

    const layer = (await storedKey(index))!.appearance.layers[0]!
    if (layer.type !== 'image' || !layer.crop || !layer.source) {
      throw new Error('the first layer should be the edited photo')
    }
    expect(layer.asset).not.toBe(layer.source)
    expect(layer.crop.x).toBeLessThan(-0.1)
    expect(Math.abs(layer.crop.y)).toBeLessThan(0.01)
    expect(layer.crop.zoom).toBeGreaterThan(1)
    expect(layer.crop.flip_x).toBe(true)
    expect(layer.crop.rotation).toBe(91.5)
    expect((await assetBytes(layer.source)).equals(photo)).toBe(true)
    expect(pngSize(await assetBytes(layer.asset))).toEqual([392, 392])

    await button(t('editor.image.edit')).click()
    await expect(apply).toBeEnabled()
    await expect(text(zoomText, editor)).toBeDisplayed()
    await expect(text('1.5°', editor)).toBeDisplayed()
    await button(t('editor.imageEditor.cancel'), editor).click()
    // Edits of one key a moment apart merge into one undo step; these are separate.
    await browser.pause(1100)
    await button(t('editor.image.original')).click()
    await expect(text(t('editor.image.edited'))).not.toBeExisting()
    await saved()
    await button(t('editor.canvas.undo')).click()
    await expect(text(t('editor.image.edited'))).toBeDisplayed()
    await shot('5-edited')
  })

  it('paints any image in one color, or leaves its own', async () => {
    const colors = $(`[aria-label="${t('editor.image.colors')}"]`)
    await expect(text(t('editor.image.originalColors'), colors)).toHaveAttribute('data-state', 'on')
    await expect($(`[data-color-picker][aria-label="${t('editor.image.iconColor')}"]`)).not.toBeExisting()
    let src = await previewSrc()

    await browser.pause(1100)
    await text(t('editor.image.oneColor'), colors).click()
    await setColor(t('editor.image.iconColor'), '#ff0066')
    src = await previewChange(src)
    await saved()
    const painted = (await storedKey(index))!.appearance.layers[0]!
    expect(painted).toMatchObject({ type: 'image', tint: { r: 255, g: 0, b: 102 } })
    await shot('5b-one-color')

    await browser.pause(1100)
    await text(t('editor.image.originalColors'), colors).click()
    await expect($(`[data-color-picker][aria-label="${t('editor.image.iconColor')}"]`)).not.toBeExisting()
    await previewChange(src)
    await saved()
    expect((await storedKey(index))!.appearance.layers[0]).toMatchObject({ type: 'image', tint: null })
  })

  it('undoes and redoes edits, and clears the key', async () => {
    await browser.pause(1100)
    await named(t('editor.text.content')).setValue('Cambio')
    await saved()
    await button(t('editor.canvas.undo')).click()
    await expect(named(t('editor.text.content'))).toHaveValue('E2E')
    await button(t('editor.canvas.redo')).click()
    await expect(named(t('editor.text.content'))).toHaveValue('Cambio')
    expect((await storedKey(index))!.appearance.layers.at(-1)).toMatchObject({ content: 'Cambio' })

    await button(t('editor.inspector.clearKey')).click()
    await expect($('[data-choose-type]')).toBeDisplayed()
    expect(await storedKey(index)).toBeUndefined()
  })

  it('sets up a key and changes its type from its menu on the canvas', async () => {
    const key = node(homeName).$(`button[aria-label="${t('dock.key.label', { n: index + 1 })}"]`)
    await clickOn(key, { button: 'right' })
    await menuItem(t('editor.type.choose')).click()
    await $('[data-entry="open_url"]').click()
    const url = $(`input[aria-label="${t('actions.details.address')}"]`)
    await url.waitForDisplayed()
    await url.setValue('https://example.org')
    await done()
    await saved()

    await clickOn(key, { button: 'right' })
    await menuItem(t('editor.type.configureLabel', { name: t('actions.catalog.entries.openUrl.name') })).click()
    await expect($(`input[aria-label="${t('actions.details.address')}"]`)).toHaveValue('https://example.org')
    await done()

    await clickOn(key, { button: 'right' })
    await menuItem(t('editor.type.change')).click()
    await expect($(`[aria-label="${t('actions.picker.search')}"]`)).toBeDisplayed()
    await browser.keys(Key.Escape)
    await $(`[aria-label="${t('actions.picker.search')}"]`).waitForExist({ reverse: true })
    expect((await storedKey(index))!.actions).toEqual([{ type: 'open_url', url: 'https://example.org' }])

    await clickOn(key, { button: 'right' })
    await menuItem(t('editor.type.change')).click()
    await $('[data-entry="basic"]').click()
    await $(`[aria-label="${t('actions.picker.search')}"]`).waitForExist({ reverse: true })
    await saved()
    await clickOn(key, { button: 'right' })
    await expect(menuItem(t('editor.type.change'))).toBeDisplayed()
    await expect(menuItem(t('editor.type.configureLabel', { name: t('actions.catalog.entries.basic.name') }))).not.toBeExisting()
    await browser.keys(Key.Escape)
  })
})
