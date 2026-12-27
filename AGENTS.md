# Taurilanzi

A free desktop app to configure and drive Ulanzi stream docks (the D200 and its family), built
with Tauri. It replaces Ulanzi Studio: keys, pages, profiles, actions, live content on the wide
key, and the plugins published for Ulanzi Studio, which run unchanged.

`CLAUDE.md` is a symbolic link to this file: both are read by coding agents.

## Language

Everything in the repository is in **English**: code, comments, commit messages, README and this
file.

The app itself speaks **Spanish and English**: the system's language by default, or the one chosen
in Settings → General (`preferences.language`). Every user-visible text exists in both:

- UI: `vue-i18n`. Messages in `src-nuxt/app/locales/es.json` and `en.json`, grouped by area, read as
  `t('<area>.<key>')`; in components `const { t } = useI18n()`, elsewhere `t` from
  `src-nuxt/app/lib/i18n.ts`, called when the text is shown (never stored at module load, so it
  follows a change of language). `tests/unit/locales.test.ts` checks both languages have the same
  keys.
- Engine: messages in `src-tauri/locales/es.json` and `en.json`, nested by area like the UI's and
  built into the binary. `tr!("tray.quit")` gives a text, `trf!("tray.updates.available", version = v)`
  fills its `{placeholders}`; for everything drawn on keys, shown in menus or returned as an error.
  Logs stay in English. Tests in `src/i18n/messages.rs` check both files have the same keys and
  placeholders and that every key in the code exists.
- No test contains a translated text: each one names it by its key, and it is read from the locale
  files. `t('<area>.<key>')` from `tests/texts.ts` for the UI's (unit and e2e) and `engineText` for
  the engine's; `tr!` and `trf!` in Rust. Data a test makes up (the name of a profile, the title of
  a key) is not a translation and stays in the test. Elements without a text of their own are found
  by their `data-…` attributes, never those with one. Tests run in English, but none may depend on
  it: `TAURILANZI_LANGUAGE=es` runs the unit and e2e ones in Spanish. A new language needs no new
  tests.

## Structure

```
src-nuxt/       The UI, a whole Nuxt project (SPA mode): nuxt.config.ts, app/, public/
                src-nuxt/app/ipc/bindings.ts is generated from Rust
src-tauri/      Rust: engine, dock drivers, renderer, store, IPC, plugin host, tray…
tests/          unit/ (bun test) and e2e/ (WebdriverIO against the real app)
scripts/        app build, local update server, bundled Node download
```

One project, **no workspaces**: Bun at the root for the UI (`package.json` + `bun.lock`, never
npm/pnpm/yarn) and Cargo in `src-tauri` (`Cargo.toml` + `Cargo.lock`). Nuxt lives in `src-nuxt`
but has no `package.json` of its own: the root scripts point Nuxt at it (`nuxt dev src-nuxt`), and
any Nuxt command run by hand needs that argument too.

Bun installs packages and runs the scripts and the unit tests; the tools (Nuxt, the Tauri CLI,
`vue-tsc`, wdio) run on Node, as in the official `create-tauri-app` starter. Do not force Bun as
the runtime (`--bun`, `bunfig.toml`): it gains nothing and `vue-tsc` does not work with it.
Node ≥ 24.11 (nvm), or Nuxt warns about an unsupported version.

## Commands

