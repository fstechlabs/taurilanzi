//! Installs the update of an rpm. The updater runs a plain `rpm -U`, which refuses packages
//! without a GPG signature since rpm 6. Ours carry the updater's signature instead, already
//! verified by then.

use std::io::Write;
use std::process::{Command, Stdio};

use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;

use super::error::UpdateError;
use crate::os::linux::outside_bundle;

/// Run as root. The package comes through its input to a file only root can write, so nothing
/// can replace it once verified.
const INSTALL: &str = r#"set -e
package=$(mktemp)
trap 'rm -f "$package"' EXIT
cat > "$package"
rpm -U --nosignature "$package"
"#;

/// What pkexec exits with when the user closes its dialog, and when permission is not given.
const NOT_AUTHORIZED: [i32; 2] = [126, 127];

/// Whether the app came from an rpm and pkexec is there. openSUSE has it in a package of its own:
/// without it, the updater has other ways of asking for the password.
pub fn applies() -> bool {
    bundle_type() == Some(BundleType::Rpm)
        && std::env::var_os("PATH").is_some_and(|path| {
            std::env::split_paths(&path).any(|dir| dir.join("pkexec").is_file())
        })
}

/// Asks for the administrator password and replaces the app; returns when it is done.
pub fn install(package: &[u8]) -> Result<(), UpdateError> {
    let failed = |err: std::io::Error| UpdateError::Install(format!("pkexec: {err}"));
    let mut child = outside_bundle(Command::new("pkexec").args(["/bin/sh", "-c", INSTALL]))
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    // Without permission nobody reads it: the exit code tells that better than this error.
    let sent = child.stdin.take().expect("piped above").write_all(package);
    let output = child.wait_with_output().map_err(failed)?;
    if output.status.success() {
        return sent.map_err(failed);
    }
    Err(refusal(
        output.status.code(),
        &String::from_utf8_lossy(&output.stderr),
    ))
}

fn refusal(code: Option<i32>, stderr: &str) -> UpdateError {
    if code.is_some_and(|code| NOT_AUTHORIZED.contains(&code)) {
        log::warn!("pkexec gave no permission: {}", stderr.trim());
        return UpdateError::NotAuthorized;
    }
    let reason = stderr.lines().map(str::trim).rfind(|line| !line.is_empty());
    UpdateError::Install(reason.unwrap_or("rpm").to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_tells_permission_from_what_rpm_says() {
        for code in NOT_AUTHORIZED {
            let refused = refusal(Some(code), "Error executing command as another user");
            assert!(matches!(refused, UpdateError::NotAuthorized));
        }
        let refused = refusal(Some(1), "error: Failed dependencies:\n\tlibfoo is needed\n");
        assert!(matches!(refused, UpdateError::Install(why) if why == "libfoo is needed"));
    }
}
