// Runs with a virtual D200X connected (run.ts): dials and page buttons work like keys.
import { $, browser, expect } from '@wdio/globals'
import { Key } from 'webdriverio'
import {
  addAction,
  button,
  center,
  clickOn,
  drag,
  dragPoints,
  engine,
  homePage,
  menuItem,
  node,
  pageById,
  shot,
  state,
} from '../helpers'
import { t } from '../../texts'

const OTHER = 'E2E Otra'
const PREVIOUS = 15
const NEXT = 16
const [FIRST_DIAL, SECOND_DIAL, LAST_DIAL] = [17, 18, 19] as const

function control(page: string, index: number) {
  return node(page).$(`:is([data-dial-slot], [data-page-button-slot])[data-index="${index}"] > button`)
}

async function until(check: () => Promise<boolean>, timeoutMsg: string) {
  await browser.waitUntil(check, { timeoutMsg })
}

describe('dials and page buttons', () => {
  let home: string
  let homeName: string
  let other: string

  const keysOf = async (page: string) => pageById(await state(), page).keys
  const shown = async () => (await state()).path.at(-1)

  async function shiftDrag(from: ReturnType<typeof control>, to: ReturnType<typeof control>) {
    await browser.action('key').down(Key.Shift).perform(true)
    await dragPoints(await center(from), await center(to), 12, true, undefined, true)
    await browser.action('key').up(Key.Shift).perform()
  }

  before(async () => {
    await until(async () => (await state()).devices.some(d => d.model === 'ulanzi.d200x'), 'the virtual dock did not connect')
    const dock = (await state()).devices.find(d => d.model === 'ulanzi.d200x')!
    await clickOn($(`[data-dock="${dock.name}"]`).$(`span[title="${dock.name}"]`))
    await clickOn($(`[data-dock="${dock.name}"]`).$('[data-profile]'))
    await until(async () => (await state()).device_id === dock.id, 'the dock was not shown')
    home = (await state()).home_page
    homeName = homePage(await state()).name
    other = await engine<string>('create_page', { name: OTHER, position: { x: 0, y: 900 } })
    await node(OTHER).waitForExist()
    await button(t('editor.canvas.fitAll')).click()
    await browser.pause(1500)
  })

  it('moves a dial by dragging it, and never onto a key', async () => {
    const volume = (await keysOf(home))[LAST_DIAL]
    expect(volume?.turns).toBeDefined()
    await drag(control(homeName, LAST_DIAL), control(homeName, FIRST_DIAL), true)
    await until(async () => Boolean((await keysOf(home))[FIRST_DIAL]), 'the dial did not move')
    const moved = await keysOf(home)
    expect(moved[FIRST_DIAL]).toEqual(volume)
    expect(moved[LAST_DIAL]).toBeUndefined()

    await drag(control(homeName, FIRST_DIAL), node(homeName).$('[data-key-slot][data-index="12"]'), true)
    await browser.pause(300)
    expect(await keysOf(home)).toEqual(moved)
  })

  it('copies a dial to another page with Shift, asking before it replaces one', async () => {
    const original = (await keysOf(home))[FIRST_DIAL]
    await shiftDrag(control(homeName, FIRST_DIAL), control(OTHER, SECOND_DIAL))
    await until(async () => Boolean((await keysOf(other))[SECOND_DIAL]), 'the dial was not copied')
    expect((await keysOf(other))[SECOND_DIAL]).toEqual(original)
    expect((await keysOf(home))[FIRST_DIAL]).toEqual(original)
    await expect($('[data-dial-inspector]')).toBeDisplayed()

    await shiftDrag(control(homeName, FIRST_DIAL), control(OTHER, SECOND_DIAL))
    await expect($('[data-replace-key]')).toHaveText(expect.stringContaining(t('dock.dial.replaceTitle')))
    await button(t('editor.canvas.cancel')).click()
    await $('[data-replace-key]').waitForExist({ reverse: true })
  })

  it('copies and pastes a dial from its menu, and never onto a page button', async () => {
    await clickOn(control(homeName, FIRST_DIAL), { button: 'right' })
    await menuItem(t('dock.dial.copy')).click()
    await clickOn(control(OTHER, PREVIOUS), { button: 'right' })
    await expect(menuItem(t('dock.pageButton.paste'))).toBeDisabled()
    await browser.keys(Key.Escape)
    await clickOn(control(OTHER, FIRST_DIAL), { button: 'right' })
    await menuItem(t('dock.dial.paste')).click()
    await until(async () => Boolean((await keysOf(other))[FIRST_DIAL]), 'the dial was not pasted')
    expect((await keysOf(other))[FIRST_DIAL]).toEqual((await keysOf(home))[FIRST_DIAL])
    await engine('clear_key', { page: other, index: FIRST_DIAL })
  })

  it('duplicates and empties a dial from its menu', async () => {
    await clickOn(control(OTHER, SECOND_DIAL), { button: 'right' })
    await menuItem(t('dock.dial.duplicate')).click()
    await until(async () => Boolean((await keysOf(other))[LAST_DIAL]), 'the dial was not duplicated')
    await clickOn(control(OTHER, LAST_DIAL), { button: 'right' })
    await menuItem(t('dock.dial.remove')).click()
    await until(async () => !(await keysOf(other))[LAST_DIAL], 'the dial was not emptied')
  })

  it('draws a line to a page from a dial and from a page button', async () => {
    for (const index of [LAST_DIAL, PREVIOUS]) {
      await drag(node(homeName).$(`.vue-flow__handle[data-handleid="key-${index}"]`), node(OTHER))
      await until(async () => (await keysOf(home))[index]?.actions[0]?.type === 'open_page', `control ${index} got no line`)
      await engine('clear_key', { page: home, index })
    }
  })

  it('changes the page with a button that has no actions, and runs them once it has', async () => {
    await engine('show_page', { page: home })
    await clickOn(control(homeName, NEXT))
    const inspector = $('[data-page-button-inspector]')
    await expect(inspector).toHaveText(expect.stringContaining(t('editor.pageButton.goesOn')))
    await expect(inspector.$('[data-try-gesture="long_press"]')).toBeDisabled()
    await inspector.$('[data-try-gesture="press"]').click()
    await until(async () => await shown() === other, 'the page did not change')
    await engine('show_page', { page: home })

    await addAction('home')
    await until(async () => (await keysOf(home))[NEXT]?.actions[0]?.type === 'home', 'the action was not saved')
    await shot('page-button')
    await engine('press_key', { page: home, index: NEXT, gesture: 'press' })
    await browser.pause(300)
    expect(await shown()).toBe(home)
  })

  it('copies a page button with Shift and gives it its page change back when emptied', async () => {
    await shiftDrag(control(homeName, NEXT), control(OTHER, PREVIOUS))
    await until(async () => (await keysOf(other))[PREVIOUS]?.actions[0]?.type === 'home', 'the button was not copied')
    await clickOn(control(homeName, NEXT), { button: 'right' })
    await menuItem(t('dock.pageButton.remove')).click()
    await until(async () => !(await keysOf(home))[NEXT], 'the button was not emptied')
    await engine('press_key', { page: home, index: NEXT, gesture: 'press' })
    await until(async () => await shown() === other, 'the page did not change')
  })

  it('keeps the edit of a dial on it when another is selected right after', async () => {
    await clickOn(control(OTHER, FIRST_DIAL))
    await $('[data-dial-inspector]').waitForDisplayed()
    await $('[data-dial-list="press"]').$(`button*=${t('actions.list.add')}`).click()
    await $('[data-entry="home"]').waitForDisplayed()
    await $('[data-entry="home"]').click()
    await clickOn(control(OTHER, LAST_DIAL))
    await until(async () => (await keysOf(other))[FIRST_DIAL]?.actions[0]?.type === 'home', 'the edit was lost')
    expect((await keysOf(other))[LAST_DIAL]).toBeUndefined()
  })
})