```bash
bun install                      # also downloads the Node and the Python that run plugins
                                 # (scripts/fetch-node.ts, scripts/fetch-python.ts)
bun run tauri dev                # full app: Nuxt on :1420 + window, with the dock
make dev                         # same, quitting the installed Taurilanzi first so the dock is free
bun run dev:no-dock              # same without touching the dock (TAURILANZI_NO_DOCK=1), to work
                                 # on the UI while Ulanzi Studio uses the dock
bun run typecheck
bun run test                     # UI unit tests
cd src-tauri && cargo test       # Rust tests; also regenerates src-nuxt/app/ipc/bindings.ts
cd src-tauri && cargo clippy --all-targets

# Manual checks on the real dock (close Ulanzi Studio and the app first: only one process can
# talk to the dock)
cd src-tauri && cargo test --lib dock_check -- --ignored --nocapture
cd src-tauri && cargo test --release --lib frame_rate -- --ignored --nocapture

# Whether a real configuration still passes the rules (on a copy of its data folder, with its
# config.json and assets)
cd src-tauri && TAURILANZI_CHECK_DIR=<copy> cargo test --lib stored_configuration -- --ignored --nocapture

# End-to-end tests against the real app (built with the e2e feature, temporary data, no dock)
bun run e2e
bun run e2e --skip-build --spec specs/canvas.e2e.ts   # a single one, without building

# The README's screenshots (docs/screenshots), from a demo setup in English; needs internet for
# the icons. Not part of `bun run e2e`
bun run screenshots

# Packaged app for this system, with its signed update, in src-tauri/target/release/bundle (or
# target/<target>/release/bundle with --target): .app + .dmg on macOS (the .dmg from
# scripts/build-dmg.py, dmgbuild through uv, which lays its window out without Finder), the NSIS
# installer on Windows, .AppImage + .deb + .rpm on Linux. Each system's bundle targets are in
# src-tauri/tauri.<system>.conf.json
bun scripts/build-app.ts
bun scripts/build-app.ts --target x86_64-apple-darwin   # for Intel Macs, from an Apple silicon one

# Clippy for Windows from a Mac (once: brew install llvm; cargo install cargo-xwin). For Linux,
# an Ubuntu container with the packages the Linux job of .github/workflows/tests.yml installs
cd src-tauri && PATH="/opt/homebrew/opt/llvm/bin:$PATH" cargo xwin clippy \
  --target x86_64-pc-windows-msvc --all-targets --target-dir target/xwin

# Try the updater locally: build against the local server, then publish that build
bun scripts/build-app.ts --config src-tauri/tauri.local-updates.json
bun scripts/serve-updates.ts     # http://127.0.0.1:8787/latest.json
```

Development builds are another app: `tauri.conf.json` names them "Taurilanzi Local Dev"
(`com.taurilanzi.dev`), with their own data folder, single-instance lock and login item, so they
run next to the released app without touching it. Only `scripts/build-app.ts` gives the released
name and identifier, from `src-tauri/tauri.bundle.json`. Texts that name the app read it from the
build (`package_info().name` in Rust, `name` of `useEngine()` in the UI); never write
"Taurilanzi" in them.

`tauri dev` watches `src-tauri`: every Rust change rebuilds and relaunches the app, and the window
jumps to the front. So it is stopped before starting work (see workflow) and launched again at the
end for the user to try.

## Workflow

1. **Stop any running `tauri dev`** before touching code.
2. **Build everything that was asked**, whole, without running tests halfway.
3. **Check it**: build, `typecheck`, clippy, and that it does what it should.
4. **Ask the user to try it**, with `tauri dev` running and simple, concrete steps.
5. **Write the tests at the end**, once the user is happy with it.

The e2e tests **only run complete and right before a commit**, never one spec at a time while
developing, except to take screenshots for a UI review (below).

App environment variables:

- `TAURILANZI_NO_DOCK=1` does not open the USB devices (the docks stay with whoever has them).
- `TAURILANZI_VIRTUAL_DOCKS=<model>,<model>` connects docks that exist only in the app, one per
  model id listed (`ulanzi.d200`): they take everything and show nothing, for working on several
  docks or models without the devices.
- `TAURILANZI_DATA_DIR=<folder>` uses another data folder instead of the real one, and turns off
  the single-instance lock. Without it, `tauri dev` uses the development app's own data folder,
  apart from the released app's.
- `TAURILANZI_NODE=<path>` runs plugins with another Node.
- `TAURILANZI_PYTHON=<path>` runs Python plugins with another Python.
- `TAURILANZI_PLUGIN_TRACE=1` writes every message between the host and each plugin to
  `plugin-logs/<plugin>.trace.log`, to see what a plugin that misbehaves says and hears.
