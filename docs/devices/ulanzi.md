# Ulanzi

Ulanzi's own stream docks (not made by Mirabox): a small Linux computer behind a screen with a key
overlay, over USB HID. The D200 is the original; the D200X is a D200 on a base with two page
buttons and three dials. Both report the same USB identity and the same `DeviceType`.

## Sources

| Project | Language | Licence | Independent of | What it covers |
|---|---|---|---|---|
| Taurilanzi's own driver | Rust | — | — | The D200, on the owner's device |
| UlanziTechnology/UlanziDeckPlugin-SDK and its common libraries | JS, Python | Apache-2.0 | official | Plugin protocol, dial events and layouts, device names |
| redphx/strmdck, fkras/homedeck | Python | MIT | one line | D200 protocol, Ulanzi Studio behaviour |
| Tyaaa-aa/Ulanzi-Deck-Linux | Rust | MIT | uses homedeck's findings | A D200 on a dial base, firmware notes |
| bitfocus/companion-surface-ulanzi-stream-controller | TypeScript | MIT | ported from strmdck | D200 and D200X controls |
| edubox/opendeck-ulanzi-d200x (and forks) | Rust, Python | GPL-3.0 | its own line | A real D200X |
| eitchtee/OpenUlanzi | Rust | MIT | none cited | A real D200X |
| F-Amaral/d200x-button-box-linux | Python | MIT | credits several | A real D200X |
| arturs03/ulanzi-d200x | Python | MIT | protocol from edubox and others | A user's D200X logs |
| A user's patch of this app (issue #11) | Rust | — | — | A real D200X |

Facts only were read from these; nothing was copied.

## Protocol

- USB `2207:0019`, interface 0 (interface 1 is a keyboard). Every write is report ID `0x00` and
  1024 bytes.
- Messages: `7C 7C`, a 2-byte command (big-endian), a 4-byte length (little-endian), the payload.
- Device info, command `0x0303`: JSON with `SerialNumber`, `DeviceType`, `Dversion` and
  `HardwareVersion`. A D200X says `"DeviceType": "D200"`: nothing in it tells the models apart.
- Input, command `0x0101`: payload byte 1 is the control, byte 2 its type (1 key or button, 2 dial),
  byte 3 its value.
  - Keys 0–13 and page buttons 15 (left) and 16 (right): 1 down, 0 up. The buttons only report;
    the host changes the page.
  - Dials 17, 18 and 19, left to right: 2 one step counter-clockwise, 3 one step clockwise, 1 press
    and 0 release. One message per step, with no count. A dial sends its press and its release
    together, when it is let go, so a held dial cannot be told.
- Pages go up as a ZIP of PNGs with a manifest; the wide key is index 13, `3_2`. The host sends a
  keep-alive or the dock leaves for its own screens.

## Commands never sent

- `0x000C`: a firmware image. A failed update leaves the dock stuck until it is opened and
  reflashed.
- Whatever updates the dial controller, over the dock's internal serial line.

## Models

| Model id | Variants | Controls | Images | Confirmed on hardware |
|---|---|---|---|---|
| `ulanzi.d200` | Ulanzi D200, `2207:0019` | 13 keys of 196 px, a wide key of 452×196 | PNG in a ZIP | Yes |
| `ulanzi.d200x` | Ulanzi D200X, `2207:0019` | The D200's keys, 2 page buttons, 3 dials without screens | PNG in a ZIP | No |

## Facts per model

- D200X keys, indexes and sizes as the D200's: every source, and a user ran this app's D200 driver
  on a D200X.
- D200X page buttons on 15 and 16 and dials on 17–19, left to right: six projects with the device,
  and the user's patch.
- Dial values 0–3 as above: every source.
- Press and release together on letting go: three sources with the device.
- No identity field tells a D200X from a D200: four sources with the device. The app asks the user
  when a dock of this identity connects for the first time, and takes it for a D200X once it uses
  a control only a D200X has.
- No screen on the dials: product images and every source. Ulanzi's plugin SDK describes a dial
  layout of 126×140 per dial inside a 458×196 area; how Ulanzi Studio shows it on the dock is not
  known, so the app shows nothing for dials.

## Open questions

- Values 4 and 5 of a dial (turns while held): sources disagree on which way each is. The app
  ignores them until a capture settles it.
- Where and how Ulanzi Studio draws the dials' layouts on the dock (its small-window mode for
  dials): no source has captured it.
- The `key` Ulanzi Studio gives a dial in plugin events: the app uses `2_3`, `3_3` and `4_3` (the
  dials' column and row under the keys), which Studio's manifests suggest but no capture confirms.
- Lock and unlock commands: `0x0004`/`0x0005` or `0x000F`/`0x0010`. Not used.
