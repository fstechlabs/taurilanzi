import { $, browser, expect } from '@wdio/globals'
import {
  button,
  center,
  clickOn,
  dialog,
  done,
  dragPoints,
  engine,
  menuItem,
  newKey,
  node,
  saved,
  shot,
  state,
} from '../helpers'
import { engineText, t } from '../../texts'

const DEFAULT = engineText('defaults.profile')
const HOME = engineText('profiles.homePage')
const COPY = engineText('profiles.copy', { name: 'Oficina' })
const FINDER = { id: 'com.apple.finder', name: 'Finder' }

function row(name: string) {
  return $(`[data-profile="${name}"]`)
}

async function names() {
  return (await state()).profiles.map(p => p.name)
}

async function profileNamed(name: string) {
  return (await state()).profiles.find(p => p.name === name)!
}

async function until(check: () => Promise<boolean>, timeoutMsg: string) {
  await browser.waitUntil(check, { timeoutMsg })
}

async function openMenu(name: string) {
  await clickOn(button(t('shell.profiles.options', { name })))
}

async function nameIt(title: string, value: string, confirm: string) {
  const form = dialog(title)
  await expect(form).toBeDisplayed()
  await form.$(`[aria-label="${t('shell.profiles.nameLabel')}"]`).setValue(value)
  await button(confirm, form).click()
  await form.waitForExist({ reverse: true })
}

