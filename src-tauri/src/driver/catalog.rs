//! Every dock model the app drives.

use std::sync::LazyLock;

use super::model::DeviceModel;
use super::ulanzi;

static MODELS: LazyLock<Vec<DeviceModel>> =
    LazyLock::new(|| vec![ulanzi::models::d200(), ulanzi::models::d200x()]);

/// The model every configuration had before the app knew of others.
pub const FIRST_MODEL: &str = "ulanzi.d200";

pub fn models() -> &'static [DeviceModel] {
    &MODELS
}

pub fn model(id: &str) -> Option<&'static DeviceModel> {
    MODELS.iter().find(|m| m.id == id)
}

/// The model a USB device is, by the exact identity of one of its variants. Models that share it
/// (the D200 and the D200X) are told apart later: this is the first of them listed.
pub fn matching(vendor_id: u16, product_id: u16, interface: i32) -> Option<&'static DeviceModel> {
    MODELS
        .iter()
        .find(|m| m.matches(vendor_id, product_id, interface))
}

/// The models a device of `model` may be, as the USB identity cannot tell them apart: itself and
/// those that share one of its identities.
pub fn alike(model: &DeviceModel) -> Vec<&'static DeviceModel> {
    MODELS
        .iter()
        .filter(|other| {
            other.id == model.id
                || model
                    .variants
                    .iter()
                    .any(|v| other.matches(v.usb.vendor_id, v.usb.product_id, v.usb.interface))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn ids_are_unique_and_a_shared_usb_identity_finds_the_first_model() {
        let mut ids = HashSet::new();
        for model in models() {
            assert!(ids.insert(model.id), "{} twice", model.id);
        }
        assert!(model(FIRST_MODEL).is_some());
        let d200 = model("ulanzi.d200").unwrap();
        let usb = d200.variants[0].usb;
        assert_eq!(
            matching(usb.vendor_id, usb.product_id, usb.interface).map(|m| m.id),
            Some("ulanzi.d200")
        );
        let ids = |models: Vec<&DeviceModel>| models.iter().map(|m| m.id).collect::<Vec<_>>();
        assert_eq!(ids(alike(d200)), ["ulanzi.d200", "ulanzi.d200x"]);
        assert_eq!(
            ids(alike(model("ulanzi.d200x").unwrap())),
            ["ulanzi.d200", "ulanzi.d200x"]
        );
    }

    #[test]
    fn controls_fit_their_panel_and_grid() {
        for model in models() {
            let mut indexes = HashSet::new();
            for control in &model.controls {
                assert!(indexes.insert(control.index), "{}: index twice", model.id);
                let b = control.bounds;
                assert!(b.x + b.width <= model.panel.width, "{}: {b:?}", model.id);
                assert!(b.y + b.height <= model.panel.height, "{}: {b:?}", model.id);
                let c = control.cell;
                assert!(
                    c.column + c.column_span <= model.columns,
                    "{}: {c:?}",
                    model.id
                );
                assert!(c.row + c.row_span <= model.rows, "{}: {c:?}", model.id);
            }
        }
    }
}
