use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use log::{info, warn};
use tokio::sync::broadcast;
use uuid::Uuid;

use super::actions::{check_control, check_key};
use super::appearance::{self, PageVars};
use super::commands::{Command, CommandError, Input, KeySlot, Reply};
use super::docks::Docks;
use super::follow::followed;
use super::gestures::{Gesture, Reacts};
use super::handle::Activity;
use super::history::{History, Target};
use super::key_widgets::KeyWidgets;
use super::live::Live;
use super::pages::NewPage;
use super::plugins::{PluginKeys, plugin_action};
use super::profiles::NewProfile;
use super::results::Results;
use super::screen::ScreenMode;
use super::snapshot::{DeviceSummary, EngineEvent, ProfileSummary, Snapshot};
use super::sync::Saved;
use super::widgets::Feeds;
use crate::actions;
use crate::config::{
    AppRef, Config, DeviceSettings, Key, Navigation, Page, Profile, ScreensaverImage, Store,
    Widget, assets_in, rules,
};
use crate::driver::DeviceModel;
use crate::hass::{HassReport, Wants as HassWants};
use crate::monitor::Monitor;
use crate::obs::{ObsReport, Wants};
use crate::render::{Color, KeyDesign, Layer, Renderer};
use resvg::tiny_skia::Pixmap;

/// Unused images are kept this long, in case an editor still has them open.
const ORPHAN_MIN_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const PRUNE_INTERVAL: Duration = Duration::from_secs(60 * 60);

pub struct Engine {
    pub(super) store: Store,
    pub(super) config: Config,
    pub(super) navigation: Navigation,
    pub(super) renderer: Renderer,
    pub(super) docks: Docks,
    /// The dock the editor shows.
    pub(super) focus: Uuid,
    events: broadcast::Sender<EngineEvent>,
    pub(super) paused: bool,
    pub(super) activity: Activity,
    /// Lets actions running on their own thread ask the engine to move the dock.
    pub(super) inputs: Sender<Input>,
    pub(super) context: actions::Context,
    pub(super) history: History,
    /// Keys of two states now in their second one. Runtime state, like the path.
    pub(super) second_states: HashSet<(Uuid, u8)>,
    /// Something the snapshot shows changed while handling the current input.
    pub(super) changed: bool,
    last_prune: Option<Instant>,
    /// The screensaver picture last drawn, and for which choice and model.
    pub(super) screensaver_drawn: Option<(ScreensaverImage, &'static str, Pixmap)>,
    /// Bumped for every copy of the screensaver sent to the dock, so a slow, older one is dropped.
    pub(super) screensaver_uploads: Arc<AtomicU64>,
    pub(super) front_app: Option<AppRef>,
    pub(super) live: Live,
    pub(super) key_widgets: KeyWidgets,
    /// Readings for the system monitor and network widgets, taken only while one is drawn.
    pub(super) monitor: Monitor,
    pub(super) results: Results,
    pub(super) plugin_keys: PluginKeys,
    /// Each OBS server as its client last reported it.
    pub(super) obs: BTreeMap<Uuid, ObsReport>,
    /// What each OBS client was last asked for, so it is only told about changes.
    pub(super) obs_wants: BTreeMap<Uuid, Wants>,
    /// Each Home Assistant server as its client last reported it.
    pub(super) hass: BTreeMap<Uuid, HassReport>,
    pub(super) hass_wants: BTreeMap<Uuid, HassWants>,
    /// When each profile, and the settings, were last edited since the app started.
    pub(super) edited: BTreeMap<Uuid, jiff::Timestamp>,
    pub(super) saved: Saved,
    /// A lot of changes is being applied: saving and drawing wait until all of them went through.
    pub(super) applying: bool,
}

/// How the engine talks to the rest of the app.
pub struct Links {
    pub events: broadcast::Sender<EngineEvent>,
    pub activity: Activity,
    pub inputs: Sender<Input>,
    pub plugins: PluginKeys,
}

impl Engine {
    pub fn new(
        store: Store,
        config: Config,
        renderer: Renderer,
        links: Links,
        context: actions::Context,
    ) -> Self {
        let Links {
            events,
            activity,
            inputs,
            plugins,
        } = links;
        let navigation = store.load_navigation();
        let key_widgets = KeyWidgets::with_counters(store.load_counters());
        let focus = config.devices.first().map(|d| d.id).unwrap_or_default();
        let mut config = config;
        let exists: HashSet<Uuid> = config.profiles.iter().map(|p| p.id).collect();
        config.local_profiles.retain(|id| exists.contains(id));
        let saved = Saved::of(&config);
        Self {
            store,
            config,
            navigation,
            renderer,
            docks: Docks::default(),
            focus,
            events,
            paused: false,
            activity,
            inputs,
            context,
            history: History::default(),
            second_states: HashSet::new(),
            changed: false,
            last_prune: None,
            screensaver_drawn: None,
            screensaver_uploads: Arc::new(AtomicU64::new(0)),
            front_app: None,
            live: Live::default(),
            key_widgets,
            monitor: Monitor::default(),
            results: Results::default(),
            plugin_keys: plugins,
            obs: BTreeMap::new(),
            obs_wants: BTreeMap::new(),
            hass: BTreeMap::new(),
            hass_wants: BTreeMap::new(),
            edited: BTreeMap::new(),
            saved,
            applying: false,
        }
    }

