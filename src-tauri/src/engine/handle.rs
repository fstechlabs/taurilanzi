use std::collections::BTreeMap;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{broadcast, oneshot};
use uuid::Uuid;

use super::commands::{Change, Command, CommandError, Input, KeySlot, PageChanges, Reply};
use super::gestures::Gesture;
use super::snapshot::{EngineEvent, Snapshot};
use super::transfer::TransferPlan;
use crate::clients::Clients;
use crate::cloud::{SyncChanges, SyncExport};
use crate::config::Integration;
use crate::config::{
    Action, AppRef, Appearance, DeviceSettings, Key, KnownPlugin, Position, Preferences,
};
use crate::hass::Hass;
use crate::obs::Obs;

/// When a key was last pressed. Kept out of the snapshot because it changes all the time.
#[derive(Clone)]
pub struct Activity(Arc<Mutex<Instant>>);

impl Activity {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Instant::now())))
    }

    pub fn touch(&self) {
        *self.0.lock().expect("activity") = Instant::now();
    }

    pub fn idle(&self) -> Duration {
        self.0.lock().expect("activity").elapsed()
    }
}

/// Cheap to clone; how the rest of the app talks to the engine thread.
#[derive(Clone)]
pub struct EngineHandle {
    inputs: mpsc::Sender<Input>,
    events: broadcast::Sender<EngineEvent>,
    obs: Clients<Obs>,
    hass: Clients<Hass>,
}

impl EngineHandle {
    pub fn new(
        inputs: mpsc::Sender<Input>,
        events: broadcast::Sender<EngineEvent>,
        obs: Clients<Obs>,
        hass: Clients<Hass>,
    ) -> Self {
        Self {
            inputs,
            events,
            obs,
            hass,
        }
    }

    /// The client of an OBS server, which answers the settings and the editor without going
    /// through the engine thread.
    pub fn obs(&self, server: Uuid) -> Option<Obs> {
        self.obs.get(server)
    }

    /// The client of a Home Assistant server, which answers the settings and the editor without
    /// going through the engine thread.
    pub fn hass(&self, server: Uuid) -> Option<Hass> {
        self.hass.get(server)
    }

    pub async fn save_integration(&self, integration: Integration) -> Result<(), CommandError> {
        self.ask(|reply| Command::SaveIntegration { integration, reply })
            .await?
    }

