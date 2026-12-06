<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/logo-white.svg">
    <img src="docs/brand/logo-black.svg" alt="Taurilanzi" width="420">
  </picture>
</h1>

[![Latest release](https://img.shields.io/github/v/release/fstechlabs/taurilanzi?include_prereleases&sort=semver)](https://github.com/fstechlabs/taurilanzi/releases/latest)
[![Downloads](https://img.shields.io/endpoint?url=https%3A%2F%2Ftaurilanzi.com%2Fapi%2Fdownloads%2Fbadge)](https://taurilanzi.com/en/downloads)
[![Tests](https://github.com/fstechlabs/taurilanzi/actions/workflows/tests.yml/badge.svg?branch=main)](https://github.com/fstechlabs/taurilanzi/actions/workflows/tests.yml)
[![License: AGPL-3.0](https://img.shields.io/github/license/fstechlabs/taurilanzi)](LICENSE)
![macOS, Windows and Linux](https://img.shields.io/badge/macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-x64%20%26%20Arm-000000)
[![Built with Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)

**A fast, free desktop app for Ulanzi stream docks.**

Design your keys, wire up pages on a canvas, put live information on the wide key and keep using the
plugins made for Ulanzi Studio and for Mirabox's Stream Dock, all from a native app that lives in
your menu bar or system tray. Or tell your AI assistant what you want and let it build it.

**[taurilanzi.com](https://taurilanzi.com)**

Built with [Tauri](https://tauri.app) and Rust · Works with the Ulanzi D200 and D200X · macOS, Windows and Linux

<img src="docs/screenshots/editor.png" alt="Taurilanzi: pages linked on a canvas, with a key open in the editor" width="900">

</div>

> [!WARNING]
> Linux support is new and has not been tried on real machines yet: the app builds for it, but
> the dock, the actions and the packages are still to be checked there. macOS is the system it is
> used on every day, and Windows has had a first round of testing.

---

## Why

The D200 is a great piece of hardware. Taurilanzi gives it software to match: a light native app
that starts with your computer, draws every key on your computer with real fonts, emoji and
transparency, and never needs an account or a connection to work.

It is not affiliated with Ulanzi or Mirabox. It talks to the dock directly and runs the plugins
published for Ulanzi Studio and the Stream Dock, so you can switch without losing what you already
use.

## Supported docks

| Dock | What works | Tried on the real device |
|---|---|---|
| Ulanzi D200 | Every key, the wide key and the screensaver | Yes |
| Ulanzi D200X | The same keys, plus its three dials and two page buttons | Not yet: [tell us how it goes](https://github.com/fstechlabs/taurilanzi/issues) |

Several docks can be connected at once, each with its own profiles, and a profile moves or copies
from one to another with a click.

## Features

### Keys that look the way you want
- Backgrounds, gradients, images with a built-in crop editor, icons from thousands of open icon
  sets, and text with any font on your computer.
- Every key is rendered on the computer as a full image, so emoji, transparency and custom fonts
  just work on the dock.
- Live preview of every change, with undo and redo for everything.

### Pages on a canvas
- Each page is a miniature dock on a canvas; draw a line from a key to a page to make it open it.
- Back and Home keys, page indicators, and drag and drop everywhere.

### Actions for everything
- Every key is of one type, chosen first: a basic key, a shortcut, a website, a clock, an OBS or
  Home Assistant control, a plugin's action… It is set up in its own dialog, and the key can run
  more actions on top.
- Open apps, files and websites, keyboard shortcuts, typing text, media keys and volume, sounds,
  delays and random actions.
- Keys with two states, and different actions for a press, a double press and a long press.
- **OBS Studio** over obs-websocket: record, stream, scenes, sources, filters, the mixer and more,
  with keys that follow what OBS is doing.
- **HTTP requests** to any API or webhook, with any method, headers and body, and a ✓ or ✗ on the
  key when it answers.

### Profiles that follow you
- Several profiles, each linked to the apps you use: switch to an app and the dock switches with
  it.
- Optional sync with a Taurilanzi Cloud account: your profiles and settings, passwords included,
  stay the same on all your computers. They are stored encrypted, with their versions, so you can
  go back to an earlier one, and any profile can stay on one computer only.

### Live content on the wide key
Twenty widgets that keep themselves up to date on the dock:

| | | | |
|---|---|---|---|
| Digital clock | Analog clock | World clocks | Clock in words |
| Calendar | Countdown | Timer | Stopwatch |
| Counter | System monitor | Network | Temperatures |
| Top processes | Latency | Battery | Volume |
| Now playing | Moon phase | Time progress | Phrases |

Timers, stopwatches and counters answer to the key itself: press to start or add, hold to reset.
A carousel puts several of them on one key, the next one on each press.

### Plugins of Ulanzi Studio and the Stream Dock, unchanged
- The plugins published for Ulanzi Studio and for Mirabox's Stream Dock run as they are, with their
  own settings pages: written in JavaScript, Python or HTML, or programs of their own.
- One store for the Ulanzi Marketplace, the Ulanzi Community Store, Mirabox Space, the OpenAction
  Marketplace and OpenDeck's archive of the Elgato App Store, with filters and update notices; or
  install them from a file or a folder.
- Plugins run on a Node and a Python bundled with the app: nothing else to install.

### Configure it by talking to an AI (MCP)
- Ask the AI assistant you already use (Claude Code, Codex, Gemini CLI, Claude Desktop, Cursor,
  VS Code or any other MCP client) to set up the dock for you: profiles, pages and their links, every key with
  its look, text, icons, images, widgets, actions, gestures and two states, the settings, OBS and
  Home Assistant controls, sounds and the keys of your installed plugins, their settings included.
- The MCP server runs inside the app, on your computer only (`127.0.0.1`), and is off until you
  turn it on. It needs no account and has nothing to do with Taurilanzi Cloud: nothing goes
  through our servers. The conversation goes to whichever AI you use, as usual.
- Every change follows the same rules as the editor, so the AI cannot build an impossible
  configuration. The window updates while it works, whatever it does in one go is undone with a
  single Undo, and it can render a key or a whole page to see the result.
- It does not install plugins: it searches the stores and recommends one, the app opens the store
  on it and you click Install. Passwords and tokens, such as those of OBS and Home Assistant, are
  never readable or writable through MCP: you enter them in the app. Secret fields of plugin
  settings and HTTP headers are hidden from the AI.

### In your language
- Spanish and English, following your system's language, or the one you pick in the settings. Even
  the texts drawn on the keys (dates, the clock in words, the moon phases) change with it.

### At home on your computer
- Lives in the menu bar or the system tray and starts with your session.
- A still screensaver when you lock your computer or leave the dock alone.
- Brightness and sleep settings, and automatic updates.
- macOS 13 or later, Windows 10 and 11, and Linux (`.AppImage`, `.deb` and `.rpm`), on Intel/AMD
  and Arm. On Linux the app asks once for the administrator password, to let you use the dock and
  its virtual keyboard; on GNOME, switching profiles with the app in front needs a small extension
  the app installs for you.

## Screenshots

| Live content on the wide key | Every type of key in one place | A screensaver for the dock |
|---|---|---|
| ![The wide key showing a clock, with its live content options](docs/screenshots/wide-key.png) | ![The catalog of types a key can be](docs/screenshots/actions.png) | ![The lock and idle settings with the screensaver themes](docs/screenshots/settings.png) |

## Getting started

Taurilanzi is in active development. To run it from source you need
[Rust](https://rustup.rs), [Bun](https://bun.sh) and Node 24. On Linux, also the libraries Tauri
needs and a few of the app's own:

```bash
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  libudev-dev libxdo-dev libasound2-dev libxkbcommon-dev
```

```bash
bun install            # dependencies, and the Node and the Python that run plugins
bun run tauri dev      # the app, talking to the dock
```

Only one app can talk to the dock at a time: quit Ulanzi Studio before starting Taurilanzi. To work
on the interface while Ulanzi Studio keeps the dock, use `bun run dev:no-dock`.

```bash
bun run test                       # UI unit tests
bun run typecheck
cd src-tauri && cargo test         # engine tests
bun run e2e                        # end-to-end tests against the real app
```

### Connect an AI assistant

Click **AI · MCP** in the sidebar, right above Account, and turn the server on. The dialog shows
the exact command to run, or the snippet to paste, for Claude Code, Codex, Gemini CLI, Claude
Desktop, Cursor, VS Code and other MCP clients, with the access token the app generates (you can
make a new one at any time). Then ask for what you want, for example: *"Make me a streaming
profile with OBS scenes on the first row"*.

<img src="docs/screenshots/mcp.png" alt="The AI · MCP dialog: the server on, and the command that connects Claude Code" width="900">

## How it works

```
┌───────────────── Taurilanzi ─────────────────┐
│  UI (Nuxt + shadcn-vue)                      │
│        │  Tauri IPC                          │
│  Engine (Rust) ── renderer (resvg) ──► USB   │──► Ulanzi D200
│        │                                     │
│  Plugin host ── WebSocket :3906 ── Node      │──► Ulanzi Studio and
│                                    Python    │    Stream Dock plugins
└──────────────────────────────────────────────┘
```

- **Engine**: one Rust thread owns the configuration, the pages on the dock and every key press.
- **Renderer**: keys are composed as SVG and rasterized with `resvg`, then sent to the dock.
- **Driver**: speaks the D200's HID protocol directly, with no vendor library.
- **Plugin host**: speaks the plugin protocols of Ulanzi Studio and of the Stream Deck, which the
  Stream Dock shares, serves the plugins' pages and runs them on the bundled Node and Python.
- **MCP server**: off by default; once turned on, it listens on `127.0.0.1` for AI assistants and
  applies their changes through the engine, with the same rules as the editor.

## Contributing

Issues and pull requests are welcome. Read [`CONTRIBUTING.md`](CONTRIBUTING.md) first: it explains
how to propose a change and points to [`AGENTS.md`](AGENTS.md) for the layout of the project, the
commands and the conventions.

## License

Copyright © 2026 FS Tech Labs.

Taurilanzi is free software, licensed under the [GNU Affero General Public License v3.0](LICENSE)
(AGPL-3.0-only). You may use, study, modify and share it. Any modified version you distribute, or
offer to others over a network, must be released under the same license, with its full source code
and the original copyright notices.

## Disclaimer

Taurilanzi is an independent project, not affiliated with or endorsed by Ulanzi. "Ulanzi" and
"Ulanzi Studio" are names of their respective owners, used only to describe compatibility.
