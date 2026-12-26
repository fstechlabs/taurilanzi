import { $, expect } from '@wdio/globals'
import { VERSION } from '../fake-updates'
import { UPDATES_PORT, shot } from '../helpers'
import { engineText, t } from '../../texts'

async function ask(path: string) {
  return await (await fetch(`http://127.0.0.1:${UPDATES_PORT}/${path}`)).text()
}

function stage(kind: string) {
  return $(`[data-update-stage="${kind}"]`)
}

async function press(text: string) {
  await $(`//*[@data-update-offer]//button[normalize-space()="${text}"]`).click()
}

describe('updates of the app', () => {
  it('offers an update without downloading it', async () => {
    await stage('available').waitForDisplayed()
    await expect($('[data-update-offer]')).toHaveText(expect.stringContaining(t('shell.update.title', { version: VERSION })))
    expect(await ask('downloads')).toBe('0')
    await shot('update-offer')
  })

  it('tells why a download failed', async () => {
    await press(t('shell.update.install'))
    const failure = $('[data-update-failure]')
    await failure.waitForDisplayed()
    await expect(failure).toHaveText(`${t('shell.update.failed')}: ${engineText('updates.status', { status: '503 Service Unavailable' })}`)
  })

  it('downloads showing the progress, and refuses a package that is not signed', async () => {
    await press(t('shell.update.retry'))
    await expect($('[data-update-progress] [role="progressbar"]')).toHaveAttribute('aria-valuenow', '50')
    await shot('update-download')

    await ask('finish')
    const failure = $('[data-update-failure]')
    await failure.waitForDisplayed()
    const reason = engineText('updates.untrusted', { reason: '…' }).split('…')[0]!
    await expect(failure).toHaveText(expect.stringContaining(reason))
    expect(await ask('downloads')).toBe('2')
  })

  it('leaves it for later', async () => {
    await press(t('shell.update.later'))
    await expect($('[data-update-offer]')).not.toBeExisting()
  })
})