- `TAURILANZI_COMMUNITY_CATALOG=<url>` reads another community plugin catalog,
  `TAURILANZI_ULANZI_MARKETPLACE=<url>` another Ulanzi Marketplace, `TAURILANZI_MIRABOX_SPACE=<url>`
  another Mirabox Space, `TAURILANZI_OPENACTION_CATALOG=<url>` another OpenAction Marketplace,
  `TAURILANZI_GITHUB=<url>` another GitHub for its releases (pages and API on one server) and
  `TAURILANZI_ELGATO_ARCHIVE=<url>` another Elgato App Store archive (the e2e tests serve their own).
- `TAURILANZI_UPDATES=<url>` reads another `latest.json` and checks it on start, only in development
  builds, to see the offer and the download: they verify the package but never install it.
- `TAURILANZI_LANGUAGE=es|en` stands in for the system's language.
- `TAURILANZI_MCP_PORT=<port>` serves the MCP server on another port (3917 in the released app,
  3918 in development builds).
- `TAURILANZI_CLOUD=<url>` syncs with another cloud. Without it the released app syncs with
  `https://taurilanzi.com` and development builds with `taurilanzi-cloud` running locally
  (`http://localhost:3000`).

Python always through `uv` (`uv run`, scripts with PEP 723 dependencies), never `python`/`pip`
directly.

The user may spend days with Ulanzi Studio driving the dock: for UI work, `dev:no-dock`. Never
close Ulanzi Studio or connect to the real dock unless asked.

Never run tests or scripts that create, change or delete data against the real configuration:
the user may be using the app at the same time. That is what `TAURILANZI_DATA_DIR` and the e2e
tests (which use it) are for.

Commits, versions and releases:

- Commit messages follow **Conventional Commits**: `type(scope): description`, with `!` for a
  breaking change. Types: `feat`, `fix`, `perf`, `refactor`, `build`, `docs`, `test`, `ci`,
  `style`, `chore`, `revert`. `bun install` sets up a `commit-msg` hook that refuses anything else
  (`scripts/check-commits.ts`), and the `commits` job of the tests checks every pull request and
  every push to main.
- Commits and pull requests carry only their authors' identity: never an attribution to an AI
  assistant (`Co-Authored-By: Claude …`, "Generated with Claude Code" or the like) in commit
  messages, pull request descriptions, files or release notes.
- The version is the moment of the build in UTC, `YEAR.MONTHDAY.HOURMINUTE` (`2026.1220.2008`;
  `2027.105.930` is 5 January at 09:30), set by `scripts/build-app.ts` (`scripts/release-version.ts`).
  `tauri.conf.json` and `Cargo.toml` keep `0.0.0`: never write a version there by hand.
- One branch, `main`, the default: pull requests go to it, and changes that must be released
  together are gathered first in a branch of their own, through pull requests to it, which then
  reaches `main` as one pull request.
- Every push to main is tested and released by `.github/workflows/release.yml`, which runs
  `tests.yml` first and releases if those pass and a commit since the last release is a `feat`,
  `fix`, `perf`, `refactor` or `build`, or marked as breaking (`scripts/release-plan.ts`). It does
  not wait for a separate run of `tests.yml` (`workflow_run`): that runs in the context of the
  default branch, and the `release` environment only lets main deploy. For now its notes only
  link to the changes since the release before. Running the workflow by hand on main releases it
  anyway. Each system and processor (macOS, Windows and Linux, on x64 and Arm) builds on a runner
  of its own (`scripts/release-assets.ts`), and the release is published once all of them are in,
  with one `latest.json` for every updater (`scripts/release-manifest.ts`). What the updater
  downloads is published as `Taurilanzi_Update_<version>_<arch>.<kind>`, apart from the
  installers people download (`Taurilanzi_<version>_<arch>.<kind>`), even when it is the same file:
  the download counter of the website (Taurilanzi Cloud) adds up only the installers, so an update
  is never counted as a download. Keep both names: installed apps follow whatever URL
  `latest.json` gives them, but the website tells the two kinds apart by them.
