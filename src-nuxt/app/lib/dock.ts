import type { Control, DeviceModel, Key } from '~/types/engine'

/** A key at least this much wider than tall is a wide key. */
const WIDE = 1.6

/** The size a key on `index` is drawn at. */
export function keySize(model: DeviceModel | null, index: number) {
  const control = model?.controls.find(c => c.index === index)
  if (!control) {
    return { width: 196, height: 196 }
  }
  return control.kind.type === 'key' ? control.kind.image : { width: control.bounds.width, height: control.bounds.height }
}

/** Width over height of the key on `index`. */
export function keyAspect(model: DeviceModel | null, index: number) {
  const size = keySize(model, index)
  return size.width / size.height
}

export function isWide(model: DeviceModel | null, index: number) {
  return keyAspect(model, index) >= WIDE
}

/** Rounded corners that look the same on a key of any shape: 9 % of its height. */
export function keyRadius(aspect: number) {
  return `${9 / aspect}% / 9%`
}

/** Where a control sits on the face of its dock, as percentages of the panel. */
export function placement(model: DeviceModel, control: Control) {
  const { width, height } = model.panel
  const b = control.bounds
  return {
    left: `${b.x / width * 100}%`,
    top: `${b.y / height * 100}%`,
    width: `${b.width / width * 100}%`,
    height: `${b.height / height * 100}%`,
  }
}

/** How plugins name the key on `index`: its column and row, `2_1`. */
export function keyName(model: DeviceModel | null, index: number) {
  const cell = model?.controls.find(c => c.index === index)?.cell
  return cell ? `${cell.column}_${cell.row}` : `${index % 5}_${Math.floor(index / 5)}`
}

export function controlOf(model: DeviceModel | null, index: number) {
  return model?.controls.find(c => c.index === index) ?? null
}

const CONTROL_TYPES = { key: 'key', dial: 'dial', page_button: 'pageButton' } as const

/** What the control on `index` is, as the texts of the editor name it. */
export function controlTypeOf(model: DeviceModel | null, index: number) {
  const kind = controlOf(model, index)?.kind.type
  return kind ? CONTROL_TYPES[kind] : null
}

/** A knob without a screen that turns and is pressed. */
export function isDial(model: DeviceModel | null, index: number) {
  return controlOf(model, index)?.kind.type === 'dial'
}

/** Dials and page buttons have none: what is on them shows nothing. */
export function hasScreen(model: DeviceModel | null, index: number) {
  return (controlOf(model, index)?.kind.type ?? 'key') === 'key'
}

/** An empty key for a control without a screen. */
export function screenlessKey(): Key {
  return {
    kind: null,
    appearance: { background: { type: 'solid', color: { r: 0, g: 0, b: 0 } }, layers: [] },
    actions: [],
    double_press: [],
    long_press: [],
    second_state: null,
  }
}

/** Where a page button takes the dock, `-1` or `1`; null on any other control. */
export function pageStep(model: DeviceModel | null, index: number) {
  const kind = controlOf(model, index)?.kind
  return kind?.type === 'page_button' ? kind.step : null
}

/** Which dial it is, from 1 on the left. */
export function dialNumber(model: DeviceModel | null, index: number) {
  return (model?.controls.filter(c => c.kind.type === 'dial').findIndex(c => c.index === index) ?? -1) + 1
}
