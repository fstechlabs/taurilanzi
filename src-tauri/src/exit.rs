use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::cloud::Cloud;
use crate::engine::EngineHandle;

const CLOUD_WAIT: Duration = Duration::from_secs(5);

/// Saves what is still waiting to be written before the app ends.
pub fn save(app: &AppHandle) {
    if let Some(engine) = app.try_state::<EngineHandle>() {
        engine.flush_blocking();
    }
    // What changed in the last minutes reaches the other computers before this one is off.
    if let Some(cloud) = app.try_state::<Cloud>() {
        cloud.flush(CLOUD_WAIT);
    }
}
