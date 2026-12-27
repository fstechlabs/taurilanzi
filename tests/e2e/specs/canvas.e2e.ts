import { $, $$, browser, expect } from '@wdio/globals'
import { Key } from 'webdriverio'
import type { Snapshot } from '../../../src-nuxt/app/ipc/bindings'
import {
  KEY_COUNT,
  button,
  center,
  clickAt,
  clickOn,
  dialog,
  drag,
  dragBy,
  dragPoints,
  engine,
  homePage,
  menuItem,
  node,
  pageById,
  pointOnLine,
  shot,
  state,
  text,
  keyTitle,
} from '../helpers'
import { engineText, t } from '../../texts'

const OBS = 'E2E OBS'

function keyButton(page: string, index: number) {
  return node(page).$(`button[aria-label="${t('dock.key.label', { n: index + 1 })}"]`)
}

function handle(page: string, index: number) {
  return node(page).$(`.vue-flow__handle[data-handleid="key-${index}"]`)
}

/** Pulls the line from a point `at` of its length, `miss` pixels below it, by (dx, dy). */
async function pullLine(line: WebdriverIO.Element, at: number, dx: number, dy: number, miss = 0) {
  const point = await pointOnLine(line, at)
  const from = { x: point.x, y: point.y + miss }
  await dragPoints(from, { x: from.x + dx, y: from.y + dy }, 10, false, line.$('path.link-hit'))
}

async function clickLine(line: WebdriverIO.Element) {
  await clickAt(await pointOnLine(line, 0.25), { on: line.$('path.link-hit') })
}

async function settle() {
  await browser.pause(500)
}

/** ⌘ or Ctrl and a letter, wherever the focus is. */
async function shortcut(key: string) {
  await browser.execute((key: string) => {
    const mac = navigator.userAgent.includes('Mac')
    const target = document.activeElement ?? document.body
    target.dispatchEvent(new KeyboardEvent('keydown', { key, metaKey: mac, ctrlKey: !mac, bubbles: true, cancelable: true }))
  }, key)
}

