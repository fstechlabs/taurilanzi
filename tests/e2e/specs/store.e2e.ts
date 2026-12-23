import { execFileSync } from 'node:child_process'
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { $, $$, browser, expect } from '@wdio/globals'
import type { PluginCatalog } from '../../../src-nuxt/app/ipc/bindings'
import { STORE_PORT, button, engine, menuItem, shot, fixtureTexts } from '../helpers'
import { LANGUAGE, t } from '../../texts'

const PLUGIN = 'com.taurilanzi.e2e.counter'
const FOLDER = 'com.taurilanzi.e2e.ulanziPlugin'
const PYTHON = 'com.taurilanzi.e2e.python'
const PYTHON_FOLDER = 'com.taurilanzi.e2e.python.ulanziPlugin'
const STREAM_DOCK = 'com.taurilanzi.streamdock'
const STREAM_DOCK_FOLDER = 'com.taurilanzi.streamdock.sdPlugin'
const OPEN_ACTION = 'com.taurilanzi.openaction'
const ARCHIVED = 'com.taurilanzi.archived'
const FIXTURES = join(import.meta.dirname, '..', 'fixtures')
const BASE = `http://127.0.0.1:${STORE_PORT}`
const ICON = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5" fill="#38bdf8"/></svg>'
const SHOT = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 9" width="320" height="180"><rect width="16" height="9" fill="#334155"/></svg>'

/** The package as a store serves it: a ZIP with the plugin folder at its root. */
function packageOf(folder: string, version: string, work: string) {
  const dir = join(work, `${folder}-${version}`)
  cpSync(join(FIXTURES, folder), join(dir, folder), { recursive: true })
  const manifest = join(dir, folder, 'manifest.json')
  writeFileSync(manifest, readFileSync(manifest, 'utf8').replace('"Version": "1.0.0"', `"Version": "${version}"`))
  const zip = join(work, `${folder}-${version}.zip`)
  execFileSync('/usr/bin/zip', ['-qr', zip, folder], { cwd: dir })
  return readFileSync(zip)
}

/** The Stream Dock fixture as another plugin, as OpenDeck's stores serve Stream Deck plugins. */
function streamDeckPackage(id: string, work: string) {
  const dir = join(work, id)
  const folder = `${id}.sdPlugin`
  cpSync(join(FIXTURES, STREAM_DOCK_FOLDER), join(dir, folder), { recursive: true })
  for (const file of ['manifest.json', 'es.json']) {
    const path = join(dir, folder, file)
    writeFileSync(path, readFileSync(path, 'utf8').replaceAll(STREAM_DOCK, id))
  }
  const zip = join(work, `${id}.zip`)
  execFileSync('/usr/bin/zip', ['-qr', zip, folder], { cwd: dir })
  return readFileSync(zip)
}

async function installed(id: string) {
  return (await engine<PluginCatalog>('plugin_catalog')).plugins.find(p => p.id === id)
}

