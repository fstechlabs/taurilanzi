//! What the UI needs of the system: what actions may do, and the browser for its links.

use super::error::{ErrorKind, IpcError};
use crate::actions;

type Result<T> = std::result::Result<T, IpcError>;

/// Whether the app may press keys and type, which shortcuts and text need: macOS asks for
/// Accessibility, Linux for a udev rule; Windows always lets it.
#[tauri::command]
#[specta::specta]
pub fn accessibility_granted() -> bool {
    actions::accessibility_granted()
}

/// Asks for the permission: on macOS shows the system prompt, which adds the app to the
/// Accessibility list, and opens that list; on Linux asks for the password to install the rule,
/// and returns once it is done.
#[tauri::command]
#[specta::specta]
pub async fn request_accessibility() {
    let _ = tauri::async_runtime::spawn_blocking(|| {
        actions::request_accessibility();
        if let Err(err) = actions::open_accessibility_settings() {
            log::warn!("could not open the Accessibility settings: {err}");
        }
    })
    .await;
}

/// Opens a link of the window in the browser, as `open_url` actions do: on Linux they reach the
/// browser without the AppImage's libraries, which the opener plugin passed on.
#[tauri::command]
#[specta::specta]
pub async fn open_external(url: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || actions::open_web(&url))
        .await
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))?
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))
}

/// Audio outputs a sound can be sent to.
#[tauri::command]
#[specta::specta]
pub async fn audio_outputs() -> Vec<String> {
    actions::output_devices()
}
