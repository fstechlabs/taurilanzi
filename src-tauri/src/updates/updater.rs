use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Error, Update};
use tauri_specta::Event;

use super::error::UpdateError;
use super::offer::{DownloadProgress, UpdateOffer, UpdateStage};
use super::reminder::Reminder;
use super::source;
use crate::ipc::UpdateOffered;
use crate::state::AppState;
use crate::tray;

const FIRST_CHECK: Duration = Duration::from_secs(30);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    UpToDate,
    /// No update server in the configuration of this build.
    NotConfigured,
    CheckFailed,
    /// Waiting for the user to ask for it, with why the last attempt failed, if there was one.
    Available {
        version: String,
        failure: Option<String>,
    },
    Downloading(String),
    Installing(String),
}

struct Current {
    status: Status,
    update: Option<Update>,
    progress: DownloadProgress,
}

pub struct Updates {
    current: Mutex<Current>,
    reminder: Reminder,
}

impl Updates {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            current: Mutex::new(Current {
                status: Status::Idle,
                update: None,
                progress: DownloadProgress::default(),
            }),
            reminder: Reminder::load(data_dir),
        }
    }

    fn current(&self) -> MutexGuard<'_, Current> {
        self.current.lock().expect("update status")
    }

    pub fn status(&self) -> Status {
        self.current().status.clone()
    }

    pub fn offer(&self) -> Option<UpdateOffer> {
        let current = self.current();
        let (version, stage) = match &current.status {
            Status::Available { version, failure }
                if failure.is_some() || !self.reminder.postponed() =>
            {
                let failure = failure.clone();
                (version, UpdateStage::Available { failure })
            }
            Status::Downloading(version) => (version, UpdateStage::Downloading(current.progress)),
            Status::Installing(version) => (version, UpdateStage::Installing),
            _ => return None,
        };
        Some(UpdateOffer::new(version, stage))
    }

    /// False if there is nothing to check now. An update already offered stays offered while a
    /// newer one is looked for.
    fn start_check(&self) -> bool {
        let mut current = self.current();
        match current.status {
            Status::Checking | Status::Downloading(_) | Status::Installing(_) => return false,
            Status::Available { .. } => {}
            _ => current.status = Status::Checking,
        }
        true
    }

    fn checked(&self, result: Result<Option<Update>, Error>) {
        let mut current = self.current();
        // The user may have asked for the offered update during the check.
        if !matches!(current.status, Status::Checking | Status::Available { .. }) {
            return;
        }
        let update = match result {
            Ok(update) => update,
            Err(err) => {
                let status = match err {
                    Error::EmptyEndpoints => Status::NotConfigured,
                    err => {
                        log::warn!("update check failed: {err}");
                        Status::CheckFailed
                    }
                };
                if current.status == Status::Checking {
                    current.status = status;
                }
                return;
            }
        };
        let found = update.as_ref().map(|update| update.version.as_str());
        match (found, &current.status) {
            (None, _) => current.status = Status::UpToDate,
            (Some(found), Status::Available { version, .. }) if version == found => {}
            (Some(found), _) => {
                current.status = Status::Available {
                    version: found.to_owned(),
                    failure: None,
                }
            }
        }
        current.update = update;
    }

    /// Takes the offered update to install it. None if there is none, or it is already on its way.
    fn accept(&self) -> Option<Update> {
        let mut current = self.current();
        if !matches!(current.status, Status::Available { .. }) {
            return None;
        }
        let update = current.update.clone()?;
        current.progress = DownloadProgress::default();
        current.status = Status::Downloading(update.version.clone());
        Some(update)
    }

    fn set(&self, status: Status) {
        self.current().status = status;
    }

    fn forget_failure(&self) {
        if let Status::Available { failure, .. } = &mut self.current().status {
            *failure = None;
        }
    }
}

/// Checks soon after start and then every few hours, if this copy of the app updates itself.
pub fn schedule(app: AppHandle) {
    if !source::enabled(&app.state::<AppState>().placement) {
        return;
    }
    thread::spawn(move || {
        if source::trial().is_none() {
            thread::sleep(FIRST_CHECK);
        }
        loop {
            check(&app);
            thread::sleep(CHECK_EVERY);
        }
    });
}

/// Only looks for an update: nothing is downloaded until the user asks.
pub fn check(app: &AppHandle) {
    if !app.state::<AppState>().updates.start_check() {
        return;
    }
    changed(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = match source::updater(&app) {
            Ok(updater) => updater.check().await,
            Err(err) => Err(err),
        };
        app.state::<AppState>().updates.checked(result);
        changed(&app);
    });
}

/// Tells the menu bar and the window.
fn changed(app: &AppHandle) {
    tray::refresh(app);
    tell_window(app);
}

fn tell_window(app: &AppHandle) {
    let offer = app.state::<AppState>().updates.offer();
    if let Err(err) = UpdateOffered(offer).emit(app) {
        log::warn!("could not tell the window about the update: {err}");
    }
}

