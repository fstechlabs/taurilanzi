// Tries again what depends on the network, which on GitHub's machines goes away for a minute or
// two now and then: a release takes half an hour, and one failed connection threw it all away.

/** The waits between tries; there is one try more than waits. */
const WAITS_MS = [60_000, 180_000]

export async function retry<T>(what: string, work: () => Promise<T>, waits = WAITS_MS): Promise<T> {
  for (const wait of waits) {
    try {
      return await work()
    }
    catch (error) {
      console.error(`${what} failed, trying again in ${wait / 1000} s: ${reason(error)}`)
      await Bun.sleep(wait)
    }
  }
  return await work()
}

/** The last a command said, when it is one that failed: a build says a lot before. */
function reason(error: unknown) {
  const stderr = (error as { stderr?: Uint8Array }).stderr
  const said = stderr && new TextDecoder().decode(stderr).trim().split('\n').slice(-3).join('\n').slice(-1000)
  return said || (error instanceof Error ? error.message : String(error))
}
