import { expect, spyOn, test } from 'bun:test'
import { retry } from '../../scripts/retry'

test('tries again until it works, and gives up with the last error', async () => {
  const log = spyOn(console, 'error').mockImplementation(() => {})
  try {
    let tries = 0
    const work = (worksAt: number) => async () => {
      tries++
      if (tries < worksAt) {
        throw new Error(`try ${tries}`)
      }
      return tries
    }
    expect(await retry('It', work(3), [0, 0])).toBe(3)
    expect(log).toHaveBeenCalledTimes(2)
    expect(log.mock.calls[0]![0]).toContain('try 1')

    tries = 0
    await expect(retry('It', work(9), [0, 0])).rejects.toThrow('try 3')
  }
  finally {
    log.mockRestore()
  }
})
