//! What a dock model is, for everything that is not its driver: the layout the editor draws, the
//! sizes keys are rendered at, the rules a configuration of it follows and how plugins see it.

use serde::Serialize;

/// One hardware layout. Rebrands of the same hardware are variants of one model.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct DeviceModel {
    /// Kept in configurations: never renamed once released.
    pub id: &'static str,
    pub name: &'static str,
    pub family: Family,
    pub variants: Vec<Variant>,
    /// The face of the device, in the pixels its controls are laid out in.
    pub panel: Size,
    pub columns: u8,
    pub rows: u8,
    pub controls: Vec<Control>,
    /// Sleep times the firmware offers, in minutes; `0` never sleeps.
    pub sleep_minutes: Vec<u32>,
    /// The firmware shows a press by itself, so keys are drawn without one.
    pub firmware_press_effect: bool,
    /// The device keeps a picture of the whole panel to show while nobody talks to it.
    pub screensaver: bool,
    pub plugins: PluginIdentity,
    /// Whether the serial number tells two units apart; otherwise the USB port does.
    pub stable_serial: bool,
    pub confirmed_on_hardware: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Ulanzi,
}

/// A product sold with this hardware, and how it shows up on USB.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct Variant {
    pub vendor: &'static str,
    pub name: &'static str,
    pub usb: Usb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct Usb {
    pub vendor_id: u16,
    pub product_id: u16,
    /// The HID interface the driver talks to.
    pub interface: i32,
}

/// Something on the device the configuration can put a key on.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct Control {
    /// Where its key is kept in a page.
    pub index: u8,
    pub kind: ControlKind,
    pub cell: Cell,
    /// Where it sits on the panel.
    pub bounds: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlKind {
    /// A key with a screen, drawn as a whole image of this size.
    Key { image: Size },
    /// A knob without a screen that turns both ways, a step at a time, and is pressed.
    Dial,
    /// A button without a screen that moves the dock to the page before (`-1`) or after (`1`),
    /// unless the page has a key with `actions` on it.
    PageButton { step: i8 },
}

/// The control's place in the grid of the layout, with the cells it spans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct Cell {
    pub row: u8,
    pub column: u8,
    pub row_span: u8,
    pub column_span: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// How the plugin SDKs are told about the device.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct PluginIdentity {
    /// Elgato's device type for the Stream Deck with the same keypad, or 0.
    pub elgato_type: u8,
    /// The model names Ulanzi's plugins filter their actions by: its own first, then those of
    /// the models whose plugins it runs too. Empty for docks Ulanzi's plugins do not know.
    pub ulanzi_models: Vec<&'static str>,
}

impl DeviceModel {
    pub fn control(&self, index: u8) -> Option<&Control> {
        self.controls.iter().find(|c| c.index == index)
    }

    /// The size a key on `index` is drawn at, if the control has a screen.
    pub fn image_size(&self, index: u8) -> Option<Size> {
        self.control(index).and_then(|control| match control.kind {
            ControlKind::Key { image } => Some(image),
            ControlKind::Dial | ControlKind::PageButton { .. } => None,
        })
    }

    /// The screen behind the keys: from the panel's corner to the far edges of the keys with one.
    /// The whole panel when it has nothing else; less when it has dials or buttons below.
    pub fn screen(&self) -> Size {
        self.controls
            .iter()
            .filter(|c| matches!(c.kind, ControlKind::Key { .. }))
            .fold(
                Size {
                    width: 0,
                    height: 0,
                },
                |size, c| Size {
                    width: size.width.max(c.bounds.x + c.bounds.width),
                    height: size.height.max(c.bounds.y + c.bounds.height),
                },
            )
    }

    /// Which dial `index` is, counted from 0 in the order of the controls, if it is one.
    pub fn dial_number(&self, index: u8) -> Option<u8> {
        let dials = self.controls.iter().filter(|c| c.kind == ControlKind::Dial);
        dials
            .clone()
            .position(|c| c.index == index)
            .map(|at| at as u8)
    }

    /// Rows of the grid that hold keys: Stream Deck plugins count keys only, not dials.
    pub fn key_rows(&self) -> u8 {
        self.controls
            .iter()
            .filter(|c| matches!(c.kind, ControlKind::Key { .. }))
            .map(|c| c.cell.row + c.cell.row_span)
            .max()
            .unwrap_or(self.rows)
    }

    pub fn is_dial(&self, index: u8) -> bool {
        self.control(index)
            .is_some_and(|c| c.kind == ControlKind::Dial)
    }

    /// Whether both are keys, dials or page buttons, so what one holds can go on the other.
    pub fn same_kind(&self, a: u8, b: u8) -> bool {
        self.same_kind_on(a, self, b)
    }

    /// The same between a control of this model and one of `other`.
    pub fn same_kind_on(&self, a: u8, other: &Self, b: u8) -> bool {
        match (self.control(a), other.control(b)) {
            (Some(a), Some(b)) => {
                std::mem::discriminant(&a.kind) == std::mem::discriminant(&b.kind)
            }
            _ => false,
        }
    }

    /// The step of the page button on `index`, if it is one.
    pub fn page_step(&self, index: u8) -> Option<i8> {
        match self.control(index)?.kind {
            ControlKind::PageButton { step } => Some(step),
            _ => None,
        }
    }

    pub fn indexes(&self) -> impl Iterator<Item = u8> + '_ {
        self.controls.iter().map(|c| c.index)
    }

    /// Where a key of this model is in the grid, as plugins name it: `column_row`.
    pub fn key_name(&self, index: u8) -> String {
        let cell = self.control(index).map(|c| c.cell).unwrap_or(Cell {
            row: 0,
            column: 0,
            row_span: 1,
            column_span: 1,
        });
        format!("{}_{}", cell.column, cell.row)
    }

    /// The name Ulanzi's plugins know the model by.
    pub fn ulanzi_name(&self) -> &'static str {
        self.plugins
            .ulanzi_models
            .first()
            .copied()
            .unwrap_or(self.name)
    }

    pub fn matches(&self, vendor_id: u16, product_id: u16, interface: i32) -> bool {
        self.variants.iter().any(|v| {
            v.usb.vendor_id == vendor_id
                && v.usb.product_id == product_id
                && v.usb.interface == interface
        })
    }
}
