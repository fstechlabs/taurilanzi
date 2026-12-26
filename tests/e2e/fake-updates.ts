// An update server for the tests. Its package is refused the first time, and afterwards stops
// halfway until a request to /finish. Nothing signs it, so the app never accepts it.
import { createServer } from 'node:http'

export const UPDATES_PORT = 39075
export const VERSION = '2099.101.100'
export const PACKAGE_BYTES = 4_000_000

export async function serveUpdates() {
  const base = `http://127.0.0.1:${UPDATES_PORT}`
  const half = Buffer.alloc(PACKAGE_BYTES / 2, 1)
  let downloads = 0
  let finish = () => {}
  const file = { url: `${base}/package`, signature: 'bm90IGEgc2lnbmF0dXJl' }
  const platforms = Object.fromEntries(
    ['darwin', 'windows', 'linux'].flatMap(os => ['aarch64', 'x86_64'].map(arch => [`${os}-${arch}`, file])),
  )
  const server = createServer((request, response) => {
    if (request.url === '/latest.json') {
      response.setHeader('content-type', 'application/json')
      response.end(JSON.stringify({ version: VERSION, platforms }))
    }
    else if (request.url === '/downloads') {
      response.end(String(downloads))
    }
    else if (request.url === '/finish') {
      finish()
      response.end()
    }
    else if (++downloads === 1) {
      response.writeHead(503).end()
    }
    else {
      response.setHeader('content-length', PACKAGE_BYTES)
      // In two parts, as the app tells its progress at most every 100 ms.
      response.write(half.subarray(1000))
      setTimeout(() => response.write(half.subarray(0, 1000)), 500)
      finish = () => response.end(half)
    }
  })
  await new Promise<void>(resolve => server.listen(UPDATES_PORT, '127.0.0.1', resolve))
  return {
    url: `${base}/latest.json`,
    stop: () => {
      server.closeAllConnections()
      server.close()
    },
  }
}
