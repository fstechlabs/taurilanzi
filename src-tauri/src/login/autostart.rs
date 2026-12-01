//! A desktop file in the autostart folder: the desktop starts the app at login.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::os::linux::exec_argument;

pub fn register(label: &str, name: &str, app: &Path, background_arg: &str) -> io::Result<()> {
    let path = folder()?.join(format!("{label}.desktop"));
    let content = entry(name, app, background_arg);
    if fs::read_to_string(&path).is_ok_and(|current| current == content) {
        return Ok(());
    }
    fs::create_dir_all(path.parent().expect("autostart folder"))?;
    fs::write(&path, content)
}

fn folder() -> io::Result<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|config| config.join("autostart"))
        .ok_or_else(|| io::Error::other("HOME is not set"))
}

fn entry(name: &str, app: &Path, background_arg: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Exec={app} {background_arg}\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n",
        name = name.replace('\n', " "),
        app = exec_argument(&app.to_string_lossy()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_quotes_the_path_and_passes_the_argument() {
        let text = entry(
            "App",
            Path::new("/home/a/My Apps/app.AppImage"),
            "--background",
        );
        assert!(text.contains("Exec=\"/home/a/My Apps/app.AppImage\" --background\n"));
        assert!(text.contains("Name=App\n"));
    }
}
