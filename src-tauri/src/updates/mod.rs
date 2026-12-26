mod error;
mod offer;
mod reminder;
#[cfg(target_os = "linux")]
mod rpm;
mod source;
mod updater;

pub use offer::UpdateOffer;
pub use source::enabled;
pub use updater::{Status, Updates, check, install, remind_later, schedule};
