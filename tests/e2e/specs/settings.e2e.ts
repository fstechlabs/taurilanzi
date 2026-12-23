import { $, browser, expect } from '@wdio/globals'
import {
  KEY_COUNT,
  button,
  chooseOption,
  dialog,
  clickOn,
  homePage,
  newKey,
  photoPng,
  pickFile,
  saved,
  setColor,
  shot,
  state,
} from '../helpers'
import { t } from '../../texts'

async function preferences() {
  return (await state()).preferences
}

async function tab(name: string) {
  await clickOn($(`//*[@role="tab"][normalize-space()="${name}"]`))
  await $(`//*[@role="tab"][normalize-space()="${name}"][@aria-selected="true"]`).waitForExist()
}

async function until(check: () => Promise<boolean>, timeoutMsg: string) {
  await browser.waitUntil(check, { timeoutMsg })
}

describe('the settings', () => {
  it('shows the account in the sidebar, which leads to the cloud', async () => {
    const account = $('[data-sidebar-account]')
    await expect(account).toBeDisplayed()
    await expect(account).toHaveText(expect.stringContaining(t('shell.sidebar.account')))
    await expect(account).toHaveText(expect.stringContaining(t('shell.sidebar.connect')))
  })

  it('opens from the sidebar with every section', async () => {
    await $('aside a[href="/settings"]').click()
    await expect($(`h1=${t('settings.title')}`)).toBeDisplayed()
    await expect($(`[aria-label="${t('settings.general.language')}"]`)).toBeExisting()
    await tab(t('settings.tabs.dock'))
    await expect($(`[aria-label="${t('settings.dock.brightnessLabel')}"]`)).toBeExisting()
    await shot('settings')
    await tab(t('settings.tabs.idle'))
    await expect($(`[aria-label="${t('settings.idle.images')}"] button[aria-label="${t('editor.scenes.sunset')}"]`)).toHaveAttribute('aria-pressed', 'true')
    await shot('settings-screensaver')
  })

  it('saves the dock and what happens while locked or idle', async () => {
    await tab(t('settings.tabs.dock'))
    await chooseOption(t('settings.dock.sleepLabel'), '10 min')
    await tab(t('settings.tabs.idle'))
    await chooseOption(t('settings.idle.idleLabel'), '5 min')
    await clickOn(button(t('settings.idle.off')))
    const aurora = $(`button[aria-label="${t('editor.scenes.aurora')}"]`)
    await aurora.scrollIntoView({ block: 'center' })
    await clickOn(aurora)

    await until(async () => {
      const { screensaver } = await preferences()
      return screensaver?.idle_minutes === 5
        && screensaver?.on_lock === 'off'
        && screensaver?.image?.type === 'scene'
        && screensaver.image.scene === 'aurora'
    }, 'the preferences were not saved')
    await until(async () => (await state()).settings.sleep_minutes === 10, 'the sleep time was not saved')
    await expect(aurora).toHaveAttribute('aria-pressed', 'true')
    await expect(button(t('settings.idle.tryOnDock'))).toBeDisabled()
  })

  it('frames an image of your own for the screensaver and edits it again', async () => {
    const editor = dialog(t('editor.imageEditor.title'))
    const apply = button(t('editor.imageEditor.apply'), editor)
    await pickFile($(`input[aria-label="${t('settings.idle.imageLabel')}"]`), photoPng(800, 400), 'mine.png', 'image/png')
    await expect(editor).toBeDisplayed()
    await expect(apply).toBeEnabled()
    await shot('settings-screensaver-editor')
    await button(t('editor.imageEditor.rotateRight'), editor).click()
    await apply.click()
    await expect(editor).not.toBeDisplayed()

    await until(async () => {
      const image = (await preferences()).screensaver?.image
      return image?.type === 'custom' && image.crop?.rotation === 90 && image.source !== image.asset
    }, 'the framed image was not chosen')
    await expect($(`button[aria-label="${t('settings.idle.yourImage')}"]`)).toHaveAttribute('aria-pressed', 'true')

    await button(t('settings.idle.editImage')).click()
    // Closing unmounts the dialog, so the reopened one is found again.
    const reopened = dialog(t('editor.imageEditor.title'))
    await expect(reopened).toBeDisplayed()
    await expect(button(t('editor.imageEditor.apply'), reopened)).toBeEnabled()
    await button(t('editor.imageEditor.cancel'), reopened).click()
    await expect(reopened).not.toBeDisplayed()
  })

  it('creates keys in the style chosen for new keys', async () => {
    await tab(t('settings.tabs.new-keys'))
    await setColor(t('settings.newKeys.backgroundLabel'), '#1d4ed8')
    await until(async () => (await preferences()).new_keys?.background?.b === 0xD8, 'the style was not saved')

    await clickOn($('[data-profile][aria-current="true"]'))
    const home = homePage(await state())
    const index = [...Array(KEY_COUNT).keys()].reverse().find(i => !home.keys[i])!
    await newKey(home.name, index)
    await saved()
    const key = homePage(await state()).keys[index]!
    expect(key.appearance.background).toEqual({ type: 'solid', color: { r: 0x1D, g: 0x4E, b: 0xD8 } })
  })
})
