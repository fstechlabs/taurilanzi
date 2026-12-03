//! The desktop opens the links with the program of a hidden desktop file of the app's that lists
//! their schemes, made their default with `xdg-mime`. The deep-link plugin does the same, but runs
//! `update-desktop-database` and `xdg-mime` with the AppImage's libraries, which break them.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::os::linux::{exec_argument, outside_bundle};

pub fn register(app: &AppHandle) -> io::Result<()> {
    let schemes = schemes(app.config().plugins.0.get("deep-link"));
    if schemes.is_empty() {
        return Ok(());
    }
    let binary = tauri::utils::platform::current_exe()?;
    let program = app.env().appimage.map_or(binary.clone(), PathBuf::from);
    // The plugin's name for it, so the file it wrote before is the one kept up to date.
    let file_name = format!(
        "{}-handler.desktop",
        binary.file_name().unwrap_or_default().to_string_lossy()
    );
    let folder = app
        .path()
        .data_dir()
        .map_err(io::Error::other)?
        .join("applications");
    let path = folder.join(&file_name);
    let content = entry(
        &app.package_info().name,
        &program.to_string_lossy(),
        &schemes,
    );
    if !fs::read_to_string(&path).is_ok_and(|current| current == content) {
        fs::create_dir_all(&folder)?;
        fs::write(&path, content)?;
        // Only a cache of the desktop files, and not every system has it.
        match run(Command::new("update-desktop-database").arg(&folder)) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            result => result?,
        }
    }
    for scheme in &schemes {
        let mime_type = format!("x-scheme-handler/{scheme}");
        run(Command::new("xdg-mime").args(["default", &file_name, &mime_type]))?;
    }
    Ok(())
}

/// `{"schemes": [...]}` or a list of those, as the plugin reads its configuration.
fn schemes(config: Option<&Value>) -> Vec<String> {
    let protocols = match config.and_then(|config| config.get("desktop")) {
        Some(Value::Array(protocols)) => protocols.iter().collect(),
        Some(protocol) => vec![protocol],
        None => Vec::new(),
    };
    protocols
        .into_iter()
        .filter_map(|protocol| protocol.get("schemes")?.as_array())
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn entry(name: &str, program: &str, schemes: &[String]) -> String {
    let mime_types: String = schemes
        .iter()
        .map(|scheme| format!("x-scheme-handler/{scheme};"))
        .collect();
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Exec={program} %u\n\
         Terminal=false\n\
         MimeType={mime_types}\n\
         NoDisplay=true\n",
        name = name.replace('\n', " "),
        program = exec_argument(program),
    )
}

fn run(command: &mut Command) -> io::Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let status = outside_bundle(command)
        .stdin(Stdio::null())
        .status()
        .map_err(|err| io::Error::new(err.kind(), format!("`{program}`: {err}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("`{program}` failed: {status}")))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_the_schemes_of_one_protocol_or_a_list() {
        let one = json!({ "desktop": { "schemes": ["streamdeck"] } });
        assert_eq!(schemes(Some(&one)), ["streamdeck"]);
        let list = json!({ "desktop": [{ "schemes": ["a"] }, { "schemes": ["b", "c"] }] });
        assert_eq!(schemes(Some(&list)), ["a", "b", "c"]);
        assert!(schemes(None).is_empty());
    }

    #[test]
    fn the_entry_opens_the_links_with_the_app() {
        let text = entry(
            "App",
            "/home/a/My Apps/app.AppImage",
            &["streamdeck".into()],
        );
        assert!(text.contains("Exec=\"/home/a/My Apps/app.AppImage\" %u\n"));
        assert!(text.contains("MimeType=x-scheme-handler/streamdeck;\n"));
        assert!(text.contains("NoDisplay=true\n"));
    }
}