    /// Serves dock events and commands until every sender is gone. Each dock gets its page as it
    /// connects.
    pub fn run(mut self, inputs: Receiver<Input>) {
        self.tell_plugins_of_docks();
        self.sync_integrations();
        self.prune_assets();
        self.update_sampling();
        self.publish();

        loop {
            // Waits for the next input, or until a held or pending press, or a change of the
            // screen, is due.
            let due = self
                .gestures_deadline()
                .into_iter()
                .chain(self.screen_deadline())
                .chain(self.live_deadline())
                .chain(self.result_deadline())
                .chain(self.plugin_save_deadline())
                .min();
            let input = match due {
                Some(due) => {
                    match inputs.recv_timeout(due.saturating_duration_since(Instant::now())) {
                        Ok(input) => Some(input),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                None => match inputs.recv() {
                    Ok(input) => Some(input),
                    Err(_) => break,
                },
            };
            match input {
                Some(Input::Dock(event)) => self.on_dock(event),
                Some(Input::Command(command)) => self.on_command(command),
                Some(Input::Navigate { page, step }) => self.navigate_to(page, step),
                Some(Input::Locked(locked)) => self.on_lock(locked),
                Some(Input::FrontApp(app)) => self.on_front_app(app),
                Some(Input::Obs(server, report)) => self.on_obs(server, report),
                Some(Input::Hass(server, report)) => self.on_hass(server, report),
                Some(Input::HassRemote(data)) => self.on_hass_remote(&data),
                Some(Input::KeyResult { slot, ok }) => self.on_key_result(slot, ok),
                Some(Input::Plugin(input)) => self.on_plugin(input),
                None => {}
            }
            let now = Instant::now();
            self.tick_gestures(now);
            self.tick_screen(now);
            self.tick_live();
            self.tick_results(now);
            self.save_plugin_settings(now);
            if self.changed {
                self.publish();
            }
        }
    }

    fn on_command(&mut self, command: Command) {
        // Someone working on the keys wants to see them on the dock.
        if command.changes_keys() {
            self.activity.touch();
            self.wake_from_idle();
        }
        match command {
            Command::Snapshot(reply) => {
                let _ = reply.send(self.snapshot());
            }
            Command::SetKey {
                page,
                index,
                key,
                reply,
            } => {
                let result =
                    self.edit(Target::Key { page, index }, |e| e.set_key(page, index, key));
                self.respond(reply, result);
            }
            // Only what comes from outside is held to what the settings offer: sync brings what
            // other computers saved, and Home Assistant any brightness.
            Command::SetDevice {
                device,
                settings,
                reply,
            } => {
                let result = self.checked_device_settings(device, settings);
                self.respond(reply, result);
            }
            Command::FocusDevice { device, reply } => {
                let result = self.focus_device(device);
                self.respond(reply, result);
            }
            Command::SetDeviceModel {
                device,
                model,
                reply,
            } => {
                let result = self.set_device_model(device, &model);
                self.respond(reply, result);
            }
            Command::DismissModelNotice { device, reply } => {
                self.dismiss_model_notice(device);
                self.respond(reply, Ok(()));
            }
            Command::TryDial {
                page,
                index,
                input,
                reply,
            } => {
                let result = self.try_dial(page, index, input);
                self.respond(reply, result);
            }
            Command::RenameDevice {
                device,
                name,
                reply,
            } => {
                let result = self.rename_device(device, name);
                self.respond(reply, result);
            }
            Command::ForgetDevice { device, reply } => {
                let result = self.forget_device(device);
                self.respond(reply, result);
            }
            Command::TransferPlan {
                profile,
                device,
                reply,
            } => {
                let _ = reply.send(self.transfer_plan(profile, device));
            }
            Command::SetPreferences { preferences, reply } => {
                let result = rules::check_preferences(
                    &preferences,
                    &self.config.preferences,
                    &self.store.assets,
                )
                .map_err(CommandError::from)
                .and_then(|()| self.set_preferences(preferences));
                self.respond(reply, result);
            }
            Command::TryScreensaver { on, reply } => {
                self.try_screensaver(on);
                self.respond(reply, ());
            }
            Command::KeyImage { page, index, reply } => {
                let _ = reply.send(self.key_image(page, index));
            }
            Command::Preview {
                page,
                index,
                appearance,
                reply,
            } => {
                let page = page.unwrap_or_else(|| self.current_page_id(self.focused()));
                let vars = self.page_vars(page);
                let mut design = appearance::resolve(
                    &appearance,
                    &self.feeds(),
                    &vars,
                    self.key_widgets.key_now((page, index), Instant::now()),
                );
                if let Some(key) = self
                    .config
                    .page_owner(page)
                    .and_then(|p| p.page(page))
                    .and_then(|p| p.keys.get(&index))
                {
                    self.with_plugin(key, &mut design);
                }
                let device = self.config.device_of_page(page).unwrap_or(self.focused());
                let _ = reply.send(self.draw_for(device, index, &design));
            }
            Command::Fonts(reply) => {
                let _ = reply.send(self.renderer.font_families());
            }
            Command::SetPaused { paused, reply } => {
                self.set_paused(paused);
                self.respond(reply, ());
            }
            Command::SetProfile { id, reply } => {
                let result = self.set_profile(id);
                self.respond(reply, result);
            }
            Command::CreatePage {
                name,
                position,
                reply,
            } => {
                let result = self.edit(Target::Other, |e| {
                    e.create_page(NewPage::default(), name, position)
                });
                self.respond(reply, result);
            }
            Command::UpdatePage { id, changes, reply } => {
                let result = self.edit(Target::Page(id), |e| e.update_page(id, changes));
                self.respond(reply, result);
            }
            Command::DuplicatePage { id, reply } => {
                let result = self.edit(Target::Other, |e| e.duplicate_page(id, None));
                self.respond(reply, result);
            }
            Command::DeletePage { id, reply } => {
                let result = self.edit(Target::Other, |e| e.delete_page(id));
                self.respond(reply, result);
            }
            Command::SetHomePage { id, reply } => {
                let result = self.edit(Target::Other, |e| e.set_home_page(id));
                self.respond(reply, result);
            }
            Command::ShowPage { id, reply } => {
                let result = self.show_page(id);
                self.respond(reply, result);
            }
            Command::DressKey {
                slot,
                appearance,
                before,
                after,
                reply,
            } => {
                let result =
                    self.dress_key(slot, appearance, (*before).as_ref(), (*after).as_ref());
                self.respond(reply, result);
            }
            Command::EditPage { id, reply } => {
                self.edit_page(id);
                self.respond(reply, Ok(()));
            }
            Command::MoveKey { from, to, reply } => {
                let result = self.edit(Target::Other, |e| e.move_key(from, to));
                self.respond(reply, result);
            }
            Command::CopyKey { from, to, reply } => {
                let result = self.edit(Target::Other, |e| e.copy_key(from, to));
                self.respond(reply, result);
            }
            Command::DuplicateKey {
                from,
                new_page,
                reply,
            } => {
                let result = self.edit(Target::Other, |e| e.duplicate_key(from, new_page));
                self.respond(reply, result);
            }
            Command::PressKey {
                page,
                index,
                gesture,
                reply,
            } => {
                let result = self.press_key(page, index, gesture);
                self.respond(reply, result);
            }
            Command::Undo(reply) => {
                let result = self.undo();
                self.respond(reply, result);
            }
            Command::Redo(reply) => {
                let result = self.redo();
                self.respond(reply, result);
            }
            Command::CreateProfile {
                device,
                name,
                reply,
            } => {
                let new = NewProfile {
                    device,
                    ..NewProfile::default()
                };
                let result = self.edit(Target::Other, |e| e.create_profile(new, name));
                self.respond(reply, result);
            }
            Command::RenameProfile { id, name, reply } => {
                let result = self.edit(Target::Other, |e| e.rename_profile(id, name));
                self.respond(reply, result);
            }
            Command::DuplicateProfile { id, reply } => {
                let result = self.edit(Target::Other, |e| e.duplicate_profile(id, None));
                self.respond(reply, result);
            }
            Command::DeleteProfile { id, reply } => {
                let result = self.edit(Target::Other, |e| e.delete_profile(id));
                self.respond(reply, result);
            }
            Command::MoveProfile { id, index, reply } => {
                let result = self.edit(Target::Other, |e| e.move_profile(id, index));
                self.respond(reply, result);
            }
            Command::LinkApp {
                profile,
                app,
                reply,
            } => {
                let result = self.edit(Target::Other, |e| e.link_app(profile, app));
                self.respond(reply, result);
            }
            Command::UnlinkApp {
                profile,
                app,
                reply,
            } => {
                let result = self.edit(Target::Other, |e| e.unlink_app(profile, app));
                self.respond(reply, result);
            }
            Command::SaveIntegration { integration, reply } => {
                let result = self.save_integration(integration);
                self.respond(reply, result);
            }
            Command::DeleteIntegration { id, reply } => {
                let result = self.delete_integration(id);
                self.respond(reply, result);
            }
            Command::Flush(reply) => {
                self.flush_plugin_settings();
                let _ = reply.send(());
            }
            Command::SyncExport(reply) => {
                let _ = reply.send(self.sync_export());
            }
            Command::ApplySync { changes, reply } => {
                let result = self.apply_sync(changes);
                self.respond(reply, result);
            }
            Command::PinProfile { id, pinned, reply } => {
                let result = self.pin_profile(id, pinned);
                self.respond(reply, result);
            }
            Command::SetProfileLocal { id, local, reply } => {
                let result = self.set_profile_local(id, local);
                self.respond(reply, result);
            }
            Command::PluginsInstalled { plugins, reply } => {
                let result = self.plugins_installed(plugins);
                self.respond(reply, result);
            }
            Command::PluginUninstalled { id, reply } => {
                let result = self.plugin_uninstalled(id);
                self.respond(reply, result);
            }
            Command::Config(reply) => {
                let _ = reply.send(Box::new(self.config.clone()));
            }
            Command::Apply { changes, reply } => {
                let result = self.apply(changes);
                self.respond(reply, result);
            }
            Command::SetPluginSettings {
                placement,
                settings,
                reply,
            } => {
                let result = self.set_plugin_settings(placement, settings);
                self.respond(reply, result);
            }
            Command::SetGlobalPluginSettings {
                plugin,
                settings,
                reply,
            } => {
                let result = self.set_global_plugin_settings(plugin, settings);
                self.respond(reply, result);
            }
        }
    }

    fn profile_summaries(&self, device: Uuid) -> Vec<ProfileSummary> {
        self.config
            .profiles_of(device)
            .map(|p| ProfileSummary {
                id: p.id,
                name: p.name.clone(),
                apps: p.apps.clone(),
                local: self.config.local_profiles.contains(&p.id),
            })
            .collect()
    }

    fn snapshot(&self) -> Snapshot {
        let focused = self.focused();
        let profile = self.config.active_profile_of(focused);
        let path = profile.map(|p| self.navigation.path(p)).unwrap_or_default();
        let session = self.docks.get(focused);
        Snapshot {
            connected: session.is_some(),
            device: session.map(|s| s.info.clone()),
            device_id: focused,
            devices: self
                .config
                .devices
                .iter()
                .map(|known| {
                    let session = self.docks.get(known.id);
                    DeviceSummary {
                        id: known.id,
                        model: known.model.clone(),
                        name: self.device_name(known.id),
                        custom_name: known.name.clone(),
                        serial: known.serial.clone(),
                        connected: session.is_some(),
                        info: session.map(|s| s.info.clone()),
                        settings: known.settings.clone(),
                        active_profile: self
                            .config
                            .active_profile_of(known.id)
                            .map(|p| p.id)
                            .unwrap_or_default(),
                        page: self.current_page_id(known.id),
                        profiles: self.profile_summaries(known.id),
                        automatic_profile: self.automatic_profile(known.id),
                        pinned_profile: self.config.pinned_profiles.get(&known.id).copied(),
                        screen: session.map_or(ScreenMode::Keys, |s| s.screen.mode()),
                        model_notice: self.docks.notices.get(&known.id).cloned(),
                    }
                })
                .collect(),
            revision: self.config.revision,
            settings: self.settings_of(focused),
            preferences: self.config.preferences.clone(),
            screen: session.map_or(ScreenMode::Keys, |s| s.screen.mode()),
            paused: self.paused,
            profiles: self.profile_summaries(focused),
            active_profile: profile.map(|p| p.id).unwrap_or_default(),
            home_page: profile.map(|p| p.home_page).unwrap_or_default(),
            pages: profile.map(|p| p.pages.clone()).unwrap_or_default(),
            path,
            second_states: self
                .second_states
                .iter()
                .map(|&(page, index)| KeySlot { page, index })
                .collect(),
            unsupported: profile
                .into_iter()
                .flat_map(|p| &p.pages)
                .flat_map(|page| {
                    page.keys
                        .iter()
                        .filter(|(index, key)| !self.runs_here(page.id, **index, key))
                        .map(|(&index, _)| KeySlot {
                            page: page.id,
                            index,
                        })
                })
                .collect(),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            front_app: self.front_app.clone(),
            automatic_profile: self.automatic_profile(focused),
            integrations: self.config.integrations.clone(),
            obs: self
                .obs
                .iter()
                .map(|(id, r)| (*id, r.info.clone()))
                .collect(),
            hass: self
                .hass
                .iter()
                .map(|(id, r)| (*id, r.info.clone()))
                .collect(),
            language: crate::i18n::current(),
        }
    }

    pub(super) fn set_key(
        &mut self,
        page: Uuid,
        index: u8,
        key: Option<Key>,
    ) -> Result<(), CommandError> {
        let device = self
            .config
            .device_of_page(page)
            .ok_or(CommandError::UnknownPage(page))?;
        self.check_index(device, index)?;
        let mut key = key;
        if let Some(key) = &mut key {
            if let Some(model) = self.model_of(device) {
                check_control(model, index, key)?;
            }
            check_key(
                &self.config,
                self.owner(page)?,
                page,
                key,
                &self.store.assets,
            )?;
            self.keep_plugin_settings(key);
            let here: Vec<Uuid> = self
                .owner(page)?
                .page(page)
                .and_then(|p| p.keys.get(&index))
                .map(|k| plugin_action(k).map(|(_, id, _)| id).into_iter().collect())
                .unwrap_or_default();
            let elsewhere: Vec<Uuid> = self
                .used_plugin_ids()
                .into_iter()
                .filter(|id| !here.contains(id))
                .collect();
            if plugin_action(key).is_some_and(|(_, id, _)| elsewhere.contains(&id)) {
                Self::renew_plugin_ids(std::iter::once(&mut *key));
            }
        }
        let target = self
            .owner_mut(page)?
            .page_mut(page)
            .ok_or(CommandError::UnknownPage(page))?;
        match key {
            Some(key) => target.keys.insert(index, key),
            None => target.keys.remove(&index),
        };
        self.save()?;

        if !self.applying
            && let Some(session) = self.docks.get(device)
            && session.screen.showing_keys()
            && session.model.image_size(index).is_some()
            && self.current_page_id(device) == page
        {
            let design = self
                .design_for(device, index)
                .unwrap_or_else(|| KeyDesign::solid(Color::BLACK));
            let png = self.draw_for(device, index, &design)?;
            if let Some(session) = self.docks.get(device) {
                session.dock.set_keys(BTreeMap::from([(index, png)]));
            }
        }
        Ok(())
    }

    /// Only what comes from outside is held to what the settings offer: sync brings what other
    /// computers saved, and Home Assistant any brightness.
    fn checked_device_settings(
        &mut self,
        device: Uuid,
        settings: DeviceSettings,
    ) -> Result<(), CommandError> {
        let model = self
            .model_of(device)
            .ok_or(CommandError::UnknownDevice(device))?;
        rules::check_device(&settings, &self.settings_of(device), &model.sleep_minutes)?;
        self.set_device(device, settings)
    }

    pub(super) fn set_device(
        &mut self,
        device: Uuid,
        settings: DeviceSettings,
    ) -> Result<(), CommandError> {
        let settings = DeviceSettings {
            brightness: settings.brightness.min(100),
            ..settings
        };
        let known = self
            .config
            .device_mut(device)
            .ok_or(CommandError::UnknownDevice(device))?;
        if known.settings == settings {
            return Ok(());
        }
        known.settings = settings.clone();
        if let Some(session) = self.docks.get(device) {
            if !self.paused && session.screen.showing_keys() {
                session.dock.set_brightness(settings.brightness);
            }
            session.dock.set_sleep_minutes(settings.sleep_minutes);
        }
        self.save()
    }

    /// Pausing darkens the screen instead of clearing it, so resuming is instant.
    fn set_paused(&mut self, paused: bool) {
        if paused == self.paused {
            return;
        }
        self.paused = paused;
        info!("dock paused: {paused}");
        for device in self.docks.ids() {
            let reset = self
                .docks
                .get_mut(device)
                .and_then(|session| session.screen.reset());
            if paused && let Some(change) = reset {
                self.apply_screen(device, change);
            }
            let brightness = self.settings_of(device).brightness;
            if let Some(session) = self.docks.get(device) {
                session
                    .dock
                    .set_brightness(if paused { 0 } else { brightness });
            }
        }
        self.changed = true;
    }

    /// Each profile keeps its own path, so coming back to one shows where it was left.
    /// The profile goes on its own dock.
    pub(super) fn set_profile(&mut self, id: Uuid) -> Result<(), CommandError> {
        let device = self
            .config
            .profile(id)
            .ok_or(CommandError::UnknownProfile(id))?
            .device;
        if !self.config.is_active(id) {
            self.config.active_profiles.insert(device, id);
            self.save()?;
            self.show_current_page(device);
        }
        Ok(())
    }

    fn key_image(&mut self, page: Uuid, index: u8) -> Result<Vec<u8>, CommandError> {
        let device = self
            .config
            .device_of_page(page)
            .ok_or(CommandError::UnknownPage(page))?;
        let design = self
            .owner(page)?
            .page(page)
            .ok_or(CommandError::UnknownPage(page))?
            .keys
            .get(&index)
            .map(|key| self.design_of(page, index, key))
            .unwrap_or_else(|| KeyDesign::solid(Color::BLACK));
        self.draw_for(device, index, &design)
    }

    pub(super) fn save(&mut self) -> Result<(), CommandError> {
        if self.applying {
            self.changed = true;
            return Ok(());
        }
        self.note_profiles();
        self.store.save(&mut self.config)?;
        self.note_edits();
        self.changed = true;
        self.prune_assets();
        self.update_sampling();
        Ok(())
    }

    fn prune_assets(&mut self) {
        if self
            .last_prune
            .is_some_and(|at| at.elapsed() < PRUNE_INTERVAL)
        {
            return;
        }
        self.last_prune = Some(Instant::now());
        match self
            .store
            .assets
            .prune(&self.assets_in_use(), ORPHAN_MIN_AGE)
        {
            Ok(0) => {}
            Ok(removed) => info!("{removed} unused images deleted"),
            Err(err) => warn!("could not delete unused images: {err}"),
        }
    }

    /// Images and sounds of the configuration and of every version undo can bring back.
    fn assets_in_use(&self) -> HashSet<&str> {
        let mut used = assets_in(&self.config.profiles);
        for version in self.history.versions() {
            used.extend(assets_in(version));
        }
        if let ScreensaverImage::Custom { asset, source, .. } =
            &self.config.preferences.screensaver.image
        {
            used.insert(asset);
            used.extend(source.as_deref());
        }
        used
    }

    /// The profile the focused dock shows, which the editor works on.
    pub(super) fn focused_profile(&self) -> Result<&Profile, CommandError> {
        self.config
            .active_profile_of(self.focused())
            .ok_or(CommandError::NoActiveProfile)
    }

    pub(super) fn focused_profile_mut(&mut self) -> Result<&mut Profile, CommandError> {
        let focused = self.focused();
        self.config
            .active_profile_of_mut(focused)
            .ok_or(CommandError::NoActiveProfile)
    }

    /// The profile of a page, active or not.
    pub(super) fn owner(&self, page: Uuid) -> Result<&Profile, CommandError> {
        self.config
            .page_owner(page)
            .ok_or(CommandError::UnknownPage(page))
    }

    pub(super) fn owner_mut(&mut self, page: Uuid) -> Result<&mut Profile, CommandError> {
        self.config
            .page_owner_mut(page)
            .ok_or(CommandError::UnknownPage(page))
    }

    pub(super) fn current_page(&self, device: Uuid) -> Option<&Page> {
        let profile = self.config.active_profile_of(device)?;
        profile.page(self.navigation.current(profile))
    }

    /// Moves a dock along the path of its profile and shows the result.
    pub(super) fn navigate(
        &mut self,
        device: Uuid,
        step: impl FnOnce(&mut Navigation, &Profile) -> bool,
    ) {
        let Some(profile) = self.config.active_profile_of(device) else {
            return;
        };
        if step(&mut self.navigation, profile) {
            self.save_navigation();
            self.show_current_page(device);
        }
    }

    pub(super) fn save_navigation(&self) {
        if self.applying {
            return;
        }
        if let Err(err) = self.store.save_navigation(&self.navigation) {
            warn!("could not save where the dock is: {err}");
        }
    }

    pub(super) fn show_current_page(&mut self, device: Uuid) {
        if let Some(session) = self.docks.get_mut(device) {
            session.gestures.cancel();
        }
        self.changed = true;
        if self.applying {
            return;
        }
        // The screensaver owns the screen; the page goes up when it ends.
        let Some(session) = self.docks.get(device) else {
            return;
        };
        if !session.screen.showing_keys() {
            return;
        }
        let model = session.model;
        let mut images = BTreeMap::new();
        for index in model.indexes() {
            let Some(design) = self.design_for(device, index) else {
                continue;
            };
            match self.draw(model, index, &design) {
                Ok(png) => {
                    images.insert(index, png);
                }
                Err(err) => warn!("key {index} could not be drawn: {err}"),
            }
        }
        if let Some(session) = self.docks.get(device) {
            session.dock.replace_page(images);
        }
    }

    pub(super) fn show_all_pages(&mut self) {
        self.changed = true;
        for device in self.docks.ids() {
            self.show_current_page(device);
        }
    }

    pub(super) fn on_key(&mut self, device: Uuid, index: u8, pressed: bool) {
        self.plugin_key(device, index, pressed);
        let page = self.current_page_id(device);
        let turn = self.key_widgets.turn((page, index));
        let reacts = self
            .key(device, index)
            .filter(|key| key.second_state.is_none())
            .map(|key| Reacts {
                double: !key.double_press.is_empty(),
                long: !key.long_press.is_empty()
                    || key.appearance.widget_at(turn).is_some_and(starts_over),
            })
            .unwrap_or_default();
        let now = Instant::now();
        let Some(session) = self.docks.get_mut(device) else {
            return;
        };
        let fired = if pressed {
            session.gestures.down(index, reacts, now)
        } else {
            session.gestures.up(index, now)
        };
        self.fire(device, fired);
    }

    fn gestures_deadline(&self) -> Option<Instant> {
        self.docks
            .sessions
            .values()
            .filter_map(|s| s.gestures.deadline())
            .min()
    }

    fn tick_gestures(&mut self, now: Instant) {
        for device in self.docks.ids() {
            let fired = match self.docks.get_mut(device) {
                Some(session) => session.gestures.tick(now),
                None => continue,
            };
            self.fire(device, fired);
        }
    }

    fn fire(&mut self, device: Uuid, fired: Vec<(u8, Gesture)>) {
        let page = self.current_page_id(device);
        for (index, gesture) in fired {
            self.perform(page, index, gesture);
        }
    }

    /// Does what a gesture on a key does, and moves a key of two states to its other one. A page
    /// button that does nothing of its own when pressed moves the dock a page.
    pub(super) fn perform(&mut self, page: Uuid, index: u8, gesture: Gesture) {
        if gesture == Gesture::Press
            && let Some(device) = self.config.device_of_page(page)
            && let Some(step) = self.model_of(device).and_then(|m| m.page_step(index))
            && self
                .config
                .page_owner(page)
                .and_then(|profile| profile.page(page))
                .and_then(|p| p.keys.get(&index))
                .is_none_or(|key| key.actions.is_empty())
        {
            self.step_page(device, isize::from(step));
            return;
        }
        let Some(key) = self
            .config
            .page_owner(page)
            .and_then(|profile| profile.page(page))
            .and_then(|p| p.keys.get(&index))
        else {
            return;
        };
        let second = key
            .second_state
            .as_ref()
            .filter(|_| self.second_states.contains(&(page, index)));
        let list = match gesture {
            Gesture::Press => second.map_or(&key.actions, |state| &state.actions),
            Gesture::DoublePress => &key.double_press,
            Gesture::LongPress => &key.long_press,
        }
        .clone();
        let toggles =
            gesture == Gesture::Press && key.second_state.is_some() && followed(key).is_none();
        let appearance = self.appearance_now(page, index, key);
        let rotates = gesture == Gesture::Press && appearance.rotates();
        let widget = appearance
            .widget_at(self.key_widgets.turn((page, index)))
            .cloned();
        self.run_actions(list, KeySlot { page, index });
        if rotates {
            self.next_widget(page, index);
        } else if let Some(widget) = widget {
            self.press_widget(page, index, &widget, gesture);
        }
        if toggles {
            if !self.second_states.remove(&(page, index)) {
                self.second_states.insert((page, index));
            }
            self.changed = true;
            self.redraw_on_dock(page, index);
        }
    }

    fn key(&self, device: Uuid, index: u8) -> Option<&Key> {
        self.current_page(device)?.keys.get(&index)
    }

    /// What a press does to the widget of its key: timers, stopwatches and counters answer to it.
    fn press_widget(&mut self, page: Uuid, index: u8, widget: &Widget, gesture: Gesture) {
        let slot = (page, index);
        let now = Instant::now();
        let widgets = &mut self.key_widgets;
        let changed = match (widget, gesture) {
            (Widget::Timer { seconds, .. }, Gesture::Press) => {
                widgets.press(slot, Duration::from_secs(u64::from((*seconds).max(1))), now);
                true
            }
            (Widget::Stopwatch { .. }, Gesture::Press) => {
                widgets.press_stopwatch(slot, now);
                true
            }
            (Widget::Counter { step, .. }, Gesture::Press) => {
                let changed = widgets.count(slot, *step);
                self.save_counters(changed);
                changed
            }
            (Widget::Phrases { .. }, Gesture::Press) => {
                widgets.press_phrases(slot);
                true
            }
            (Widget::Timer { .. }, Gesture::LongPress) => {
                widgets.reset(slot);
                true
            }
            (Widget::Stopwatch { .. }, Gesture::LongPress) => {
                widgets.reset_stopwatch(slot);
                true
            }
            (Widget::Counter { .. }, Gesture::LongPress) => {
                let changed = widgets.reset_counter(slot);
                self.save_counters(changed);
                changed
            }
            _ => false,
        };
        if changed {
            self.emit(EngineEvent::KeyImage { page, index });
            self.redraw_on_dock(page, index);
        }
    }

    fn next_widget(&mut self, page: Uuid, index: u8) {
        self.key_widgets.next_turn((page, index));
        self.emit(EngineEvent::KeyImage { page, index });
        self.redraw_on_dock(page, index);
        // A camera is only watched while it shows.
        self.tell_hass();
    }

    fn save_counters(&self, changed: bool) {
        if changed && let Err(err) = self.store.save_counters(self.key_widgets.counters()) {
            warn!("could not save the counters: {err}");
        }
    }

    /// Draws a key again if its dock shows it now.
    pub(super) fn redraw_on_dock(&mut self, page: Uuid, index: u8) {
        let Some(device) = self.config.device_of_page(page) else {
            return;
        };
        if self.paused || self.current_page_id(device) != page {
            return;
        }
        self.redraw_indexes(device, vec![index]);
    }

    /// Draws keys of the page a dock shows again, in one update.
    pub(super) fn redraw_indexes(&mut self, device: Uuid, indexes: Vec<u8>) {
        let Some(session) = self.docks.get(device) else {
            return;
        };
        if indexes.is_empty() || !session.screen.showing_keys() {
            return;
        }
        let model = session.model;
        let mut images = BTreeMap::new();
        for index in indexes {
            let Some(design) = self.design_for(device, index) else {
                continue;
            };
            match self.draw(model, index, &design) {
                Ok(png) => {
                    images.insert(index, png);
                }
                Err(err) => warn!("key {index} could not be drawn: {err}"),
            }
        }
        if !images.is_empty()
            && let Some(session) = self.docks.get(device)
        {
            session.dock.set_keys(images);
        }
    }

    /// How the key on `index` looks on the dock now, if the control has a screen.
    pub(super) fn design_for(&self, device: Uuid, index: u8) -> Option<KeyDesign> {
        self.model_of(device)?.image_size(index)?;
        let key = self.key(device, index)?;
        Some(self.design_of(self.current_page_id(device), index, key))
    }

    /// How a key of `page` looks now: in its current state, with the page's values in its text.
    fn design_of(&self, page: Uuid, index: u8, key: &Key) -> KeyDesign {
        let appearance = key
            .second_state
            .as_ref()
            .filter(|_| self.second_states.contains(&(page, index)))
            .map_or(&key.appearance, |state| &state.appearance);
        let mut design = appearance::resolve(
            appearance,
            &self.feeds(),
            &self.page_vars(page),
            self.key_widgets.key_now((page, index), Instant::now()),
        );
        self.with_plugin(key, &mut design);
        if let Some(ok) = self.result_of(page, index) {
            design.layers.push(Layer::Status { ok });
        }
        if !self.runs_here(page, index, key) {
            design.layers.push(Layer::Unsupported);
        }
        design
    }

    /// A plugin key shows the plugin's image instead of the user's, and its title on top. On a
    /// Stream Deck plugin's key what the user set wins, as there: their image over the plugin's,
    /// and their text as the title, unless the action keeps its title to itself.
    fn with_plugin(&self, key: &Key, design: &mut KeyDesign) {
        let Some((image, title)) = self.plugin_layers(key) else {
            return;
        };
        let stream_deck = self.stream_deck_key(key);
        let pictured = design
            .layers
            .iter()
            .any(|layer| matches!(layer, Layer::Image { .. }));
        if let Some(image) = image.filter(|_| !(stream_deck && pictured)) {
            design
                .layers
                .retain(|layer| !matches!(layer, Layer::Image { .. }));
            design.layers.insert(0, image);
        }
        let titled = design.layers.iter().any(
            |layer| matches!(layer, Layer::Text { content, .. } if !content.trim().is_empty()),
        );
        if !(titled && stream_deck && self.user_title_enabled(key)) {
            design.layers.extend(title);
        }
    }

    fn feeds(&self) -> Feeds<'_> {
        Feeds {
            monitor: &self.monitor,
            hass: &self.hass,
            assets: &self.store.assets,
        }
    }

    fn page_vars(&self, page: Uuid) -> PageVars {
        let Some(profile) = self
            .config
            .page_owner(page)
            .or_else(|| self.focused_profile().ok())
        else {
            return PageVars::default();
        };
        let at = profile.pages.iter().position(|p| p.id == page);
        PageVars {
            name: at
                .map(|i| profile.pages[i].name.clone())
                .unwrap_or_default(),
            number: at.map_or(0, |i| i + 1),
            count: profile.pages.len(),
        }
    }

    pub(super) fn current_page_id(&self, device: Uuid) -> Uuid {
        self.current_page(device)
            .map(|page| page.id)
            .unwrap_or_default()
    }

    /// Drops the second states of keys that no longer have two.
    pub(super) fn forget_stale_states(&mut self) {
        let keep: HashSet<(Uuid, u8)> = self
            .second_states
            .iter()
            .copied()
            .filter(|(page, index)| {
                self.config
                    .page_owner(*page)
                    .and_then(|profile| profile.page(*page))
                    .and_then(|p| p.keys.get(index))
                    .is_some_and(|key| key.second_state.is_some())
            })
            .collect();
        self.second_states = keep;
    }

    /// A key drawn at the size of its control on `model`.
    pub(super) fn draw(
        &mut self,
        model: &DeviceModel,
        index: u8,
        design: &KeyDesign,
    ) -> Result<Vec<u8>, CommandError> {
        let size = model
            .image_size(index)
            .ok_or(CommandError::InvalidKey(index))?;
        self.renderer
            .render(design, (size.width, size.height))
            .map(|png| png.as_ref().clone())
            .map_err(|err| CommandError::Render(err.to_string()))
    }

    pub(super) fn draw_for(
        &mut self,
        device: Uuid,
        index: u8,
        design: &KeyDesign,
    ) -> Result<Vec<u8>, CommandError> {
        let model = self
            .model_of(device)
            .ok_or(CommandError::UnknownDevice(device))?;
        self.draw(model, index, design)
    }

    /// Whether a key of `page` can do what it does on the page's dock.
    pub(super) fn runs_here(&self, page: Uuid, index: u8, key: &Key) -> bool {
        self.config
            .device_of_page(page)
            .and_then(|device| self.model_of(device))
            .is_none_or(|model| self.key_runs_on(key, model, index))
    }

    /// Whether a dock has a control at `index`.
    pub(super) fn check_index(&self, device: Uuid, index: u8) -> Result<(), CommandError> {
        let model = self
            .model_of(device)
            .ok_or(CommandError::UnknownDevice(device))?;
        match model.control(index) {
            Some(_) => Ok(()),
            None => Err(CommandError::InvalidKey(index)),
        }
    }

    /// Sends the new state before the reply, so whoever asked sees the change once it is done.
    fn respond<T>(&mut self, reply: Reply<T>, value: T) {
        if self.changed {
            self.publish();
        }
        let _ = reply.send(value);
    }

    fn publish(&mut self) {
        self.tell_obs();
        self.tell_hass();
        self.follow_servers();
        self.sync_plugins();
        self.changed = false;
        self.emit(EngineEvent::State(Arc::new(self.snapshot())));
    }

    pub(super) fn emit(&self, event: EngineEvent) {
        let _ = self.events.send(event);
    }
}

/// Widgets that start over when their key is held down.
fn starts_over(widget: &Widget) -> bool {
    matches!(
        widget,
        Widget::Timer { .. } | Widget::Stopwatch { .. } | Widget::Counter { .. }
    )
}