- Updates are signed in GitHub Actions only: the private key and its password are secrets of the
  `release` environment (limited to main), with a backup kept by the owner outside any computer
  the project runs on. Only the public key is in the repo (`plugins.updater.pubkey`). Releases are
  immutable once published.
- Only the repository's admins change `.github/`, `.githooks/`, `scripts/`, `src-tauri/tauri*.json`
  and the `.gitignore` files: `.github/workflows/guard.yml` closes any other pull request that
  touches them. It runs on `pull_request_target`, so it must never check out or run the pull
  request's code.
- Released macOS apps are signed with the project's Developer ID and notarized
  (`scripts/macos-signing.ts`): the certificate (`APPLE_CERTIFICATE`, a base64 `.p12`, and
  `APPLE_CERTIFICATE_PASSWORD`) and an App Store Connect API key (`APPLE_API_ISSUER`,
  `APPLE_API_KEY`, `APPLE_API_PRIVATE_KEY`) are secrets of the `release` environment. Never ad hoc:
  macOS ties the Accessibility permission to the signature, and an ad hoc one changes with every
  build, so each update lost it. Tauri signs and notarizes the app; the script signs the Node and
  the Python in its resources (with `src-tauri/entitlements/plugin-runtimes.plist`), which Tauri
  leaves alone and notarization checks, and signs and notarizes the `.dmg`. Builds by hand without
  the certificate stay ad hoc.
- The app only looks for updates by itself (`latest.json`). The package is downloaded, installed and
  the app restarted when the user asks, in one go. The updater plugin holds the package in memory
  while that lasts, and only then: never download one before it is asked for.
  An rpm is installed by the app itself (`src/updates/rpm.rs`): rpm 6 refuses packages without a
  GPG signature, and the plugin cannot tell it otherwise.
- Builds made by hand with `scripts/build-app.ts` are signed with a test key of the computer's own
  (`~/.tauri/taurilanzi-test.key`, created on the first build) and trust it instead of the real
  one, which is how the updater is tried locally. Only release builds look for updates: the
  endpoint is in `src-tauri/tauri.bundle.json`.
