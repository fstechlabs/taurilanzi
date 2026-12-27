import { createHash } from 'node:crypto'
import { retry } from './retry'

/** Downloads a file whose SHA-256 is known. */
export async function download(url: string, sha256: string): Promise<Buffer> {
  const bytes = await retry(`Downloading ${url}`, async () => {
    const response = await fetch(url)
    if (!response.ok) {
      throw new Error(`the server answered ${response.status}`)
    }
    return Buffer.from(await response.arrayBuffer())
  })
  const digest = createHash('sha256').update(bytes).digest('hex')
  if (digest !== sha256) {
    throw new Error(`${url} does not match its checksum: got ${digest}`)
  }
  return bytes
}
