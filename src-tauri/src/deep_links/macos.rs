use tauri::AppHandle;

/// macOS learns the scheme from the app's bundle.
pub fn register(_app: &AppHandle) -> std::io::Result<()> {
    Ok(())
}