/// Downloads the offered update, replaces the app and starts it again, away from the caller's
/// thread. The dock goes blank for about a second.
pub fn install(app: &AppHandle) {
    let Some(update) = app.state::<AppState>().updates.accept() else {
        return;
    };
    changed(app);
    let app = app.clone();
    thread::spawn(move || match download_and_install(&app, &update) {
        Ok(()) => {
            log::info!("update {} installed, restarting", update.version);
            app.restart();
        }
        Err(err) => {
            log::warn!("update to {} failed: {err}", update.version);
            app.state::<AppState>().updates.set(Status::Available {
                version: update.version,
                failure: Some(err.to_string()),
            });
            changed(&app);
        }
    });
}

fn download_and_install(app: &AppHandle, update: &Update) -> Result<(), UpdateError> {
    let state = app.state::<AppState>();
    // The signature is verified as part of the download.
    let package = tauri::async_runtime::block_on(update.download(progress_teller(app), || {}))?;
    log::info!("update {} downloaded", update.version);
    if !source::installed(&state.placement) {
        return Err(UpdateError::NotInstalled);
    }
    state
        .updates
        .set(Status::Installing(update.version.clone()));
    changed(app);
    #[cfg(target_os = "linux")]
    if super::rpm::applies() {
        return super::rpm::install(&package);
    }
    // On Windows it does not return: it quits for the installer.
    Ok(update.install(package)?)
}

/// Adds up the chunks as they arrive and tells the window, but not of every one.
fn progress_teller(app: &AppHandle) -> impl FnMut(usize, Option<u64>) {
    let app = app.clone();
    let mut downloaded = 0;
    let mut told: Option<Instant> = None;
    move |chunk, total| {
        downloaded += chunk as u64;
        app.state::<AppState>().updates.current().progress =
            DownloadProgress::new(downloaded, total);
        if total == Some(downloaded) || told.is_none_or(|at| at.elapsed() >= PROGRESS_EVERY) {
            told = Some(Instant::now());
            tell_window(&app);
        }
    }
}

/// Hides the offer for a week; the menu bar still offers the update.
pub fn remind_later(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Err(err) = state.updates.reminder.postpone() {
        log::warn!("could not save when to remind about the update: {err}");
    }
    state.updates.forget_failure();
    changed(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn available(failure: Option<&str>) -> Status {
        Status::Available {
            version: "2.0.0".into(),
            failure: failure.map(str::to_owned),
        }
    }

    fn updates(status: Status) -> (tempfile::TempDir, Updates) {
        let dir = tempfile::tempdir().unwrap();
        let updates = Updates::new(dir.path());
        updates.set(status);
        (dir, updates)
    }

    fn stage(updates: &Updates) -> Option<UpdateStage> {
        updates.offer().map(|offer| offer.stage)
    }

    #[test]
    fn a_check_ends_in_what_it_found() {
        let (_dir, updates) = updates(Status::Idle);
        for (result, status) in [
            (Ok(None), Status::UpToDate),
            (Err(Error::EmptyEndpoints), Status::NotConfigured),
            (Err(Error::ReleaseNotFound), Status::CheckFailed),
        ] {
            assert!(updates.start_check());
            assert_eq!(updates.status(), Status::Checking);
            assert!(!updates.start_check());
            updates.checked(result);
            assert_eq!(updates.status(), status);
            assert_eq!(updates.offer(), None);
        }
    }

    #[test]
    fn an_offer_stays_while_a_newer_one_is_looked_for() {
        let (_dir, updates) = updates(available(None));
        assert!(updates.start_check());
        assert_eq!(updates.status(), available(None));
        updates.checked(Err(Error::ReleaseNotFound));
        assert_eq!(updates.status(), available(None));
        updates.checked(Ok(None));
        assert_eq!(updates.status(), Status::UpToDate);
    }

    #[test]
    fn a_check_never_interrupts_an_update_on_its_way() {
        for status in [
            Status::Downloading("2.0.0".into()),
            Status::Installing("2.0.0".into()),
        ] {
            let (_dir, updates) = updates(status.clone());
            assert!(!updates.start_check());
            updates.checked(Ok(None));
            assert_eq!(updates.status(), status);
            assert!(updates.accept().is_none());
        }
    }

    #[test]
    fn a_postponed_offer_comes_back_only_when_the_user_asks_for_it() {
        let (_dir, updates) = updates(available(None));
        assert_eq!(
            stage(&updates),
            Some(UpdateStage::Available { failure: None })
        );
        updates.reminder.postpone().unwrap();
        assert_eq!(stage(&updates), None);

        updates.set(Status::Downloading("2.0.0".into()));
        let progress = DownloadProgress {
            downloaded: 5,
            total: Some(10),
        };
        updates.current().progress = progress;
        assert_eq!(stage(&updates), Some(UpdateStage::Downloading(progress)));

        updates.set(available(Some("no space")));
        assert_eq!(
            stage(&updates),
            Some(UpdateStage::Available {
                failure: Some("no space".into())
            })
        );
        updates.forget_failure();
        assert_eq!(stage(&updates), None);
    }
}