describe('plugins of the stores', () => {
  const work = mkdtempSync(join(tmpdir(), 'taurilanzi-store-'))
  const packages = { '1.0.0': packageOf(FOLDER, '1.0.0', work), '1.1.0': packageOf(FOLDER, '1.1.0', work) }
  const python = packageOf(PYTHON_FOLDER, '1.0.0', work)
  const streamDock = packageOf(STREAM_DOCK_FOLDER, '1.0.0', work)
  const openAction = streamDeckPackage(OPEN_ACTION, work)
  const archived = streamDeckPackage(ARCHIVED, work)
  // Its four sections are sorted by repository each: official, native, for devices, Stream Deck.
  const catalogue = {
    'com.taurilanzi.oa.official': { name: 'Official', author: 'OpenAction', repository: 'https://github.com/zz/official', description: 'From the project.' },
    'com.taurilanzi.oa.native': { name: 'Native', author: 'Someone', repository: 'https://github.com/mm/native', description: 'Made for OpenAction.' },
    'com.taurilanzi.oa.device': { name: 'A dock', author: 'Someone', repository: 'https://github.com/dd/device', description: 'Drives a dock.' },
    [OPEN_ACTION]: { name: 'OpenAction counter', author: 'Taurilanzi', repository: 'https://github.com/aa/counter', description: 'An open Stream Deck plugin.' },
  }
  const archive = [
    {
      id: ARCHIVED,
      name: 'Archived counter',
      author: 'Taurilanzi',
      link: 'https://github.com/taurilanzi/archived',
      version: '1.0.0',
      download: `https://appstore.elgato.com/streamDeckPlugin/${ARCHIVED}/1.0.0/${ARCHIVED}.streamDeckPlugin`,
    },
  ]
  const release = [{ tag_name: 'v1.0.0', assets: [{ name: `${OPEN_ACTION}.streamDeckPlugin`, browser_download_url: `${BASE}/openaction.zip` }] }]
  let offered: keyof typeof packages = '1.0.0'
  const catalog = () => ({
    plugins: [
      {
        id: FOLDER,
        name: 'Counter',
        author: 'Taurilanzi',
        version: offered,
        description: 'Counts presses.',
        longDescription: 'Counts every press of its key.',
        i18n: { [LANGUAGE]: { name: 'Community counter', description: 'Translated.' } },
        icon: `${BASE}/icon.svg`,
        screenshots: [`${BASE}/shot.svg`],
        deviceTypes: ['deck'],
        platforms: ['mac', 'windows'],
        tags: ['prueba'],
        downloads: 20,
        downloadUrl: `${BASE}/package.zip`,
        sourceUrl: 'https://github.com/taurilanzi/counter',
        security: { status: 'clean' },
      },
      {
        id: 'com.taurilanzi.risky.ulanziPlugin',
        name: 'Risky',
        author: 'Someone',
        version: '2.0.0',
        description: 'Downloads from anywhere.',
        deviceTypes: ['deck', 'dial'],
        platforms: ['mac'],
        downloads: 5,
        downloadUrl: 'https://downloads.example.com/risky.zip',
        security: { status: 'findings', high: 2 },
      },
      {
        id: 'com.taurilanzi.windows.ulanziPlugin',
        name: 'Only Windows',
        version: '1.0.0',
        platforms: ['windows'],
        downloadUrl: `${BASE}/package.zip`,
      },
      {
        id: 'com.taurilanzi.dial.ulanziPlugin',
        name: 'Only dials',
        version: '1.0.0',
        deviceTypes: ['dial'],
        downloadUrl: `${BASE}/package.zip`,
      },
    ],
  })
  const marketplace = {
    succ: true,
    data: [
      {
        id: 7,
        os: ['mac', 'windows'],
        productName: 'Eco en Python',
        author: 'Taurilanzi',
        uuid: PYTHON,
        version: '1.0.0',
        popular: 40,
        classify: 4,
        contentType: 'Herramientas',
        overview: 'Se conecta desde Python.',
        device: ['D200'],
        iconUrl: `${BASE}/icon.svg`,
        fileUrl: `${BASE}/python.zip`,
      },
      {
        id: 8,
        os: ['mac', 'windows'],
        productName: 'Solo para el D100',
        uuid: 'com.taurilanzi.d100',
        version: '1.0.0',
        device: ['D100H'],
        fileUrl: `${BASE}/python.zip`,
      },
    ],
  }
  const space = {
    code: 200,
    data: {
      list: [
        {
          id: '77',
          name: 'Contador de Mirabox',
          author: 'MiraBox',
          version: '1.0.0',
          overview: 'Suma con el protocolo de Stream Deck.',
          type: '12',
          types: [{ name: 'Video' }],
          headUrl: `${BASE}/icon.svg`,
          download: `${BASE}/${STREAM_DOCK_FOLDER}`,
          mac: 1,
          win: 1,
          downloads: 10,
          price: 0,
          priceRmb: 0,
          freeMembership: '0',
        },
        {
          id: '78',
          name: 'De pago',
          version: '1.0.0',
          download: `${BASE}/${STREAM_DOCK_FOLDER}`,
          mac: 1,
          win: 1,
          price: 6,
        },
      ],
    },
  }
  const server = createServer((req, res) => {
    const files: Record<string, [string, string | Buffer]> = {
      '/catalog.json': ['application/json', JSON.stringify(catalog())],
      '/marketplace/product/list': ['application/json', JSON.stringify(marketplace)],
      '/space/interface/user/productInfo/list': ['application/json', JSON.stringify(space)],
      [`/${STREAM_DOCK_FOLDER}`]: ['application/zip', streamDock],
      '/icon.svg': ['image/svg+xml', ICON],
      '/shot.svg': ['image/svg+xml', SHOT],
      '/package.zip': ['application/zip', packages[offered]],
      '/python.zip': ['application/zip', python],
      '/openaction/catalogue.json': ['application/json', JSON.stringify(catalogue)],
      [`/openaction/icons/${OPEN_ACTION}.png`]: ['image/svg+xml', ICON],
      '/github/repos/aa/counter/releases': ['application/json', JSON.stringify(release)],
      '/openaction.zip': ['application/zip', openAction],
      '/archive/catalogue.json': ['application/json', JSON.stringify(archive)],
      [`/archive/icons/${ARCHIVED}.png`]: ['image/svg+xml', ICON],
      [`/archive/rezipped/${ARCHIVED}.zip`]: ['application/zip', archived],
    }
    const path = (req.url ?? '').split('?')[0]!
    if (path === '/github/aa/counter/releases/latest') {
      res.writeHead(302, { location: `${BASE}/github/aa/counter/releases/tag/v1.0.0` })
      res.end()
      return
    }
    const file = files[path]
    res.writeHead(file ? 200 : 404, { 'content-type': file?.[0] ?? 'text/plain' })
    res.end(file?.[1] ?? '')
  })
  const details = () => $('[data-store-details]')
  const count = () => $('[data-store-count]')
  const plugins = (n: number) => t('plugins.store.count', n)

  before(async () => {
    await new Promise<void>(resolve => server.listen(STORE_PORT, '127.0.0.1', resolve))
  })

  after(async () => {
    for (const id of [PLUGIN, PYTHON, STREAM_DOCK, OPEN_ACTION, ARCHIVED]) {
      if (await installed(id)) {
        await engine('uninstall_plugin', { id })
      }
    }
    server.close()
    rmSync(work, { recursive: true, force: true })
  })

  it('lists what runs on a Mac with a D200 from every store, the free ones, in the app\'s language', async () => {
    await button(t('plugins.list.add')).click()
    await expect($('[data-store-dialog]')).toBeDisplayed()
    await expect($(`[aria-label="${t('plugins.store.searchLabel')}"]`)).toBeFocused()
    const counter = $(`[data-store-plugin="${FOLDER}"]`)
    await counter.waitForDisplayed({ timeout: 15_000 })
    await expect(counter).toHaveText(expect.stringContaining('Community counter'))
    await expect($('[data-store-plugin="ulanzi:7"]')).toHaveText(expect.stringContaining(t('plugins.store.from.ulanzi')))
    await expect($('[data-store-plugin="com.taurilanzi.risky.ulanziPlugin"]')).toBeDisplayed()
    await expect($('[data-store-plugin="mirabox:77"]')).toHaveText(expect.stringContaining(t('plugins.store.from.mirabox')))
    await expect($('[data-store-plugin="mirabox:78"]')).not.toBeExisting()
    await expect($('[data-store-plugin="ulanzi:8"]')).not.toBeExisting()
    await expect($('[data-store-plugin="com.taurilanzi.windows.ulanziPlugin"]')).not.toBeExisting()
    await expect($('[data-store-plugin="com.taurilanzi.dial.ulanziPlugin"]')).not.toBeExisting()
    await expect($(`[data-store-plugin="openaction:${OPEN_ACTION}"]`)).toHaveText(expect.stringContaining(t('plugins.store.from.open_action')))
    await expect($(`[data-store-plugin="elgato:${ARCHIVED}"]`)).toHaveText(expect.stringContaining(t('plugins.store.from.elgato_archive')))
    await expect($('[data-store-plugin="openaction:com.taurilanzi.oa.device"]')).not.toBeExisting()
    await expect(count()).toHaveText(plugins(8))
    const order = await $$('[data-store-plugin]').map(p => p.getAttribute('data-store-plugin'))
    // The first of each store, then by name; stores that count no downloads last.
    expect(order).toEqual([
      FOLDER,
      'mirabox:77',
      'ulanzi:7',
      'com.taurilanzi.risky.ulanziPlugin',
      `elgato:${ARCHIVED}`,
      'openaction:com.taurilanzi.oa.native',
      'openaction:com.taurilanzi.oa.official',
      `openaction:${OPEN_ACTION}`,
    ])
    await browser.waitUntil(async () => await counter.$('img').getProperty('naturalWidth') as number > 0, { timeoutMsg: 'the icon did not load' })
    await button(t('plugins.store.reload')).click()
    await expect(count()).toHaveText(plugins(8))
    await button(t('plugins.store.manual')).click()
    for (const item of [t('plugins.list.fromZip'), t('plugins.list.fromFolder'), t('plugins.list.reload'), t('plugins.list.openFolder')]) {
      await expect(menuItem(item)).toBeDisplayed()
    }
    await browser.keys('Escape')
    await expect($('[data-store-dialog]')).toBeDisplayed()
    await shot('store-catalog')
  })

  it('filters by status, store, category and words, counting each choice', async () => {
    await expect($('[data-store-source="ulanzi"]')).toHaveText(expect.stringContaining('1'))
    await expect($('[data-store-source="community"]')).toHaveText(expect.stringContaining('2'))
    await expect($('[data-store-source="mirabox"]')).toHaveText(expect.stringContaining('1'))
    await expect($('[data-store-source="open_action"]')).toHaveText(expect.stringContaining('3'))
    await expect($('[data-store-source="elgato_archive"]')).toHaveText(expect.stringContaining('1'))
    // Its place in the sidebar, which clicking may scroll.
    const place = () => browser.execute(() => (document.querySelector('[data-store-source="community"]') as HTMLElement).offsetTop)
    const before = await place()
    await $('[data-store-source="community"]').click()
    await expect(count()).toHaveText(plugins(2))
    // The filters stay where they were as the button to clear them shows.
    expect(await place()).toBe(before)
    await expect($('[data-store-plugin="ulanzi:7"]')).not.toBeExisting()
    await expect($('[data-store-kind="tools"]')).toBeDisabled()
    await $('[data-store-source="all"]').click()
    await $('[data-store-kind="tools"]').click()
    await expect(count()).toHaveText(plugins(1))
    await shot('store-filtered')
    await button(t('plugins.store.clear')).click()
    await expect($('[data-store-status="updates"]')).toBeDisabled()
    const search = $(`[aria-label="${t('plugins.store.searchLabel')}"]`)
    await search.setValue('translated')
    await expect(count()).toHaveText(plugins(1))
    await expect($('[data-store-sort]')).toHaveText(t('plugins.store.sorts.relevance'))
    await search.setValue(t('plugins.store.kinds.creative'))
    await expect(count()).toHaveText(plugins(1))
    await expect($('[data-store-plugin="mirabox:77"]')).toBeDisplayed()
    await button(t('plugins.store.clearSearch')).click()
    await expect($('[data-store-sort]')).toHaveText(t('plugins.store.sorts.popular'))
    await $('[data-store-kind="creative"]').click()
    await expect(count()).toHaveText(plugins(1))
    await expect($('[data-store-plugin="mirabox:77"]')).toBeDisplayed()
    await button(t('plugins.store.clear')).click()
    await expect(count()).toHaveText(plugins(8))
    await expect($('[data-store-clear]')).not.toBeDisplayed()
  })

  it('warns about findings and only downloads from the stores\' hosts', async () => {
    await $('[data-store-plugin="com.taurilanzi.risky.ulanziPlugin"]').click()
    await expect(details()).toHaveText(expect.stringContaining(t('plugins.store.warning', { findings: t('plugins.store.high', { n: 2 }) })))
    await expect(details()).toHaveText(expect.stringContaining(t('plugins.store.dials')))
    await expect(details().$('[data-store-origin]')).toHaveText(t('plugins.store.from.community'))
    await shot('store-warning')
    await button(t('plugins.store.install'), details()).click()
    const consent = $('[data-store-consent]')
    await expect(consent).toHaveText(expect.stringContaining(t('plugins.store.consent.findings', { who: 'Someone' })))
    await browser.pause(400)
    await shot('store-consent')
    await button(t('plugins.store.consent.accept'), consent).click()
    await expect($('[data-toast]')).toHaveText(expect.stringContaining('downloads.example.com'))
  })

  it('installs a Python plugin of Ulanzi\'s Marketplace, which connects', async () => {
    await $('[data-store-plugin="ulanzi:7"]').click()
    await expect(details().$('[data-store-origin]')).toHaveText(t('plugins.store.from.ulanzi'))
    await button(t('plugins.store.install'), details()).click()
    await expect($('[data-store-consent]')).toHaveText(expect.stringContaining(t('plugins.store.consent.unchecked', { store: t('plugins.store.from.ulanzi'), who: 'Taurilanzi' })))
    await button(t('plugins.store.consent.accept'), $('[data-store-consent]')).click()
    await details().$('[data-store-installed]').waitForDisplayed({ timeout: 20_000 })
    await browser.waitUntil(async () => (await installed(PYTHON))?.connected === true, { timeout: 20_000, timeoutMsg: 'the Python plugin did not connect' })
    expect((await installed(PYTHON))?.runtime).toBe('python')
    await expect($('[data-store-status="installed"]')).toHaveText(expect.stringContaining('1'))
  })

  it('installs a Stream Dock plugin of Mirabox Space, which connects', async () => {
    await $('[data-store-plugin="mirabox:77"]').click()
    await expect(details().$('[data-store-origin]')).toHaveText(t('plugins.store.from.mirabox'))
    await button(t('plugins.store.install'), details()).click()
    await button(t('plugins.store.consent.accept'), $('[data-store-consent]')).click()
    await details().$('[data-store-installed]').waitForDisplayed({ timeout: 20_000 })
    await browser.waitUntil(async () => (await installed(STREAM_DOCK))?.connected === true, { timeout: 20_000, timeoutMsg: 'the Stream Dock plugin did not connect' })
    const plugin = await installed(STREAM_DOCK)
    expect(plugin).toMatchObject({ protocol: 'stream_deck', runtime: 'node', name: fixtureTexts(STREAM_DOCK_FOLDER).Name })
  })

  it('installs from OpenDeck\'s stores the latest release and what the archive keeps', async () => {
    await $(`[data-store-plugin="openaction:${OPEN_ACTION}"]`).click()
    await expect(details().$('[data-store-origin]')).toHaveText(t('plugins.store.from.open_action'))
    await button(t('plugins.store.install'), details()).click()
    await expect($('[data-store-consent]')).toHaveText(expect.stringContaining(t('plugins.store.consent.unchecked', { store: t('plugins.store.from.open_action'), who: 'Taurilanzi' })))
    await button(t('plugins.store.consent.accept'), $('[data-store-consent]')).click()
    await details().$('[data-store-installed]').waitForDisplayed({ timeout: 20_000 })
    await browser.waitUntil(async () => (await installed(OPEN_ACTION))?.connected === true, { timeout: 20_000, timeoutMsg: 'the OpenAction plugin did not connect' })
    expect((await installed(OPEN_ACTION))?.website).toBe('https://github.com/aa/counter')

    await $(`[data-store-plugin="elgato:${ARCHIVED}"]`).click()
    await expect(details().$('[data-store-origin]')).toHaveText(t('plugins.store.from.elgato_archive'))
    await button(t('plugins.store.install'), details()).click()
    await button(t('plugins.store.consent.accept'), $('[data-store-consent]')).click()
    await details().$('[data-store-installed]').waitForDisplayed({ timeout: 20_000 })
    await browser.waitUntil(async () => (await installed(ARCHIVED))?.connected === true, { timeout: 20_000, timeoutMsg: 'the archived plugin did not connect' })
    expect((await installed(ARCHIVED))?.website).toBe('https://github.com/taurilanzi/archived')
    await shot('store-opendeck')
  })

  it('installs a plugin the community store checked in one click', async () => {
    await $(`[data-store-plugin="${FOLDER}"]`).click()
    await button(t('plugins.store.install'), details()).click()
    await expect($('[data-store-consent]')).not.toBeExisting()
    await details().$('[data-store-installed]').waitForDisplayed({ timeout: 20_000 })
    expect((await installed(PLUGIN))?.version).toBe('1.0.0')
    await browser.keys('Escape')
    await $(`[data-plugin="${PLUGIN}"]`).waitForDisplayed()
    await $(`[data-plugin="${PYTHON}"]`).click()
    await expect($('[data-plugin-dialog] [data-plugin-runtime]')).toHaveText(t('plugins.runtime.python'))
    await browser.keys('Escape')
  })

  it('offers a newer version and updates to it', async () => {
    offered = '1.1.0'
    await engine('store_plugins', { refresh: true })
    await $(`[data-plugin="${PLUGIN}"]`).click()
    const plugin = $('[data-plugin-dialog]')
    await button(t('plugins.updateTo', { version: '1.1.0' }), plugin).waitForDisplayed({ timeout: 10_000 })
    await shot('store-update')
    await button(t('plugins.updateTo', { version: '1.1.0' }), plugin).click()
    await browser.waitUntil(async () => (await installed(PLUGIN))?.version === '1.1.0', { timeout: 20_000, timeoutMsg: 'the plugin was not updated' })
    await button(t('plugins.updateTo', { version: '1.1.0' }), plugin).waitForExist({ reverse: true })
    await browser.keys('Escape')
  })
})
