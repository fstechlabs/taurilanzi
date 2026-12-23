import { execFileSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { cpSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { $, browser, expect } from '@wdio/globals'
import type { CloudStatus, PluginCatalog } from '../../../src-nuxt/app/ipc/bindings'
import { FakeCloud, SETTINGS_ID } from '../fake-cloud'
import { CLOUD_PORT, STORE_PORT, button, clickOn, dialog, engine, menuItem, shot, state } from '../helpers'
import { engineText, t } from '../../texts'

const cloud = new FakeCloud(CLOUD_PORT)
const PLUGIN = 'com.taurilanzi.e2e.counter'
const PACKAGE = 'com.taurilanzi.e2e.ulanziPlugin'

/** The community catalog, with the test plugin, as a store serves it: a ZIP with its folder. */
function catalogServer() {
  const work = mkdtempSync(join(tmpdir(), 'taurilanzi-cloud-catalog-'))
  cpSync(join(import.meta.dirname, '..', 'fixtures', PACKAGE), join(work, PACKAGE), { recursive: true })
  execFileSync('/usr/bin/zip', ['-qr', join(work, 'package.zip'), PACKAGE], { cwd: work })
  const zip = readFileSync(join(work, 'package.zip'))
  rmSync(work, { recursive: true, force: true })
  const base = `http://127.0.0.1:${STORE_PORT}`
  const catalog = { plugins: [{ id: PACKAGE, name: 'Counter', version: '1.0.0', platforms: [], downloadUrl: `${base}/package.zip` }] }
  return createServer((req, res) => {
    const body = req.url === '/catalog.json' ? JSON.stringify(catalog) : req.url === '/package.zip' ? zip : null
    res.writeHead(body ? 200 : 404)
    res.end(body ?? '')
  })
}

async function pluginHere() {
  return (await engine<PluginCatalog>('plugin_catalog')).plugins.some(p => p.id === PLUGIN)
}
const SYNC_WAIT = 20_000
/** The app asks the cloud for other computers' changes once a minute. */
const CHECK_WAIT = 75_000

function row(name: string) {
  return $(`[data-profile="${name}"]`)
}

function mark(name: string, state: 'synced' | 'pending' | 'local') {
  return row(name).$(`[data-profile-cloud="${state}"]`)
}

async function names() {
  return (await state()).profiles.map(p => p.name)
}

async function idOf(name: string) {
  return (await state()).profiles.find(p => p.name === name)!.id
}

async function status() {
  return await engine<CloudStatus>('cloud_status')
}

function cloudName(id: string) {
  const head = cloud.head(id)
  return head?.deleted ? null : head?.content.profile.name
}

async function until(check: () => boolean | Promise<boolean>, timeoutMsg: string, timeout = SYNC_WAIT) {
  await browser.waitUntil(async () => await check(), { timeout, timeoutMsg })
}

async function openMenu(name: string) {
  await row(name).moveTo()
  await clickOn(button(t('shell.profiles.options', { name })))
}

async function cloudTab() {
  await $('[data-sidebar-account]').click()
  await $(`//*[@role="tab"][normalize-space()="${t('settings.tabs.cloud')}"][@aria-selected="true"]`).waitForExist()
}

/** Waits for the sync that `start` begins to end. */
async function synced(start: () => Promise<unknown>) {
  const before = (await status()).last_sync
  await start()
  await until(async () => {
    const now = await status()
    return !now.syncing && now.last_sync !== before
  }, 'the sync did not end')
}

async function syncNow() {
  await cloudTab()
  await synced(() => clickOn(button(t('settings.cloud.syncNow'))))
}

async function syncButton() {
  await synced(() => clickOn($('[data-sidebar-sync]')))
}

/** What another computer of the account uploads: a copy of a profile it had, under another id and name. */
function profileFromElsewhere(id: string, name: string) {
  const content = [...cloud.documents.values()]
    .filter(d => d.kind === 'profile')
    .flatMap(d => d.versions)
    .find(v => v.content)!.content
  return { schema: 2, profile: { ...structuredClone(content.profile), id, name, apps: [] } }
}

describe('the cloud', () => {
  const catalog = catalogServer()

  before(async () => {
    await cloud.start()
    await new Promise<void>(resolve => catalog.listen(STORE_PORT, '127.0.0.1', resolve))
  })

  after(async () => {
    if (await pluginHere()) {
      await engine('uninstall_plugin', { id: PLUGIN })
    }
    await cloud.stop()
    catalog.close()
  })

  it('offers to connect from the account in the sidebar', async () => {
    await expect($('[data-sidebar-account]')).toHaveText(expect.stringContaining(t('shell.sidebar.connect')))
    await expect($('[data-sidebar-cloud]')).not.toBeExisting()
    await expect(row(engineText('defaults.profile')).$('[data-profile-cloud]')).not.toBeExisting()
    await cloudTab()
    await expect(button(t('settings.cloud.signIn'))).toBeDisplayed()
    await shot('cloud-signed-out')
  })

  it('connects this computer through the browser and uploads everything', async () => {
    await clickOn(button(t('settings.cloud.signIn')))
    await until(async () => (await status()).signed_in, 'the computer did not connect')
    const id = await idOf(engineText('defaults.profile'))
    await until(() => cloudName(id) === engineText('defaults.profile') && cloud.documents.has(SETTINGS_ID), 'nothing went up')
    const [device] = [...cloud.tokens.values()]
    expect(device!.name.length).toBeGreaterThan(0)
    await expect(mark(engineText('defaults.profile'), 'synced')).toBeExisting()
    await expect($('[data-sidebar-cloud="synced"]')).toBeDisplayed()
    await expect($('[data-sidebar-sync]')).not.toBeExisting()
    await expect(button(t('settings.cloud.stop'))).toBeDisplayed()
    await shot('cloud-signed-in')
  })

  it('marks what changed here and uploads it with the sync button', async () => {
    const id = await idOf(engineText('defaults.profile'))
    await engine('rename_profile', { profile: id, name: 'Editado' })
    await expect(mark('Editado', 'pending')).toBeExisting()
    await expect($('[data-sidebar-cloud="pending"]')).toBeDisplayed()
    await shot('cloud-pending')
    await syncButton()
    expect(cloudName(id)).toBe('Editado')
    await expect(mark('Editado', 'synced')).toBeExisting()
    await $('[data-sidebar-sync]').waitForExist({ reverse: true, timeout: SYNC_WAIT })
  })

  it('tells when other computers changed something and brings it', async () => {
    const id = await idOf('Editado')
    const head = cloud.head(id)!
    const now = new Date().toISOString()
    cloud.push(id, 'profile', { parent: head.id, editedAt: now, deleted: false, content: profileFromElsewhere(id, 'Desde otro equipo') })
    const other = randomUUID()
    cloud.push(other, 'profile', { parent: null, editedAt: now, deleted: false, content: profileFromElsewhere(other, 'Nuevo de otro equipo') })

    await $('[data-sidebar-sync]').waitForDisplayed({ timeout: CHECK_WAIT, timeoutMsg: 'the app did not notice the changes in the cloud' })
    await expect($('[data-sidebar-cloud="pending"]')).toBeDisplayed()
    await syncButton()
    expect(await names()).toEqual(['Desde otro equipo', 'Nuevo de otro equipo'])
    await expect(mark('Nuevo de otro equipo', 'synced')).toBeExisting()
  })

  it('deletes a synced profile here only and brings it back', async () => {
    const id = await idOf('Nuevo de otro equipo')
    await openMenu('Nuevo de otro equipo')
    await menuItem(t('shell.profiles.menu.delete')).click()
    const ask = dialog(t('shell.profiles.deleteTitle', { name: 'Nuevo de otro equipo' }))
    await expect(ask).toBeDisplayed()
    await shot('cloud-delete')
    await button(t('shell.profiles.deleteHere'), ask).click()
    await until(async () => !(await names()).includes('Nuevo de otro equipo'), 'the profile was not deleted here')

    await syncNow()
    expect(cloudName(id)).toBe('Nuevo de otro equipo')
    expect((await status()).elsewhere.map(p => p.name)).toEqual(['Nuevo de otro equipo'])
    await expect($(`//section[.//h2[normalize-space()="${t('settings.cloud.elsewhere')}"]]`)).toHaveText(expect.stringContaining('Nuevo de otro equipo'))
    await clickOn(button(t('settings.cloud.bringBack')))
    await until(async () => (await names()).includes('Nuevo de otro equipo'), 'the profile did not come back')
  })

  it('deletes a synced profile on every computer', async () => {
    const id = await idOf('Nuevo de otro equipo')
    await openMenu('Nuevo de otro equipo')
    await menuItem(t('shell.profiles.menu.delete')).click()
    await button(t('shell.profiles.deleteEverywhere'), dialog(t('shell.profiles.deleteTitle', { name: 'Nuevo de otro equipo' }))).click()
    await until(async () => !(await names()).includes('Nuevo de otro equipo'), 'the profile was not deleted')
    await $('[data-sidebar-sync]').waitForDisplayed({ timeout: SYNC_WAIT, timeoutMsg: 'the deletion was not pending' })
    await syncButton()
    expect(cloud.head(id)!.deleted).toBe(true)
    expect((await status()).elsewhere).toEqual([])
  })

  it('keeps a profile here only, with or without the copy of the others', async () => {
    const id = await idOf('Desde otro equipo')
    await openMenu('Desde otro equipo')
    await menuItem(t('shell.profiles.menu.local')).click()
    const ask = dialog(t('shell.profiles.localTitle', { name: 'Desde otro equipo' }))
    await expect(ask).toBeDisplayed()
    await button(t('shell.profiles.localKeepCloud'), ask).click()
    await expect(mark('Desde otro equipo', 'local')).toBeExisting()
    await shot('cloud-local')
    await syncNow()
    expect(cloudName(id)).toBe('Desde otro equipo')
    expect((await status()).elsewhere).toEqual([])

    await openMenu('Desde otro equipo')
    await menuItem(t('shell.profiles.menu.sync')).click()
    await until(async () => !(await state()).profiles.find(p => p.id === id)!.local, 'the profile is still local')
    await engine('rename_profile', { profile: id, name: 'Vuelve al cloud' })
    await syncNow()
    expect(cloudName(id)).toBe('Vuelve al cloud')
    await expect(mark('Vuelve al cloud', 'synced')).toBeExisting()

    await openMenu('Vuelve al cloud')
    await menuItem(t('shell.profiles.menu.local')).click()
    await button(t('shell.profiles.localRemoveCloud'), dialog(t('shell.profiles.localTitle', { name: 'Vuelve al cloud' }))).click()
    await expect(mark('Vuelve al cloud', 'local')).toBeExisting()
    await syncNow()
    expect(cloud.head(id)!.deleted).toBe(true)
    expect(await names()).toContain('Vuelve al cloud')
  })

  it('syncs the passwords of the servers with the settings', async () => {
    const server = randomUUID()
    await engine('save_integration', { integration: { kind: 'obs', id: server, name: 'OBS', host: '127.0.0.1', port: 4455 } })
    await engine('obs_set_password', { server, password: 'hunter2' })
    await syncNow()
    const settings = cloud.head(SETTINGS_ID)!.content
    expect(settings.secrets[`obs:${server}`]).toBe('hunter2')
    expect(settings.integrations.map((i: { id: string }) => i.id)).toContain(server)
    expect(Object.keys(settings.secrets)).not.toContain('cloud:token')
  })

  it('says so when the account is full', async () => {
    cloud.full = true
    await engine('set_device', { device: (await state()).device_id, settings: { brightness: 33, sleep_minutes: 0 } })
    await cloudTab()
    await clickOn(button(t('settings.cloud.syncNow')))
    await until(async () => (await status()).problem === engineText('cloud.problems.full'), 'the full account was not shown')
    await expect($('[data-sidebar-cloud="problem"]')).toBeDisplayed()
    await shot('cloud-full')
    cloud.full = false
    await syncNow()
    expect((await status()).problem).toBeNull()
    await expect($('[data-sidebar-cloud="problem"]')).not.toBeExisting()
  })

  it('installs the plugins of the other computers, and not again those uninstalled here', async () => {
    const head = cloud.head(SETTINGS_ID)!
    const plugins = { ...head.content.plugins, [PLUGIN]: { name: 'Test counter', catalog: PACKAGE }, 'com.someone.from.file': { name: 'Desde un fichero' } }
    cloud.push(SETTINGS_ID, 'settings', { parent: head.id, editedAt: new Date().toISOString(), deleted: false, content: { ...head.content, plugins } })

    await syncNow()
    expect(await pluginHere()).toBe(true)
    expect((await status()).missing_plugins).toEqual([{ id: 'com.someone.from.file', name: 'Desde un fichero', reason: 'from_file' }])
    await expect($('[data-missing-plugin="com.someone.from.file"]')).toHaveText(expect.stringContaining(t('settings.cloud.missingReasons.from_file')))
    await shot('cloud-missing-plugin')

    await engine('uninstall_plugin', { id: PLUGIN })
    await syncNow()
    expect(await pluginHere()).toBe(false)
    expect(cloud.head(SETTINGS_ID)!.content.plugins[PLUGIN]).toEqual({ name: 'Test counter', catalog: PACKAGE })

    await engine('install_store_plugin', { id: PACKAGE })
    expect(await pluginHere()).toBe(true)
  })

  it('stops and resumes syncing', async () => {
    await cloudTab()
    await clickOn(button(t('settings.cloud.stop')))
    await until(async () => (await status()).paused, 'the sync did not stop')
    await expect(button(t('settings.cloud.resume'))).toBeDisplayed()
    await clickOn(button(t('settings.cloud.resume')))
    await until(async () => !(await status()).paused, 'the sync did not resume')
  })

  it('disconnects and, connected again, lets the user choose what to keep', async () => {
    await cloudTab()
    await clickOn(button(t('settings.cloud.signOutButton')))
    await until(async () => !(await status()).signed_in, 'the computer did not disconnect')
    expect([...cloud.tokens.values()].every(t => t.revoked)).toBe(true)
    await expect($('[data-sidebar-account]')).toHaveText(expect.stringContaining(t('shell.sidebar.connect')))
    await expect($('[data-profile-cloud="synced"]')).not.toBeExisting()
    await expect(mark('Vuelve al cloud', 'local')).toBeExisting()

    const local = await idOf('Vuelve al cloud')
    const there = randomUUID()
    cloud.push(there, 'profile', { parent: null, editedAt: new Date().toISOString(), deleted: false, content: profileFromElsewhere(there, 'Solo en el cloud') })

    await clickOn(button(t('settings.cloud.signIn')))
    const join = dialog(t('cloudJoin.title'))
    await join.waitForDisplayed({ timeout: SYNC_WAIT })
    await shot('cloud-join')
    await button(t('cloudJoin.merge'), join).click()
    await until(async () => (await names()).includes('Solo en el cloud'), 'the cloud\'s profiles did not come')
    expect(await names()).toEqual(['Vuelve al cloud', 'Solo en el cloud'])
    expect(cloud.head(local)!.deleted).toBe(true)
    await expect(mark('Solo en el cloud', 'synced')).toBeExisting()
  })
})
