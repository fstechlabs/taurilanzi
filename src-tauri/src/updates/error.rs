use std::error::Error as StdError;
use std::io;
use std::path::PathBuf;

use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri_plugin_updater::Error;

/// Why an update could not be downloaded or installed, in the app's language.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("{}", trf!("updates.connection", reason = .0))]
    Connection(String),
    #[error("{}", tr!("updates.stalled"))]
    Stalled,
    #[error("{}", trf!("updates.status", status = .0))]
    Status(String),
    #[error("{}", trf!("updates.untrusted", reason = .0))]
    Untrusted(String),
    #[error("{}", tr!("updates.permission"))]
    Permission,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    #[error("{}", tr!("updates.notAuthorized"))]
    NotAuthorized,
    #[error("{}", tr!("updates.packageRefused"))]
    PackageRefused,
    #[error("{}", trf!("updates.notRestored", path = .0.display()))]
    NotRestored(PathBuf),
    #[error("{}", tr!("updates.notInstalled"))]
    NotInstalled,
    #[error("{}", trf!("updates.install", reason = .0))]
    Install(String),
}

impl From<Error> for UpdateError {
    fn from(err: Error) -> Self {
        match err {
            Error::Reqwest(err) if err.is_timeout() => Self::Stalled,
            // It only names the address: what happened is in the innermost error.
            Error::Reqwest(err) => Self::Connection(innermost(&err).to_string()),
            // The updater gives the status only inside its message.
            Error::Network(message) => match message.rsplit_once("status: ") {
                Some((_, status)) => Self::Status(status.to_owned()),
                None => Self::Connection(message),
            },
            Error::Minisign(_)
            | Error::Base64(_)
            | Error::SignatureUtf8(_)
            | Error::SignedVersionMismatch { .. }
            | Error::MissingSignedVersion
            | Error::InvalidUpdaterFormat
            | Error::BinaryNotFoundInArchive => Self::Untrusted(err.to_string()),
            Error::PackageInstallFailed | Error::DebInstallFailed | Error::AuthenticationFailed => {
                Self::PackageRefused
            }
            // Without permission from pkexec the updater turns to sudo, which may not exist.
            Error::Io(err) if err.kind() == io::ErrorKind::NotFound && from_linux_package() => {
                Self::PackageRefused
            }
            Error::Io(err) if err.kind() == io::ErrorKind::PermissionDenied => Self::Permission,
            Error::PreviousAppNotRestored(path) => Self::NotRestored(path),
            err => Self::Install(err.to_string()),
        }
    }
}

fn innermost(err: &dyn StdError) -> &dyn StdError {
    let mut cause = err;
    while let Some(source) = cause.source() {
        cause = source;
    }
    cause
}

fn from_linux_package() -> bool {
    matches!(bundle_type(), Some(BundleType::Deb | BundleType::Rpm))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_tells_its_own_reason() {
        let refused = Error::Network("Download request failed with status: 404 Not Found".into());
        assert!(
            matches!(UpdateError::from(refused), UpdateError::Status(status) if status == "404 Not Found")
        );
        assert!(matches!(
            UpdateError::from(Error::PackageInstallFailed),
            UpdateError::PackageRefused
        ));
        let denied = Error::Io(io::ErrorKind::PermissionDenied.into());
        assert!(matches!(UpdateError::from(denied), UpdateError::Permission));
    }
}
