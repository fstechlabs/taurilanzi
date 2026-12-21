//! The plugins installed, and installing, removing and restarting them.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use tauri::{AppHandle, State};

use super::error::{ErrorKind, IpcError};
use crate::config::KnownPlugin;
use crate::engine::EngineHandle;
use crate::plugin_desktop;
use crate::plugins::{CatalogPlugin, PluginCatalog, Plugins};

type Result<T> = std::result::Result<T, IpcError>;
type PluginState<'a> = State<'a, Option<Arc<Plugins>>>;

fn plugins(state: &PluginState<'_>) -> Result<Arc<Plugins>> {
    state
        .inner()
        .clone()
        .ok_or_else(|| IpcError::new(ErrorKind::Unavailable, tr!("plugins.notStarted")))
}

/// Every plugin found, with its actions and whether it runs.
#[tauri::command]
#[specta::specta]
pub async fn plugin_catalog(state: PluginState<'_>) -> Result<PluginCatalog> {
    Ok(plugins(&state)?.catalog())
}

/// Installs a plugin from its ZIP or its `.ulanziPlugin` folder, and returns its id.
#[tauri::command]
#[specta::specta]
pub async fn install_plugin(
    state: PluginState<'_>,
    engine: State<'_, EngineHandle>,
    path: String,
) -> Result<String> {
    let plugins = plugins(&state)?;
    let shelf = plugins.clone();
    let id = tauri::async_runtime::spawn_blocking(move || shelf.install(&PathBuf::from(path)))
        .await
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))?
        .map_err(|err| IpcError::new(ErrorKind::Invalid, err.to_string()))?;
    note_installed(&engine, &plugins, &id, None).await;
    Ok(id)
}

/// Kept out of this computer from then on, even if other computers of the account have it.
#[tauri::command]
#[specta::specta]
pub async fn uninstall_plugin(
    state: PluginState<'_>,
    engine: State<'_, EngineHandle>,
    id: String,
) -> Result<()> {
    let plugins = plugins(&state)?;
    let plugin = id.clone();
    tauri::async_runtime::spawn_blocking(move || plugins.uninstall(&plugin))
        .await
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))?
        .map_err(|err| IpcError::new(ErrorKind::Invalid, err.to_string()))?;
    if let Err(err) = engine.plugin_uninstalled(id).await {
        log::warn!("could not keep the uninstalled plugin out of sync: {err}");
    }
    Ok(())
}

/// The account learns of the plugin, so the other computers install it too.
async fn note_installed(
    engine: &EngineHandle,
    plugins: &Plugins,
    id: &str,
    catalog: Option<String>,
) {
    let name = plugins
        .catalog()
        .plugins
        .into_iter()
        .find(|plugin| plugin.id == id)
        .map_or_else(|| id.to_owned(), |plugin| plugin.name);
    let known = BTreeMap::from([(id.to_owned(), KnownPlugin { name, catalog })]);
    if let Err(err) = engine.plugins_installed(known).await {
        log::warn!("could not note the installed plugin for sync: {err}");
    }
}

/// The plugins of the stores that run here. Read again after a while, or at once with
/// `refresh`.
#[tauri::command]
#[specta::specta]
pub async fn store_plugins(state: PluginState<'_>, refresh: bool) -> Result<Vec<CatalogPlugin>> {
    let plugins = plugins(&state)?;
    tauri::async_runtime::spawn_blocking(move || plugins.store(refresh))
        .await
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))?
        .map_err(|err| IpcError::new(ErrorKind::Unavailable, err.to_string()))
}

/// Downloads a plugin of a store and installs it, or updates it. Returns its id.
#[tauri::command]
#[specta::specta]
pub async fn install_store_plugin(
    state: PluginState<'_>,
    engine: State<'_, EngineHandle>,
    id: String,
) -> Result<String> {
    let plugins = plugins(&state)?;
    let shelf = plugins.clone();
    let package = id.clone();
    let plugin = tauri::async_runtime::spawn_blocking(move || shelf.install_from_store(&package))
        .await
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))?
        .map_err(|err| IpcError::new(ErrorKind::Invalid, err))?;
    note_installed(&engine, &plugins, &plugin, Some(id)).await;
    Ok(plugin)
}

/// Reads the plugin folder again, starting what is new.
#[tauri::command]
#[specta::specta]
pub async fn reload_plugins(state: PluginState<'_>) -> Result<()> {
    let plugins = plugins(&state)?;
    tauri::async_runtime::spawn_blocking(move || plugins.reload())
        .await
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))
}

#[tauri::command]
#[specta::specta]
pub async fn restart_plugin(state: PluginState<'_>, id: String) -> Result<()> {
    let plugins = plugins(&state)?;
    tauri::async_runtime::spawn_blocking(move || plugins.restart(&id))
        .await
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))
}

/// Shows the settings page of a plugin's action in a window over the main one, or moves the one
/// open to it. Only pages the plugin host serves open there.
#[tauri::command]
#[specta::specta]
pub async fn open_plugin_inspector(
    app: AppHandle,
    state: PluginState<'_>,
    url: String,
    title: String,
    stream_deck: bool,
) -> Result<()> {
    let port = plugins(&state)?.port();
    let page = plugin_desktop::inspector_page(&url, port)
        .ok_or_else(|| IpcError::new(ErrorKind::Invalid, tr!("plugins.inspector.notAPage")))?;
    plugin_desktop::open_inspector(&app, page, &title, stream_deck).map_err(|err| {
        IpcError::new(
            ErrorKind::Failed,
            trf!("plugins.inspector.open", reason = err).to_string(),
        )
    })
}

#[tauri::command]
#[specta::specta]
pub async fn close_plugin_inspector(app: AppHandle) {
    plugin_desktop::close_inspector(&app);
}

/// Opens the app's plugin folder in the file manager.
#[tauri::command]
#[specta::specta]
pub async fn show_plugins_folder(state: PluginState<'_>) -> Result<()> {
    let folder = plugins(&state)?.folder().to_string_lossy().into_owned();
    tauri::async_runtime::spawn_blocking(move || crate::actions::open(&folder))
        .await
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))?
        .map_err(|err| IpcError::new(ErrorKind::Failed, err.to_string()))
}