describe('the profiles', () => {
  it('lists the profiles in the sidebar', async () => {
    await expect(row(DEFAULT)).toBeDisplayed()
    await expect(row(DEFAULT)).toHaveAttribute('aria-current', 'true')
  })

  it('creates a profile with an empty home page and switches to it', async () => {
    await button(t('shell.profiles.new')).click()
    await nameIt(t('shell.profiles.new'), 'Trabajo', t('shell.profiles.create'))
    await until(async () => (await names()).includes('Trabajo'), 'the profile was not created')
    const snapshot = await state()
    const created = snapshot.profiles.find(p => p.name === 'Trabajo')!
    expect(snapshot.active_profile).toBe(created.id)
    expect(snapshot.pages.map(p => p.name)).toEqual([HOME])
    expect(Object.keys(snapshot.pages[0]!.keys)).toEqual([])
    await expect(row('Trabajo')).toHaveAttribute('aria-current', 'true')
    await expect(node(HOME)).toBeDisplayed()
  })

  it('steps to the previous and next profile from a key, going around the list', async () => {
    const work = await profileNamed('Trabajo')
    const first = await profileNamed(DEFAULT)
    const games = await engine<string>('create_profile', { name: 'Juegos' })
    await engine('set_profile', { profile: work.id })
    await until(async () => (await state()).active_profile === work.id, 'the profile did not change back')
    const page = (await state()).home_page
    const press = async (expected: string, timeoutMsg: string) => {
      await engine('press_key', { page, index: 0, gesture: 'press' })
      await until(async () => (await state()).active_profile === expected, timeoutMsg)
      await row('Trabajo').click()
      await until(async () => (await state()).active_profile === work.id, 'the profile did not change back')
    }
    const step = async (type: 'previous_profile' | 'next_profile', skip: boolean) => {
      const key = (await state()).pages[0]!.keys[0]!
      await engine('set_key', { page, index: 0, key: { ...key, actions: [{ type, skip_app_profiles: skip }] } })
    }

    await newKey(HOME, 0, 'previous_profile')
    await expect($(`[aria-label="${t('actions.details.skipAppProfiles')}"]`)).toHaveAttribute('aria-checked', 'false')
    await done()
    await saved()
    expect((await state()).pages[0]!.keys[0]!.actions).toEqual([{ type: 'previous_profile', skip_app_profiles: false }])
    await press(first.id, 'the previous profile was not chosen')

    await step('next_profile', false)
    await press(games, 'the next profile was not chosen')

    await engine('link_app', { profile: games, app: { id: 'com.example.game', name: 'Juego' } })
    await press(games, 'a profile of an app was skipped without asking')
    await step('next_profile', true)
    await press(first.id, 'the profile of an app was not skipped')

    await engine('clear_key', { page, index: 0 })
    await engine('delete_profile', { profile: games, everywhere: true })
  })

  it('renames and duplicates a profile', async () => {
    await openMenu('Trabajo')
    await menuItem(t('shell.profiles.menu.rename')).click()
    await nameIt(t('shell.profiles.rename'), 'Oficina', t('shell.profiles.save'))
    await until(async () => (await names()).includes('Oficina'), 'the profile was not renamed')

    await openMenu('Oficina')
    await menuItem(t('shell.profiles.menu.duplicate')).click()
    await until(async () => (await names()).includes(COPY), 'the profile was not duplicated')
    expect(await names()).toEqual([DEFAULT, 'Oficina', COPY])
  })

  it('links apps, shows their icons and keeps an app in one profile', async () => {
    const office = await profileNamed('Oficina')
    await openMenu('Oficina')
    await menuItem(t('shell.profiles.menu.apps')).click()
    const apps = dialog(t('shell.linkedApps.title', { name: 'Oficina' }))
    await expect(apps).toBeDisplayed()
    const finder = apps.$(`//*[@aria-label="${t('shell.linkedApps.running')}"]//button[.//span[normalize-space()="Finder"]]`)
    await finder.waitForDisplayed()
    await finder.click()
    await until(async () => (await profileNamed('Oficina')).apps.some(a => a.id === FINDER.id), 'Finder was not linked')
    await expect(apps.$(`aria/${t('shell.linkedApps.remove', { name: 'Finder' })}`)).toBeDisplayed()
    await shot('profiles-linked-apps')
    await browser.keys('Escape')
    await apps.waitForExist({ reverse: true })
    await expect(row('Oficina').$(`img[src*="app-icon/${FINDER.id}"]`)).toBeDisplayed()

    const copy = await profileNamed(COPY)
    const refused = await browser.execute(async (profile, app) => {
      try {
        await (window as any).__TAURI_INTERNALS__.invoke('link_app', { profile, app })
        return null
      }
      catch (err) {
        return String((err as { message?: string }).message ?? err)
      }
    }, copy.id, FINDER)
    expect(refused).toContain('Finder')
    expect((await profileNamed(COPY)).apps).toEqual([])

    await engine('unlink_app', { profile: office.id, app: FINDER.id })
    await until(async () => (await profileNamed('Oficina')).apps.length === 0, 'Finder was not unlinked')
  })

  it('keeps one profile on the dock until it is let go', async () => {
    const pinned = async () => (await state()).devices[0]!.pinned_profile
    const office = await profileNamed('Oficina')
    await openMenu('Oficina')
    await menuItem(t('shell.profiles.menu.keep')).click()
    await until(async () => await pinned() === office.id, 'the profile was not kept')
    expect((await state()).active_profile).toBe(office.id)
    await expect(row('Oficina').$('[data-profile-pinned]')).toBeDisplayed()
    await shot('profiles-kept')

    await openMenu(COPY)
    await menuItem(t('shell.profiles.menu.keep')).click()
    await expect(row(COPY).$('[data-profile-pinned]')).toBeDisplayed()
    await expect(row('Oficina').$('[data-profile-pinned]')).not.toBeExisting()

    await openMenu(COPY)
    await menuItem(t('shell.profiles.menu.letGo')).click()
    await until(async () => await pinned() === null, 'the profile was not let go')
    await expect($('[data-profile-pinned]')).not.toBeExisting()
  })

  it('reorders the profiles by dragging them', async () => {
    const from = await center(row(DEFAULT))
    const last = await center(row(COPY))
    await dragPoints(from, { x: from.x, y: last.y + 12 })
    await until(async () => (await names()).at(-1) === DEFAULT, 'the profile did not move')
    expect(await names()).toEqual(['Oficina', COPY, DEFAULT])
    await shot('profiles-reordered')
  })

  it('deletes a profile at once and brings it back with undo', async () => {
    await openMenu(COPY)
    await menuItem(t('shell.profiles.menu.delete')).click()
    await expect(dialog()).not.toBeExisting()
    await until(async () => !(await names()).includes(COPY), 'the profile was not deleted')
    await button(t('editor.canvas.undo')).click()
    await until(async () => (await names()).includes(COPY), 'undo did not bring it back')
  })

  it('never deletes the last profile', async () => {
    for (const name of [COPY, 'Oficina']) {
      await engine('delete_profile', { profile: (await profileNamed(name)).id, everywhere: true })
    }
    await until(async () => (await names()).length === 1, 'the profiles were not deleted')
    await openMenu(DEFAULT)
    await expect(menuItem(t('shell.profiles.menu.delete'))).toBeDisabled()
    await browser.keys('Escape')
  })

  it('turns off switching by the app in front from the settings', async () => {
    await $('a[href="/settings"]').click()
    await clickOn($(`//*[@role="tab"][normalize-space()="${t('settings.tabs.profiles')}"]`))
    const toggle = $(`[aria-label="${t('settings.profiles.follow')}"]`)
    await expect(toggle).toHaveAttribute('aria-checked', 'true')
    await toggle.click()
    await until(async () => !(await state()).preferences.profiles!.follow_apps, 'the setting was not saved')
    await clickOn(row(DEFAULT))
    await expect(node(engineText('defaults.homePage'))).toBeDisplayed()
  })
})
