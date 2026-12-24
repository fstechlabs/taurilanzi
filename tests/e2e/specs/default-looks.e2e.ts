import { $, browser, expect } from '@wdio/globals'
import { chooseType, done, engine, homePage, KEY_COUNT, named, newKey, saved, settingsDialog, shot, state } from '../helpers'
import { engineText, t } from '../../texts'

describe('the title and icon an action brings', () => {
  let index: number
  let homeName: string
  let home: string

  before(async () => {
    const page = homePage(await state())
    home = page.id
    homeName = page.name
    index = [...Array(KEY_COUNT).keys()].reverse().find(i => !page.keys[i])!
  })

  after(async () => {
    if (homePage(await state()).keys[index]) {
      await engine('clear_key', { page: home, index })
    }
  })

  /** The icon and the title of the key as saved. */
  async function look() {
    const layers = homePage(await state()).keys[index]?.appearance.layers ?? []
    const image = layers.find(layer => layer.type === 'image')
    const text = layers.find(layer => layer.type === 'text')
    return [image?.type === 'image' ? image.icon : null, text?.type === 'text' ? text.content : null]
  }

  async function looks(icon: string | null, title: string | null) {
    await browser.waitUntil(async () => JSON.stringify(await look()) === JSON.stringify([icon, title]), {
      timeout: 5000,
      timeoutMsg: `the key does not show ${icon} and ${title}`,
    }).catch(async (err) => {
      throw new Error(`${(err as Error).message}, but ${JSON.stringify(await look())}`)
    })
  }

  it('are there as soon as the action is chosen', async () => {
    await newKey(homeName, index, 'home')
    await looks('lucide:house', engineText('looks.home'))
    await browser.pause(400)
    await shot('default-looks-1-home')
  })

  it('follow the action, and say what it knows', async () => {
    await chooseType('open_url')
    await (await settingsDialog()).$('input').setValue('https://www.example.com/some/page')
    await looks('lucide:globe', 'example.com')
    await done()
    await browser.pause(400)
    await shot('default-looks-2-site')
  })

  it('leave a title of the user alone', async () => {
    await named(t('editor.text.content')).setValue('Mine')
    await saved()
    await chooseType('media:mute')
    await done()
    await looks('lucide:volume-x', 'Mine')
  })

  it('change again once the title is the one of the action', async () => {
    await named(t('editor.text.content')).setValue(engineText('looks.media.mute'))
    await saved()
    await chooseType('back')
    await looks(null, engineText('defaults.back'))
  })

  it('go away with the action', async () => {
    await chooseType('widget:digital_clock')
    await done()
    await looks(null, null)
  })
})