    pub async fn delete_integration(&self, id: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::DeleteIntegration { id, reply })
            .await?
    }

    pub fn subscribe(&self) -> broadcast::Receiver<EngineEvent> {
        self.events.subscribe()
    }

    pub async fn snapshot(&self) -> Result<Snapshot, CommandError> {
        self.ask(Command::Snapshot).await
    }

    pub async fn set_key(
        &self,
        page: Uuid,
        index: u8,
        key: Option<Key>,
    ) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetKey {
            page,
            index,
            key,
            reply,
        })
        .await?
    }

    /// `appearance` once the action the key at `slot` is goes from `before` to `after`: with the
    /// title and icon of the new one where the key has none of its own.
    pub async fn dress_key(
        &self,
        slot: KeySlot,
        appearance: Appearance,
        before: Option<Action>,
        after: Option<Action>,
    ) -> Result<Appearance, CommandError> {
        self.ask(|reply| Command::DressKey {
            slot,
            appearance,
            before: Box::new(before),
            after: Box::new(after),
            reply,
        })
        .await?
    }

    pub async fn set_device(
        &self,
        device: Uuid,
        settings: DeviceSettings,
    ) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetDevice {
            device,
            settings,
            reply,
        })
        .await?
    }

    /// The dock the editor shows, which commands without one are about.
    pub async fn focus_device(&self, device: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::FocusDevice { device, reply })
            .await?
    }

    pub async fn set_device_model(&self, device: Uuid, model: String) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetDeviceModel {
            device,
            model,
            reply,
        })
        .await?
    }

    pub async fn dismiss_model_notice(&self, device: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::DismissModelNotice { device, reply })
            .await?
    }

    pub async fn try_dial(
        &self,
        page: Uuid,
        index: u8,
        input: crate::driver::DialInput,
    ) -> Result<(), CommandError> {
        self.ask(|reply| Command::TryDial {
            page,
            index,
            input,
            reply,
        })
        .await?
    }

    pub async fn rename_device(&self, device: Uuid, name: String) -> Result<(), CommandError> {
        self.ask(|reply| Command::RenameDevice {
            device,
            name,
            reply,
        })
        .await?
    }

    pub async fn forget_device(&self, device: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::ForgetDevice { device, reply })
            .await?
    }

    pub async fn transfer_plan(
        &self,
        profile: Uuid,
        device: Uuid,
    ) -> Result<TransferPlan, CommandError> {
        self.ask(|reply| Command::TransferPlan {
            profile,
            device,
            reply,
        })
        .await?
    }

    pub async fn set_preferences(&self, preferences: Preferences) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetPreferences { preferences, reply })
            .await?
    }

    pub async fn try_screensaver(&self, on: bool) -> Result<(), CommandError> {
        self.ask(|reply| Command::TryScreensaver { on, reply })
            .await
    }

    pub async fn key_image(&self, page: Uuid, index: u8) -> Result<Vec<u8>, CommandError> {
        self.ask(|reply| Command::KeyImage { page, index, reply })
            .await?
    }

    pub async fn preview(
        &self,
        page: Option<Uuid>,
        index: u8,
        appearance: Appearance,
    ) -> Result<Vec<u8>, CommandError> {
        self.ask(|reply| Command::Preview {
            page,
            index,
            appearance,
            reply,
        })
        .await?
    }

    pub async fn fonts(&self) -> Result<Vec<String>, CommandError> {
        self.ask(Command::Fonts).await
    }

    pub async fn set_paused(&self, paused: bool) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetPaused { paused, reply }).await
    }

    pub async fn set_profile(&self, id: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetProfile { id, reply }).await?
    }

    pub async fn create_page(
        &self,
        name: Option<String>,
        position: Position,
    ) -> Result<Uuid, CommandError> {
        self.ask(|reply| Command::CreatePage {
            name,
            position,
            reply,
        })
        .await?
    }

    pub async fn update_page(&self, id: Uuid, changes: PageChanges) -> Result<(), CommandError> {
        self.ask(|reply| Command::UpdatePage { id, changes, reply })
            .await?
    }

    pub async fn duplicate_page(&self, id: Uuid) -> Result<Uuid, CommandError> {
        self.ask(|reply| Command::DuplicatePage { id, reply })
            .await?
    }

    pub async fn delete_page(&self, id: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::DeletePage { id, reply }).await?
    }

    pub async fn set_home_page(&self, id: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetHomePage { id, reply }).await?
    }

    pub async fn show_page(&self, id: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::ShowPage { id, reply }).await?
    }

    pub async fn edit_page(&self, id: Option<Uuid>) -> Result<(), CommandError> {
        self.ask(|reply| Command::EditPage { id, reply }).await?
    }

    pub async fn move_key(&self, from: KeySlot, to: KeySlot) -> Result<(), CommandError> {
        self.ask(|reply| Command::MoveKey { from, to, reply })
            .await?
    }

    pub async fn copy_key(&self, from: KeySlot, to: KeySlot) -> Result<bool, CommandError> {
        self.ask(|reply| Command::CopyKey { from, to, reply })
            .await?
    }

    pub async fn duplicate_key(
        &self,
        from: KeySlot,
        new_page: Position,
    ) -> Result<KeySlot, CommandError> {
        self.ask(|reply| Command::DuplicateKey {
            from,
            new_page,
            reply,
        })
        .await?
    }

    pub async fn press_key(
        &self,
        page: Uuid,
        index: u8,
        gesture: Gesture,
    ) -> Result<(), CommandError> {
        self.ask(|reply| Command::PressKey {
            page,
            index,
            gesture,
            reply,
        })
        .await?
    }

    pub async fn undo(&self) -> Result<(), CommandError> {
        self.ask(Command::Undo).await?
    }

    pub async fn redo(&self) -> Result<(), CommandError> {
        self.ask(Command::Redo).await?
    }

    pub async fn create_profile(
        &self,
        device: Option<Uuid>,
        name: Option<String>,
    ) -> Result<Uuid, CommandError> {
        self.ask(|reply| Command::CreateProfile {
            device,
            name,
            reply,
        })
        .await?
    }

    pub async fn rename_profile(&self, id: Uuid, name: String) -> Result<(), CommandError> {
        self.ask(|reply| Command::RenameProfile { id, name, reply })
            .await?
    }

    pub async fn duplicate_profile(&self, id: Uuid) -> Result<Uuid, CommandError> {
        self.ask(|reply| Command::DuplicateProfile { id, reply })
            .await?
    }

    pub async fn delete_profile(&self, id: Uuid) -> Result<(), CommandError> {
        self.ask(|reply| Command::DeleteProfile { id, reply })
            .await?
    }

    pub async fn move_profile(&self, id: Uuid, index: usize) -> Result<(), CommandError> {
        self.ask(|reply| Command::MoveProfile { id, index, reply })
            .await?
    }

    pub async fn link_app(&self, profile: Uuid, app: AppRef) -> Result<(), CommandError> {
        self.ask(|reply| Command::LinkApp {
            profile,
            app,
            reply,
        })
        .await?
    }

    pub async fn unlink_app(&self, profile: Uuid, app: String) -> Result<(), CommandError> {
        self.ask(|reply| Command::UnlinkApp {
            profile,
            app,
            reply,
        })
        .await?
    }

    pub async fn pin_profile(&self, id: Uuid, pinned: bool) -> Result<(), CommandError> {
        self.ask(|reply| Command::PinProfile { id, pinned, reply })
            .await?
    }

    pub async fn set_profile_local(&self, id: Uuid, local: bool) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetProfileLocal { id, local, reply })
            .await?
    }

    pub async fn plugins_installed(
        &self,
        plugins: BTreeMap<String, KnownPlugin>,
    ) -> Result<(), CommandError> {
        self.ask(|reply| Command::PluginsInstalled { plugins, reply })
            .await?
    }

    pub async fn plugin_uninstalled(&self, id: String) -> Result<(), CommandError> {
        self.ask(|reply| Command::PluginUninstalled { id, reply })
            .await?
    }

    pub fn plugins_installed_blocking(
        &self,
        plugins: BTreeMap<String, KnownPlugin>,
    ) -> Result<(), CommandError> {
        self.ask_blocking(|reply| Command::PluginsInstalled { plugins, reply })?
    }

    pub fn flush_blocking(&self) {
        let _ = self.ask_blocking(Command::Flush);
    }

    /// For sync, which runs on a thread of its own.
    pub fn sync_export_blocking(&self) -> Result<SyncExport, CommandError> {
        self.ask_blocking(Command::SyncExport)
    }

    pub fn apply_sync_blocking(&self, changes: SyncChanges) -> Result<SyncExport, CommandError> {
        self.ask_blocking(|reply| Command::ApplySync { changes, reply })?
    }

    /// The whole configuration, every profile included.
    pub async fn config(&self) -> Result<crate::config::Config, CommandError> {
        self.ask(Command::Config).await.map(|config| *config)
    }

    /// Applies every change or none, as one step of undo; answers whether anything changed.
    pub async fn apply(&self, changes: Vec<Change>) -> Result<bool, CommandError> {
        self.ask(|reply| Command::Apply { changes, reply }).await?
    }

    pub async fn set_plugin_settings(
        &self,
        placement: Uuid,
        settings: serde_json::Value,
    ) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetPluginSettings {
            placement,
            settings,
            reply,
        })
        .await?
    }

    pub async fn set_global_plugin_settings(
        &self,
        plugin: String,
        settings: serde_json::Value,
    ) -> Result<(), CommandError> {
        self.ask(|reply| Command::SetGlobalPluginSettings {
            plugin,
            settings,
            reply,
        })
        .await?
    }

    fn ask_blocking<T>(
        &self,
        command: impl FnOnce(Reply<T>) -> Command,
    ) -> Result<T, CommandError> {
        let (reply, response) = oneshot::channel();
        self.inputs
            .send(Input::Command(command(reply)))
            .map_err(|_| CommandError::EngineStopped)?;
        response
            .blocking_recv()
            .map_err(|_| CommandError::EngineStopped)
    }

    async fn ask<T>(&self, command: impl FnOnce(Reply<T>) -> Command) -> Result<T, CommandError> {
        let (reply, response) = oneshot::channel();
        self.inputs
            .send(Input::Command(command(reply)))
            .map_err(|_| CommandError::EngineStopped)?;
        response.await.map_err(|_| CommandError::EngineStopped)
    }
}