describe('the canvas', () => {
  let home: string
  let homeName: string
  let free: number
  let existing: Set<string>
  let created: string

  const line = () => $(`.vue-flow__edge[data-id="${home}:${free}"]`)
  const nodes = () => $$('.vue-flow__node')
  const bends = async () => {
    const action = homePage(await state()).keys[free]?.actions[0]
    return action?.type === 'open_page' ? action.waypoints ?? [] : []
  }

  before(async () => {
    const snapshot = await state()
    home = snapshot.home_page
    homeName = homePage(snapshot).name
    existing = new Set(snapshot.pages.map(p => p.id))
    free = [...Array(KEY_COUNT).keys()].find(i => !homePage(snapshot).keys[i])!
    await expect(nodes()).toBeElementsArrayOfSize(existing.size)
  })

  // Only what this suite created: its pages and the key it used.
  after(async () => {
    const snapshot = await state()
    for (const page of snapshot.pages.filter(p => !existing.has(p.id))) {
      await engine('delete_page', { page: page.id })
    }
    if (homePage(await state()).keys[free]) {
      await engine('clear_key', { page: home, index: free })
    }
  })

  it('creates, moves and renames a page', async () => {
    await button(t('editor.canvas.newPage')).click()
    await expect(nodes()).toBeElementsArrayOfSize(existing.size + 1)
    await settle()
    const page = (await state()).pages.find(p => !existing.has(p.id))!
    created = page.id
    expect(page.name).toBe(engineText('pages.numbered', { number: existing.size + 1 }))
    expect(page.keys[0]?.actions).toEqual([{ type: 'back' }])

    const header = node(page.name).$('.page-drag')
    const start = await center(header)
    await dragPoints({ x: start.x - 60, y: start.y }, { x: start.x + 320, y: start.y + 60 }, 10)
    await settle()
    expect(pageById(await state(), created).position).not.toEqual(page.position)
    await button(t('editor.canvas.fitAll')).click()
    await settle()

    await button(t('editor.page.options', { name: page.name }), node(page.name)).click()
    await menuItem(t('editor.page.rename')).click()
    await $(`input[aria-label="${t('editor.canvas.pageName')}"]`).setValue(OBS)
    await button(t('editor.canvas.save'), dialog(t('editor.canvas.rename'))).click()
    await expect(node(OBS)).toBeDisplayed()
    await button(t('editor.canvas.fitAll')).click()
    await settle()
    await shot('canvas-1-two-pages')
  })

  it('links a key to a page with a line', async () => {
    await drag(handle(homeName, free), node(OBS))
    await expect(line()).toBeExisting()
    expect(homePage(await state()).keys[free]?.actions).toEqual([{ type: 'open_page', page: created }])
    expect(homePage(await state()).keys[free]?.kind).toBe('action')
    await shot('canvas-2-linked')

    await drag(handle(OBS, 3), node(OBS))
    await browser.pause(1000)
    await expect($(`.vue-flow__edge[data-id^="${created}:"]`)).not.toBeExisting()
  })

  it('shows the line as what the key is, and sends a page to the dock', async () => {
    await keyButton(OBS, 0).click()
    await expect(text(keyTitle(1, OBS))).toBeDisplayed()
    await expect($('[data-key-type-name]')).toHaveText(t('actions.catalog.entries.back.name'))

    await keyButton(homeName, free).click()
    await expect($('[data-key-type-name]')).toHaveText(t('actions.catalog.entries.openPage.name'))
    await expect($('[data-key-type]')).toHaveText(expect.stringContaining(t('actions.summary.openPage', { name: OBS })))

    await button(t('editor.page.options', { name: OBS }), node(OBS)).click()
    await menuItem(t('editor.page.show')).click()
    await expect(text(t('editor.page.onDock'), node(OBS))).toBeDisplayed()
    expect((await state()).path).toEqual([home, created])
  })

  it('bends lines: pulling makes a point, points move and a double click deletes them', async () => {
    const pane = await $('.vue-flow__pane').getLocation()
    await clickAt({ x: Math.round(pane.x + 30), y: Math.round(pane.y + 400) })
    await clickLine(await line().getElement())
    await expect(button(t('editor.link.remove'))).toBeDisplayed()
    // The open inspector narrows the canvas: the home page may have fallen out of view.
    await button(t('editor.canvas.fitAll')).click()
    await settle()

    await pullLine(await line().getElement(), 0.25, 0, 140, 9)
    await settle()
    const first = await bends()
    expect(first).toHaveLength(1)
    await expect($('[data-bend="0"]')).toBeDisplayed()
    await dragBy($('[data-bend="0"]'), 60, 0)
    await settle()
    const moved = await bends()
    expect(moved).toHaveLength(1)
    expect(moved[0]!.x).toBeGreaterThan(first[0]!.x + 30)
    await shot('canvas-4-bent-line')
    await clickOn($('[data-bend="0"]'), { double: true })
    await settle()
    expect(await bends()).toEqual([])
    await pullLine(await line().getElement(), 0.3, 0, 120)
    await settle()
    await pullLine(await line().getElement(), 0.8, 0, -100)
    await settle()
    expect(await bends()).toHaveLength(2)
  })

  it('removes a line together with its key', async () => {
    await clickLine(await line().getElement())
    await button(t('editor.link.remove')).click()
    await expect(line()).not.toBeExisting()
    expect(homePage(await state()).keys[free]).toBeUndefined()
  })

  it('moves between keys with the arrows and deletes the selected key with Delete', async () => {
    await button(t('editor.canvas.fitAll')).click()
    await settle()
    const where = async () => node(homeName).getLocation()
    const before = await where()
    await keyButton(homeName, 0).click()
    await expect(text(keyTitle(1, homeName))).toBeDisplayed()
    await browser.keys(Key.ArrowRight)
    await expect(text(keyTitle(2, homeName))).toBeDisplayed()
    await browser.keys(Key.ArrowDown)
    await expect(text(keyTitle(7, homeName))).toBeDisplayed()
    await browser.action('key').down(Key.Shift).down(Key.ArrowRight).up(Key.ArrowRight).up(Key.Shift).perform()
    await settle()
    expect(await where()).toEqual(before)

    await drag(handle(homeName, free), node(OBS))
    await expect(line()).toBeExisting()
    await keyButton(homeName, free).click()
    await clickOn(text(t('editor.inspector.preview', { size: '196 × 196' })))
    // A real click there would also take the focus off the key; the made-up one does not.
    await browser.execute(() => (document.activeElement as HTMLElement | null)?.blur())
    await browser.keys(Key.Backspace)
    await settle()
    expect(homePage(await state()).keys[free]).toBeDefined()

    // Edits of one key a moment apart merge into one undo step; these are separate.
    await browser.pause(1100)
    await keyButton(homeName, free).click()
    await browser.keys(Key.Delete)
    await expect(line()).not.toBeExisting()
    expect(homePage(await state()).keys[free]).toBeUndefined()
    await button(t('editor.canvas.undo')).click()
    await expect(line()).toBeExisting()
    await engine('clear_key', { page: home, index: free })
    await expect(line()).not.toBeExisting()
  })

  it('moves keys within a page and swaps them across pages', async () => {
    await drag(keyButton(OBS, 0), keyButton(OBS, 6), true)
    await settle()
    let keys = pageById(await state(), created).keys
    expect(Object.keys(keys)).toEqual(['6'])
    expect(keys[6]?.actions).toEqual([{ type: 'back' }])
    await expect($(`//*[contains(normalize-space(), "${keyTitle(7, OBS)}")]`)).toBeDisplayed()

    await drag(handle(homeName, free), node(OBS))
    await expect(line()).toBeExisting()
    await drag(keyButton(homeName, free), keyButton(OBS, 6), true)
    await expect(line()).not.toBeExisting()
    const snapshot: Snapshot = await state()
    keys = pageById(snapshot, created).keys
    expect(keys[6]?.actions).toEqual([])
    expect(homePage(snapshot).keys[free]?.actions).toEqual([{ type: 'back' }])
    await shot('canvas-3-moved')
  })

  it('deletes the selected line and its key with Delete', async () => {
    await engine('clear_key', { page: home, index: free })
    await drag(handle(homeName, free), node(OBS))
    await expect(line()).toBeExisting()
    await clickLine(await line().getElement())
    await browser.keys(Key.Delete)
    await expect(line()).not.toBeExisting()
    expect(homePage(await state()).keys[free]).toBeUndefined()
  })

  it('opens the app\'s own menus on right click', async () => {
    const prevented = await browser.execute(() => {
      const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true })
      document.querySelector('aside')!.dispatchEvent(event)
      return event.defaultPrevented
    })
    expect(prevented).toBe(true)

    await drag(handle(homeName, free), node(OBS))
    await expect(line()).toBeExisting()
    await clickOn(keyButton(homeName, free), { button: 'right' })
    await menuItem(t('dock.key.remove')).click()
    await expect(line()).not.toBeExisting()
    expect(homePage(await state()).keys[free]).toBeUndefined()

    const before = (await state()).pages.length
    const pane = await $('.vue-flow__pane').getLocation()
    await clickAt({ x: Math.round(pane.x + 40), y: Math.round(pane.y + 100) }, { button: 'right' })
    await menuItem(t('editor.canvas.newPageHere')).click()
    await expect(nodes()).toBeElementsArrayOfSize(before + 1)
    const extra = (await state()).pages.find(p => !existing.has(p.id) && p.id !== created)!
    await engine('delete_page', { page: extra.id })
    await expect(nodes()).toBeElementsArrayOfSize(before)

    await clickOn(node(OBS).$('.page-drag'), { button: 'right' })
    await expect(menuItem(t('editor.page.rename'))).toBeDisplayed()
    await browser.keys(Key.Escape)
    await expect($('[role="menu"]')).not.toBeExisting()
  })

  it('deletes a page and the lines into it', async () => {
    await drag(handle(homeName, free), node(OBS))
    await expect(line()).toBeExisting()
    await button(t('editor.page.options', { name: OBS }), node(OBS)).click()
    await menuItem(t('editor.page.remove')).click()
    await expect(nodes()).toBeElementsArrayOfSize(existing.size)
    await expect(line()).not.toBeExisting()
    const snapshot = await state()
    expect(homePage(snapshot).keys[free]?.actions).toEqual([])
    expect(snapshot.path).toEqual([home])

    await button(t('editor.canvas.undo')).click()
    await expect(node(OBS)).toBeDisplayed()
    await expect(line()).toBeExisting()
    expect(homePage(await state()).keys[free]?.actions).toEqual([{ type: 'open_page', page: created }])
    expect(homePage(await state()).keys[free]?.kind).toBe('action')
    await button(t('editor.canvas.redo')).click()
    await expect(node(OBS)).not.toBeExisting()
  })

  it('duplicates a key next to it, or onto a page of its own when its page is full', async () => {
    const full = await engine<string>('create_page', { name: 'E2E Llena', position: { x: 0, y: 600 } })
    await button(t('editor.canvas.fitAll')).click()
    await settle()
    await clickOn(keyButton('E2E Llena', 0), { button: 'right' })
    await menuItem(t('dock.key.duplicate')).click()
    await settle()
    expect(Object.keys(pageById(await state(), full).keys)).toEqual(['0', '1'])

    for (const index of [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]) {
      await engine('copy_key', { from: { page: full, index: 0 }, to: { page: full, index } })
    }
    const before = (await state()).pages.length
    await clickOn(keyButton('E2E Llena', 0), { button: 'right' })
    await menuItem(t('dock.key.duplicate')).click()
    await expect(nodes()).toBeElementsArrayOfSize(before + 1)
    const snapshot = await state()
    const copy = snapshot.pages.find(p => !existing.has(p.id) && p.id !== full)!
    expect(Object.keys(copy.keys)).toEqual(['0', '1'])
    expect(copy.keys[0]?.actions).toEqual([{ type: 'back' }])
    expect(copy.keys[1]).toEqual(pageById(snapshot, full).keys[0])
    await expect($(`//*[contains(normalize-space(), "${keyTitle(2, copy.name)}")]`)).toBeDisplayed()
    // The canvas brings the new page into view: centred on it.
    await browser.waitUntil(() => browser.execute((name) => {
      const page = document.querySelector(`.vue-flow__node:has([data-page="${name}"])`)!.getBoundingClientRect()
      const pane = document.querySelector('.vue-flow')!.getBoundingClientRect()
      return Math.abs(page.x + page.width / 2 - (pane.x + pane.width / 2)) < 20
    }, copy.name))
  })

  it('copies a key by dragging it with Shift, asking before it replaces another', async () => {
    const page = await engine<string>('create_page', { name: 'E2E Copias', position: { x: 0, y: 1200 } })
    await engine('set_key', { page, index: 4, key: homePage(await state()).keys[0] })
    await button(t('editor.canvas.fitAll')).click()
    await settle()
    const copyDrag = async (from: number, to: number) => {
      await browser.action('key').down(Key.Shift).perform(true)
      await dragPoints(await center(keyButton('E2E Copias', from)), await center(keyButton('E2E Copias', to)), 12, true, undefined, true)
      await browser.action('key').up(Key.Shift).perform()
    }
    const keys = async () => pageById(await state(), page).keys

    await copyDrag(0, 3)
    await expect($(`//*[contains(normalize-space(), "${keyTitle(4, 'E2E Copias')}")]`)).toBeDisplayed()
    let now = await keys()
    expect(now[3]).toEqual(now[0])

    const other = now[4]
    await copyDrag(0, 4)
    await expect($('[data-replace-key]')).toBeDisplayed()
    await shot('canvas-6-replace')
    await button(t('editor.canvas.cancel')).click()
    await $('[data-replace-key]').waitForExist({ reverse: true })
    expect((await keys())[4]).toEqual(other)

    await copyDrag(0, 4)
    await button(t('dock.key.replace')).click()
    await browser.waitUntil(async () => (await keys())[4]?.actions[0]?.type === 'back', { timeoutMsg: 'the key was not replaced' })
    now = await keys()
    expect(now[4]).toEqual(now[0])
  })
  it('pastes a copied key on other pages and profiles, from the menu and with the keyboard', async () => {
    const page = await engine<string>('create_page', { name: 'E2E Pegar', position: { x: 0, y: 1800 } })
    await button(t('editor.canvas.fitAll')).click()
    await settle()
    const paste = menuItem(t('dock.key.paste'))
    const back = pageById(await state(), page).keys[0]

    await clickOn(keyButton('E2E Pegar', 5), { button: 'right' })
    await expect(paste).toBeDisabled()
    await browser.keys(Key.Escape)
    await clickOn(keyButton('E2E Pegar', 0), { button: 'right' })
    await menuItem(t('dock.key.copy')).click()
    await clickOn(keyButton('E2E Pegar', 5), { button: 'right' })
    await paste.click()
    await browser.waitUntil(async () => Boolean(pageById(await state(), page).keys[5]), { timeoutMsg: 'the key was not pasted' })
    expect(pageById(await state(), page).keys[5]).toEqual(back)

    await clickOn(keyButton('E2E Pegar', 5))
    await shortcut('c')
    await clickOn(keyButton('E2E Pegar', 7))
    await shortcut('v')
    await browser.waitUntil(async () => Boolean(pageById(await state(), page).keys[7]), { timeoutMsg: 'the shortcut did not paste' })

    await clickOn(keyButton('E2E Pegar', 0))
    await shortcut('v')
    await expect($('[data-replace-key]')).toBeDisplayed()
    await button(t('editor.canvas.cancel')).click()
    await $('[data-replace-key]').waitForExist({ reverse: true })

    const first = (await state()).active_profile
    const profile = await engine<string>('create_profile', { name: 'E2E Destino' })
    await engine('set_profile', { profile })
    await browser.waitUntil(async () => (await state()).active_profile === profile)
    const target = homePage(await state())
    await browser.pause(1500)
    await clickOn(keyButton(target.name, 2), { button: 'right' })
    await paste.click()
    await browser.waitUntil(async () => Boolean(homePage(await state()).keys[2]), { timeoutMsg: 'the key was not pasted in the other profile' })
    expect(homePage(await state()).keys[2]).toEqual(back)

    await engine('set_profile', { profile: first })
    await engine('delete_profile', { profile, everywhere: true })
  })
})