- The installed app registers to start with the session as `com.taurilanzi.desktop`: a
  LaunchAgent in `~/Library/LaunchAgents` on macOS (to clean up a test: `launchctl bootout
  gui/$UID/com.taurilanzi.desktop` and delete the `.plist`), a value of
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` on Windows, and
  `~/.config/autostart/com.taurilanzi.desktop.desktop` on Linux.

## Conventions

- Rust: a module with submodules lives entirely in its folder, with a `mod.rs` that only declares
  submodules and re-exports. Never a `module.rs` next to the folder. Constants and logic go in
  files with their own name (e.g. `hardware.rs`), not in `mod.rs`.
- File names say what they hold (`protocol.rs`, `connection.rs`), never generic ones.
- Comments only when they explain something the code cannot: a why, a non-obvious decision, a
  workaround. Never comments that repeat the code.
- macOS, Windows and Linux, on x64 and Arm, without Apple or Windows code signing. Whatever
  depends on the system has one file or folder per system behind `cfg` (`macos`, `windows`,
  `linux`, and `unsupported` for any other), with the same functions in each. Helpers several
  modules share live in `src/os/<system>/`: on Windows COM, processes and windows, shortcuts; on
  Linux desktop files, icons, D-Bus, systemd scopes. Files the Linux packages install are in
  `src-tauri/packaging/linux/`. The UI tells the systems apart with `os` from
  `src-nuxt/app/lib/os.ts`.
- Linux: keys are pressed through a uinput virtual keyboard, the same under X11 and Wayland, and
  text is typed with the user's own keyboard layout. The dock and that keyboard need the udev
  rule in `src-tauri/packaging/linux/70-taurilanzi.rules`: the packages install it, and otherwise
  the app installs it with `pkexec`. Which app is in front comes from X11, a KWin script, the
  wlr-foreign-toplevel protocol or, on GNOME, an extension of the app's, which it installs when
  asked; the scripts are next to their code in `src/foreground/linux/`.
- Keys are drawn on the computer as whole images (layers → SVG → PNG with `resvg`); the legacy
  mode (title drawn by the firmware) only for compatibility. Sizes in a design are pixels of a key
  196 px tall, scaled to the key drawn.
- Docks: each model is a descriptor in `src-tauri/src/driver` (one folder per protocol family,
  one file per hardware model, all listed in `catalog.rs`), driven natively: never through device
  plugins. A profile belongs to one physical dock; several docks run at once, and profiles move or
  copy between them by hand. Adding a model or a family follows the `add-dock` skill
  (`.claude/skills/add-dock`), which also holds what is known about each family.
- Ulanzi plugins run as Ulanzi Studio runs them: the extension of `CodePath` (or `Type: Python`)
  picks Node, a page or Python. JavaScript runs on Node, never on Bun: the app's own Node, pinned
  in `scripts/node-runtime.json` for each system and processor and bundled only by `build-app.ts`
  (`tauri.bundle.json`). To change its version, update the version and the nodejs.org SHA-256
  checksums in that file. Python plugins run on the app's own CPython, the same minor version
  Ulanzi Studio bundles (their native modules are built for it), from python-build-standalone,
  with the packages Ulanzi's carries (`websockets`): pinned in `scripts/python-runtime.json`,
  fetched and trimmed by `scripts/fetch-python.ts`. Never a Python installed on the computer.
- Every page of a plugin is the top page of its own window, never framed in the app's: browsers
  keep apart what a framed page stores (IndexedDB, localStorage), and plugins share those between
  their main page and their inspectors. Property inspectors open in one window over the app's
  (`plugin_desktop.rs`): its child on Windows and Linux, a panel that floats while the app is in
  front on macOS, where AppKit drags child windows in jerks.
- Plugins of Mirabox's Stream Dock (`.sdPlugin` folders) speak Elgato's Stream Deck protocol,
  which Elgato's own plugins will share: the folder's ending picks the protocol
  (`src/plugins/elgato/`), and the hub turns the engine's messages, always in Ulanzi's shape,
  into that protocol's events for those connections, and their commands back. They start with
  `-port -pluginUUID -registerEvent -info` from their folder: Node for scripts, pages for HTML (the
  shim calls their `connect…Socket` function once loaded), or their own program for this system.
  Their keys hear `keyDown`/`keyUp` from the dock, or both from a run the dock did not press; Stream
  Dock's shortcut plugins run nothing and the host presses the key in their settings
  (`src/plugins/mirabox/shortcut.rs`).
- What belongs to one plugin SDK lives in its folder under `src/plugins`: `ulanzi/` (its
  protocol, the host's shape inside), `elgato/` (the Stream Deck protocol, its side of the hub,
  how Qt draws their SVGs, what they hear of the computer) and `mirabox/` (what only Stream Dock
  adds). The host shared by all (hub, server, launcher, registry, manifest, install, stores) stays
  at the root of `src/plugins`.
- Protocols that already exist (Elgato's Stream Deck, Mirabox's Stream Dock, Ulanzi's) are read
  from their official documentation and official SDKs, and implemented as those say: every event,
  command and field, with the semantics the SDK expects (what a message changes and what it leaves
  alone, who receives it, in what order). Never infer how they work from a few plugins alone;
  plugins and traces only confirm it.
- Plugins come from the stores in `src/plugins/catalog`, one file per store (Ulanzi's own
  Marketplace, the Ulanzi Community Store, Mirabox Space, and OpenDeck's two: the OpenAction
  Marketplace and its archive of the Elgato App Store) shown as one catalog; a new source of
  plugins is one more file there. Only free plugins are offered: never download a paid one. Plugins
  that drive devices of their own (`DeviceNamespace` in OpenAction's manifest) are not offered nor
  installed for now, and packages the Elgato Marketplace encrypted are refused, never decrypted.
- The logo and icons come from the SVGs in `docs/brand/`. App icons: `bun run tauri icon
  docs/brand/app-icon.svg`, then delete the `android/`, `ios/` and `64x64.png` it also writes, and
  copy `icon.ico` to `src-nuxt/public/favicon.ico`. `src-tauri/icons/tray.png` is
  `tray-icon.svg` at 64 px, black and transparent: macOS tints it as a template. Windows and
  Linux show tray icons as they are, so there the tray has the app icon (`128x128.png`).
- Dev UI on port **1420** (3000 is used by other local projects).
- After `shadcn-vue add`, check `src-nuxt/app/assets/css/tailwind.css`: shadcn inserts a Google
  Fonts import again. The font is local (`@fontsource-variable/inter`), with no third-party requests.
- The UI only talks to the engine (Tauri IPC) and to `api.iconify.design` (icon search). Any
  other third party needs the CSP in `tauri.conf.json` opened and a discussion first. External
  links open in the browser with `openExternal`, through the engine's `open_external` (web
  addresses only), never through the `opener` plugin: on Linux it starts the browser with the
  AppImage's libraries.
- Passwords, tokens and codes live in `secrets.json` in the data folder (readable by the user
  only), never in the configuration nor in the system keychain, which asked for the user's
  password again after every update of an unsigned build. What earlier versions left in the
  keychain is moved once (`src/secrets`).
- Sync with Taurilanzi Cloud lives in `src/cloud` (the server is the `taurilanzi-cloud` repo). Each
  profile, and the settings every computer shares (secrets included), is a document whose versions
  the cloud keeps forever: the most recent edit wins and the other stays as a branch. Profiles in
  `local_profiles` stay on this computer. The settings also list the plugins each computer has
  (`plugins`): the others install those of the plugin stores by themselves, never code from
  the cloud, and only name those installed from a file. Uninstalling stays on that computer
  (`declined_plugins`). Only the engine talks to the cloud, never the UI, and
  its API is a contract with installed versions: change it only in ways they still understand.
- **Everything configurable is configurable through MCP too.** The app has a local MCP server
  (`src/mcp`) for AI assistants: off by default, turned on from the "AI · MCP" button of the
  sidebar, on 127.0.0.1 only, with a bearer token kept in `secrets.json` that never syncs. It has
  nothing to do with the cloud. Rules for every change:
  - Whatever makes a configuration valid lives in Rust (`src/config/rules`, and the engine's
    `check_key`), never only in the UI: the UI and the MCP server go through the same engine
    commands, and a value the editor cannot produce is refused there. A new setting, field,
    widget, action or key kind gets its rule in Rust in the same change.
  - Every new command of the UI gets an MCP tool that does the same (`src/mcp/tools`, one file
    per area), or a line in `src/mcp/coverage.rs` saying why the assistant must not have it. Its
    test fails until one of both is there.
  - Edits of profiles, pages and keys go through the engine's lots (`Change`, `engine/batch.rs`):
    all or none, one step of undo, in any profile. A new kind of edit is a new `Change`.
  - Passwords, tokens and codes never pass through MCP, neither read nor written: the user types
    them in the app. Fields of plugin settings and HTTP actions that look like secrets read as a
    placeholder (`src/mcp/redaction.rs`). Sent back, a placeholder keeps the real value only
    where it went before: the same origin for an HTTP action, the same plugin action with no
    address changed for plugin settings. Moving an integration to another address forgets its
    secret first.
  - Assistants never install, uninstall or update anything: they search the stores and
    `recommend_plugin` shows a plugin to the user.
  - Tool descriptions, `instructions.md`, `guide.md` and tool errors are in English, for the
    model; what the window shows of it is translated. The guide's key examples are tested
    (`guide_examples.rs`): keep them valid when the rules change. The types the assistant reads
    (`get_schema`) come from `bindings.ts`, so doc comments of config types are documentation
    for it too.
  - Clients that only start commands (Claude Desktop) reach the server through the app's own
    program: `<app> --mcp-bridge <url>` with `TAURILANZI_MCP_TOKEN`, handled before Tauri starts.
- **Errors are always handled and always told with their specific reason, never a generic
  one.** The engine says what went wrong in the app's language: every `CommandError` has its
  text in `src/ipc/error.rs` (`tr!`, under `errors` in the engine's locales), and its English
  message stays for logs and MCP. The UI shows what failed and why, `failure(what, err)` from
  `src-nuxt/app/lib/errors.ts` ("Could not move the profile: it is the only profile of its
  dock…"), never "it could not be done" alone. No error the user should know of is swallowed:
  an empty `catch` only where failing is expected and harmless, with a comment saying why. A new
  error gets its specific text in the same change; what can be known beforehand (a button that
  would fail) is told before, not after.
- Right click never shows the browser menu (blocked in the layout); custom context menus open
  with `useContextMenu().open(event, items)`.
- Dials and page buttons work in the editor like keys: whatever a key can do on the canvas (drag
  to move or swap, Shift and drag to copy, also between pages, and its context menu: set up,
  copy, paste, duplicate, delete), they can too. Copy and paste, also with ⌘C and ⌘V (Ctrl on
  Windows and Linux) on the canvas, reaches other profiles, and docks that can do what the key
  does. A new gesture or menu entry for keys is added to them in the same change, unless it makes
  no sense without a screen. Each only goes onto another of its kind.
  A page button without actions of its own changes the page.
- In development Nuxt does not register new shadcn components and Tailwind does not see new files
  until `bun run tauri dev` restarts.
- To review the UI without asking for screenshots: an e2e test with `shot()` (a capture of the
  real app through WebdriverIO) saves images in `tests/e2e/screens/`. Headless Chrome against
  `:1420` does not work: outside Tauri the UI has no IPC.

## The D200

What is easiest to forget:

- Every HID write carries the report ID `0x00` first (1025 bytes).
- That report ID is what lets the ZIP carry any byte: without it hidapi drops a `0x00` at the
  start of a report and the upload is corrupted. Other projects take that for a firmware bug and
  pad their ZIPs to avoid `0x00` and `0x7C` there; never add that padding.
- Screen of 1220×708: keys of 196 with gaps of 60. The wide key (`3_2`, index 13) is 452×196 and
  the firmware stretches whatever it gets to that size; it only shows without its own clock in
  background mode (`0x0006` with `2|0|0|00:00:00|0`).
- The firmware shrinks a key while it is held down, by itself: the app draws no press effect.
- A key image takes the dock about 36 ms; it does about 27 key updates a second for one key and
  12 for all thirteen at once.
- Only one process can talk to the dock at a time: to test against the device close Ulanzi Studio
  and open it again afterwards.

## Public repository: be extremely careful with commits and pushes

This repository is **public**. Whatever is committed or pushed is exposed for good (even if deleted
later, it stays in the history, forks and caches).

Before every `git add`, commit or push:

- Review the whole diff (`git diff --staged`), not just the file names.
- Never `git add -A` / `git add .` blindly; add files explicitly.
- Never commit or push unless the user asks.

Never let into the repository:

- Binaries, firmware, assets, resources or decompiled code of Ulanzi Studio. Describe the protocol
  and behaviour in our own words, never paste someone else's code.
- USB/HID traffic dumps or any capture of the device or the system.
- Secrets: tokens, API keys, credentials, `.env` files, signing keys.
- Personal or local data: absolute paths with the user name (`/Users/...`), emails, serial numbers
  or unique identifiers of a device, machine names.
- Local tool settings (`.claude/settings.local.json`, MCP configs with local paths).

`.gitignore` is a safety net, not a substitute for reviewing the diff. When in doubt about
whether something can be published, ask before committing.
