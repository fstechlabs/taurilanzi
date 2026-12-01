use tauri::AppHandle;
use tauri_plugin_deep_link::DeepLinkExt;

pub fn register(app: &AppHandle) -> std::io::Result<()> {
    app.deep_link()
        .register_all()
        .map_err(std::io::Error::other)
}
