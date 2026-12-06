use super::super::KEY_SIZE;
use super::d200::{PANEL, PITCH, SLEEP_MINUTES, keys, usb};
use crate::driver::model::{
    Cell, Control, ControlKind, DeviceModel, Family, PluginIdentity, Rect, Size, Variant,
};

/// The bar under the screen: its gap to the screen, and the size of a dial and of a button.
const BAR_GAP: u32 = 52;
const DIAL: u32 = 172;
const BUTTON: u32 = 132;

/// A D200 on a base with two page buttons and three dials, left to right under the five columns
/// of keys. It reports the D200's identity: only its inputs 15 to 19 tell it apart.
pub fn d200x() -> DeviceModel {
    let middle = PANEL.height + BAR_GAP + DIAL / 2;
    let under = |index: u8, column: u8, kind: ControlKind, size: u32| Control {
        index,
        kind,
        cell: Cell {
            row: 3,
            column,
            row_span: 1,
            column_span: 1,
        },
        bounds: Rect {
            x: u32::from(column) * PITCH + KEY_SIZE.0 / 2 - size / 2,
            y: middle - size / 2,
            width: size,
            height: size,
        },
    };
    let mut controls = keys();
    controls.extend([
        under(15, 0, ControlKind::PageButton { step: -1 }, BUTTON),
        under(16, 1, ControlKind::PageButton { step: 1 }, BUTTON),
        under(17, 2, ControlKind::Dial, DIAL),
        under(18, 3, ControlKind::Dial, DIAL),
        under(19, 4, ControlKind::Dial, DIAL),
    ]);
    DeviceModel {
        id: "ulanzi.d200x",
        name: "Ulanzi D200X",
        family: Family::Ulanzi,
        variants: vec![Variant {
            vendor: "Ulanzi",
            name: "D200X",
            usb: usb(),
        }],
        panel: Size {
            width: PANEL.width,
            height: PANEL.height + BAR_GAP + DIAL,
        },
        columns: 5,
        rows: 4,
        controls,
        sleep_minutes: SLEEP_MINUTES.to_vec(),
        firmware_press_effect: true,
        screensaver: true,
        plugins: PluginIdentity {
            elgato_type: 0,
            ulanzi_models: vec!["D200X", "D200"],
        },
        stable_serial: true,
        confirmed_on_hardware: false,
    }
}
