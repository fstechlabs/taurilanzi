//! Where updates come from, and whether this copy of the app looks for them.

use std::time::Duration;

use tauri::AppHandle;
use tauri_plugin_updater::{Error, Updater, UpdaterExt};

use crate::exit;
use crate::login::Placement;

/// Another `latest.json`, to try the offer and the download without installing the app. Only in
/// development builds, which never install what they download.
const SOURCE_ENV: &str = "TAURILANZI_UPDATES";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Without a single byte in this time, the download is given up.
const STALLED_AFTER: Duration = Duration::from_secs(30);

/// Only the installed app updates itself.
pub fn enabled(placement: &Placement) -> bool {
    installed(placement) || trial().is_some()
}

pub fn installed(placement: &Placement) -> bool {
    placement.login_item().is_some()
}

pub fn trial() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var(SOURCE_ENV)
        .ok()
        .filter(|url| !url.trim().is_empty())
}

pub fn updater(app: &AppHandle) -> Result<Updater, Error> {
    let exiting = app.clone();
    let builder = app
        .updater_builder()
        .configure_client(|client| {
            client
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(STALLED_AFTER)
        })
        // On Windows the updater ends the process for the installer, without `RunEvent::Exit`.
        .on_before_exit(move || {
            exit::save(&exiting);
            exiting.cleanup_before_exit();
        });
    match trial() {
        Some(url) => builder.endpoints(vec![url.parse()?])?.build(),
        None => builder.build(),
    }
}
