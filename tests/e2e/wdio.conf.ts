import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { APP_BINARY } from './build'
import { CLOUD_PORT, MCP_PORT, STORE_PORT, shot } from './helpers'
import { LANGUAGE } from '../texts'

// The launcher and each worker load this file; they share the folder through the environment.
const data = (process.env.TAURILANZI_E2E_DATA ??= mkdtempSync(join(tmpdir(), 'taurilanzi-e2e-')))

// `env` reaches the app but is missing from the published types, hence no object literal below.
const appOptions = {
  env: {
    TAURILANZI_DATA_DIR: data,
    TAURILANZI_NO_DOCK: '1',
    // Docks that exist only in the app, for the specs that ask run.ts for them.
    TAURILANZI_VIRTUAL_DOCKS: process.env.TAURILANZI_E2E_VIRTUAL_DOCKS ?? '',
    TAURILANZI_LANGUAGE: LANGUAGE,
    TAURILANZI_COMMUNITY_CATALOG: `http://127.0.0.1:${STORE_PORT}/catalog.json`,
    TAURILANZI_ULANZI_MARKETPLACE: `http://127.0.0.1:${STORE_PORT}/marketplace`,
    TAURILANZI_MIRABOX_SPACE: `http://127.0.0.1:${STORE_PORT}/space`,
    TAURILANZI_OPENACTION_CATALOG: `http://127.0.0.1:${STORE_PORT}/openaction/catalogue.json`,
    TAURILANZI_GITHUB: `http://127.0.0.1:${STORE_PORT}/github`,
    TAURILANZI_ELGATO_ARCHIVE: `http://127.0.0.1:${STORE_PORT}/archive/catalogue.json`,
    // Only for the spec that offers an update, whose server run.ts starts before the app.
    TAURILANZI_UPDATES: process.env.TAURILANZI_E2E_UPDATES ?? '',
    TAURILANZI_CLOUD: `http://127.0.0.1:${CLOUD_PORT}`,
    TAURILANZI_MCP_PORT: String(MCP_PORT),
    // Set it to see the messages of every plugin in its trace log.
    TAURILANZI_PLUGIN_TRACE: process.env.TAURILANZI_PLUGIN_TRACE ?? "",
  },
  captureBackendLogs: true,
  backendLogLevel: 'warn' as const,
}

/** The real app, on its own data folder and without the dock, so the user's are left alone. */
export const config: WebdriverIO.Config = {
  runner: 'local',
  tsConfigPath: './tsconfig.json',
  specs: ['./specs/**/*.e2e.ts'],
  maxInstances: 1,
  capabilities: [{
    'browserName': 'tauri',
    'tauri:options': { application: APP_BINARY },
    'wdio:tauriServiceOptions': appOptions,
  } as WebdriverIO.Capabilities],
  services: [['@wdio/tauri-service', { driverProvider: 'embedded' }]],
  framework: 'mocha',
  reporters: ['spec'],
  mochaOpts: { ui: 'bdd', timeout: 180_000, bail: true },
  logLevel: 'warn',
  waitforTimeout: 10_000,
  async afterTest(test, _context, { passed }) {
    if (!passed) {
      await shot(`failed-${test.title.replaceAll(/\W+/g, '-')}`)
    }
  },
  onComplete(exitCode: number) {
    if (exitCode === 0) {
      rmSync(data, { recursive: true, force: true })
    }
    else {
      console.log(`data kept in ${data}`)
    }
  },
}
