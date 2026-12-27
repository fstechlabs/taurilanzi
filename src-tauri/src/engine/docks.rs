//! The docks connected now: which known dock each connection is, and what each one shows. A
//! dock seen for the first time becomes a known dock with a profile of its own.

use std::collections::BTreeMap;

use serde::Serialize;

use log::{info, warn};
use uuid::Uuid;

use super::gestures::Gestures;
use super::runtime::Engine;
use super::screen::Screen;
use super::snapshot::EngineEvent;
use crate::config::{Config, DeviceSettings, KnownDevice, derived_id, dock_id, starter_profile};
use crate::driver::{ConnectionId, DeviceInfo, DeviceModel, Dock, DockEvent, Event, alike};
use crate::plugins::PluginDock;

/// What new docks start with.
const DEFAULT_SETTINGS: DeviceSettings = DeviceSettings {
    brightness: 70,
    sleep_minutes: 0,
};

/// A connected dock, from the moment it said who it is until it goes.
pub(super) struct Session {
    pub connection: ConnectionId,
    pub model: &'static DeviceModel,
    pub dock: Dock,
    pub info: DeviceInfo,
    /// Whether it shows the keys, the screensaver or nothing.
    pub screen: Screen,
    /// Presses being told apart, which only make sense on the dock they happen on.
    pub gestures: Gestures,
}

#[derive(Default)]
pub(super) struct Docks {
    /// Found, but not yet told who they are, and whether they exist only in the app.
    attached: BTreeMap<ConnectionId, (&'static DeviceModel, Dock, bool)>,
    /// By known dock.
    pub sessions: BTreeMap<Uuid, Session>,
    /// A dock went away since the app started.
    lost: bool,
    /// What the user is told about the model of a dock, until they answer or close it.
    pub notices: BTreeMap<Uuid, ModelNotice>,
}

/// Docks whose USB identity several models share (the D200 and the D200X) cannot say which they
/// are: the user is asked when one connects for the first time, and told when one shows it is
/// another by using a control only that model has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ModelNotice {
    /// Which of these models it is.
    Ask { models: Vec<String> },
    /// It was taken for `from` and is now its model.
    Learned { from: String },
}

impl Docks {
    pub fn get(&self, device: Uuid) -> Option<&Session> {
        self.sessions.get(&device)
    }

    pub fn get_mut(&mut self, device: Uuid) -> Option<&mut Session> {
        self.sessions.get_mut(&device)
    }

    pub fn ids(&self) -> Vec<Uuid> {
        self.sessions.keys().copied().collect()
    }

    fn of_connection(&self, connection: ConnectionId) -> Option<Uuid> {
        self.sessions
            .iter()
            .find(|(_, s)| s.connection == connection)
            .map(|(id, _)| *id)
    }
}

impl Engine {
    pub(super) fn on_dock(&mut self, event: DockEvent) {
        let DockEvent { connection, event } = event;
        match event {
            Event::Attached {
                model,
                dock,
                simulated,
            } => {
                self.docks
                    .attached
                    .insert(connection, (model, dock, simulated));
            }
            Event::Connected(info) => self.connected(connection, info),
            Event::Key { index, pressed } => {
                let Some(device) = self.docks.of_connection(connection) else {
                    return;
                };
                if !self.learn_model(device, index) {
                    return;
                }
                self.activity.touch();
                if self.paused {
                    return;
                }
                if !self.showing_keys(device) {
                    if pressed {
                        self.press_while_away(device);
                    }
                    return;
                }
                self.emit(EngineEvent::Key {
                    device,
                    index,
                    pressed,
                });
                self.on_key(device, index, pressed);
            }
            Event::Dial { index, input } => {
                let Some(device) = self.docks.of_connection(connection) else {
                    return;
                };
                if !self.learn_model(device, index) {
                    return;
                }
                self.activity.touch();
                if self.paused {
                    return;
                }
                if !self.showing_keys(device) {
                    if input == crate::driver::DialInput::Press {
                        self.press_while_away(device);
                    }
                    return;
                }
                let page = self.current_page_id(device);
                self.use_dial(page, index, input);
            }
            Event::Disconnected => {
                self.docks.attached.remove(&connection);
                if let Some(device) = self.docks.of_connection(connection) {
                    let session = self.docks.sessions.remove(&device);
                    self.docks.lost = true;
                    if let Some(session) = session {
                        info!("{} gone, waiting for it to come back", session.model.name);
                    }
                    self.changed = true;
                    self.tell_plugins_of_docks();
                }
            }
        }
    }

    fn connected(&mut self, connection: ConnectionId, info: DeviceInfo) {
        let Some((model, dock, simulated)) = self.docks.attached.remove(&connection) else {
            return;
        };
        info!(
            "{} ready: {} with firmware {}",
            model.name, info.model, info.firmware
        );
        let device = self.known_device(model, &info, simulated);
        let model = self.known_model(device).unwrap_or(model);
        let mut gestures = Gestures::default();
        gestures.set_timing(super::display::timing(&self.config.preferences));
        self.docks.sessions.insert(
            device,
            Session {
                connection,
                model,
                dock,
                info,
                screen: Screen::default(),
                gestures,
            },
        );
        if self.config.device(self.focus).is_none() {
            self.focus = device;
        }
        let settings = self.settings_of(device);
        if let Some(session) = self.docks.get(device) {
            session
                .dock
                .set_brightness(if self.paused { 0 } else { settings.brightness });
            session.dock.set_sleep_minutes(settings.sleep_minutes);
        }
        self.store_screensaver(device);
        self.show_current_page(device);
        self.changed = true;
        self.tell_plugins_of_docks();
    }

    /// The known dock a connected one is: the same unit seen before, the first dock of its model
    /// that no unit took yet, or a new one with a starter profile. A dock that exists only in the
    /// app never takes one a real unit may be.
    fn known_device(
        &mut self,
        model: &'static DeviceModel,
        info: &DeviceInfo,
        simulated: bool,
    ) -> Uuid {
        let connected = self.docks.ids();
        // A dock that exists only in the app is the model it was asked for, never one alike.
        let models: Vec<&str> = if simulated {
            vec![model.id]
        } else {
            alike(model).iter().map(|m| m.id).collect()
        };
        let free =
            |d: &&KnownDevice| models.contains(&d.model.as_str()) && !connected.contains(&d.id);
        let same_unit = self
            .config
            .devices
            .iter()
            .filter(free)
            .find(|d| d.serial.as_deref() == Some(info.serial.as_str()))
            .map(|d| d.id);
        let unclaimed = || {
            if simulated {
                return None;
            }
            self.config
                .devices
                .iter()
                .filter(free)
                .find(|d| d.serial.is_none())
                .map(|d| d.id)
        };
        let id = match same_unit.or_else(unclaimed) {
            Some(id) => id,
            None => {
                let id = if model.stable_serial {
                    dock_id(model.id, &info.serial)
                } else {
                    Uuid::new_v4()
                };
                if self.config.device(id).is_none() {
                    self.config.devices.push(KnownDevice {
                        id,
                        model: model.id.into(),
                        name: String::new(),
                        serial: None,
                        settings: DEFAULT_SETTINGS,
                    });
                }
                id
            }
        };
        let mut save = false;
        if let Some(known) = self.config.device_mut(id)
            && known.serial.is_none()
        {
            known.serial = Some(info.serial.clone());
            save = true;
            if !simulated && models.len() > 1 {
                let models = models.iter().map(|&m| m.to_owned()).collect();
                self.docks.notices.insert(id, ModelNotice::Ask { models });
            }
        }
        save |= self.give_a_profile(id);
        if save && let Err(err) = self.save() {
            warn!("could not save the new dock: {err}");
        }
        id
    }

    /// A dock with no profile gets one to start with. Its ids follow from the dock's, so two
    /// computers that give one to the same dock give the same one. Returns whether it did.
    pub(super) fn give_a_profile(&mut self, device: Uuid) -> bool {
        if self.config.profiles_of(device).next().is_some() {
            return false;
        }
        let Some(model) = self.model_of(device) else {
            return false;
        };
        let profile = derived_id(device, device);
        let ids = (profile, derived_id(profile, device));
        if self.config.id_taken(profile) {
            return false;
        }
        match starter_profile(model, device, ids, &self.store.assets) {
            Ok(profile) => {
                self.config.active_profiles.insert(device, profile.id);
                self.config.profiles.push(profile);
                true
            }
            Err(err) => {
                warn!("could not make a profile for the dock: {err}");
                false
            }
        }
    }

    /// The model a known dock was set to, if this version knows it.
    fn known_model(&self, device: Uuid) -> Option<&'static DeviceModel> {
        crate::driver::model(&self.config.device(device)?.model)
    }

    /// Whether `index` is a control of the dock's model. When it is not, but is one of another
    /// model of the same identity, the dock is that model: it changes, and the user is told.
    fn learn_model(&mut self, device: Uuid, index: u8) -> bool {
        let Some(model) = self.model_of(device) else {
            return false;
        };
        if model.control(index).is_some() {
            return true;
        }
        let Some(other) = alike(model)
            .into_iter()
            .find(|m| m.control(index).is_some())
        else {
            return false;
        };
        info!(
            "{} used control {index}: it is a {}",
            model.name, other.name
        );
        if let Err(err) = self.set_device_model(device, other.id) {
            warn!("could not change the model of the dock: {err}");
            return false;
        }
        self.docks.notices.insert(
            device,
            ModelNotice::Learned {
                from: model.id.to_owned(),
            },
        );
        true
    }

    /// Sets which of the models of its USB identity a dock is. Its keys stay where they are;
    /// those of controls the other model lacks wait in the configuration.
    pub(super) fn set_device_model(
        &mut self,
        device: Uuid,
        model: &str,
    ) -> Result<(), super::CommandError> {
        let current = self
            .model_of(device)
            .ok_or(super::CommandError::UnknownDevice(device))?;
        let Some(next) = alike(current).into_iter().find(|m| m.id == model) else {
            return Err(super::CommandError::Invalid(format!(
                "a {} cannot be a {model}",
                current.name
            )));
        };
        self.docks.notices.remove(&device);
        self.changed = true;
        if next.id == current.id {
            return Ok(());
        }
        if let Some(known) = self.config.device_mut(device) {
            known.model = next.id.to_owned();
        }
        if let Some(session) = self.docks.get_mut(device) {
            session.model = next;
        }
        self.save()?;
        self.show_current_page(device);
        self.tell_plugins_of_docks();
        Ok(())
    }

    pub(super) fn dismiss_model_notice(&mut self, device: Uuid) {
        if self.docks.notices.remove(&device).is_some() {
            self.changed = true;
        }
    }

    pub(super) fn settings_of(&self, device: Uuid) -> DeviceSettings {
        self.config
            .device(device)
            .map(|d| d.settings.clone())
            .unwrap_or(DEFAULT_SETTINGS)
    }

    /// The model of a known dock, if this version of the app knows it.
    pub(super) fn model_of(&self, device: Uuid) -> Option<&'static DeviceModel> {
        if let Some(session) = self.docks.get(device) {
            return Some(session.model);
        }
        crate::driver::model(&self.config.device(device)?.model)
    }

    pub(super) fn showing_keys(&self, device: Uuid) -> bool {
        self.docks
            .get(device)
            .is_none_or(|session| session.screen.showing_keys())
    }

    /// The dock the editor shows, which commands without one are about.
    pub(super) fn focused(&self) -> Uuid {
        self.focus
    }

    pub(super) fn focus_device(&mut self, device: Uuid) -> Result<(), super::CommandError> {
        if self.config.device(device).is_none() {
            return Err(super::CommandError::UnknownDevice(device));
        }
        if self.focus != device {
            self.focus = device;
            self.changed = true;
        }
        Ok(())
    }

    pub(super) fn device_name(&self, device: Uuid) -> String {
        name_of(&self.config, device)
    }

    /// Stream Deck plugins hear of the docks that came or went. Until a dock connects, or one
    /// goes, they take the focused one for connected, as when the app knew a single dock.
    pub(super) fn tell_plugins_of_docks(&self) {
        let Some(host) = self.plugin_keys.host() else {
            return;
        };
        let mut connected: std::collections::BTreeSet<String> =
            self.docks.ids().iter().map(Uuid::to_string).collect();
        if connected.is_empty() && !self.docks.lost {
            connected.insert(self.focused().to_string());
        }
        host.set_docks(plugin_docks(&self.config), connected);
    }
}

/// How the app names a dock: the user's name, or its model's, with its serial number when there
/// are two alike.
pub(super) fn name_of(config: &Config, device: Uuid) -> String {
    let Some(known) = config.device(device) else {
        return String::new();
    };
    if !known.name.trim().is_empty() {
        return known.name.clone();
    }
    let model = crate::driver::model(&known.model).map_or(known.model.as_str(), |m| m.name);
    let alike = config
        .devices
        .iter()
        .filter(|d| d.model == known.model && d.name.trim().is_empty())
        .count();
    match &known.serial {
        Some(serial) if alike > 1 => format!("{model} ({})", serial.trim()),
        _ => model.to_owned(),
    }
}

/// Every known dock of a model this version knows, as Stream Deck plugins are told of them.
pub(super) fn plugin_docks(config: &Config) -> Vec<PluginDock> {
    config
        .devices
        .iter()
        .filter_map(|known| {
            let model = crate::driver::model(&known.model)?;
            Some(PluginDock {
                id: known.id.to_string(),
                name: name_of(config, known.id),
                columns: model.columns,
                rows: model.key_rows(),
                kind: model.plugins.elgato_type,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{FIRST_DOCK, first_device};

    fn config(devices: Vec<KnownDevice>) -> Config {
        Config {
            schema: crate::config::SCHEMA_VERSION,
            revision: 0,
            devices,
            preferences: Default::default(),
            active_profiles: Default::default(),
            profiles: Vec::new(),
            plugin_settings: Default::default(),
            integrations: Vec::new(),
            local_profiles: Default::default(),
            pinned_profiles: Default::default(),
            resting_profiles: Default::default(),
            plugins: Default::default(),
            declined_plugins: Default::default(),
        }
    }

    #[test]
    fn docks_alike_are_told_apart_by_their_serial() {
        let first = first_device(DEFAULT_SETTINGS);
        let mut config = config(vec![first.clone()]);
        assert_eq!(
            name_of(&config, FIRST_DOCK),
            "Ulanzi D200",
            "alone, its model"
        );
        let other = Uuid::new_v4();
        config.devices.push(KnownDevice {
            id: other,
            serial: Some("SN-TEST-42".into()),
            ..first
        });
        assert_eq!(name_of(&config, other), "Ulanzi D200 (SN-TEST-42)");
        assert_eq!(name_of(&config, FIRST_DOCK), "Ulanzi D200", "no serial yet");
        config.devices[0].name = "Mesa".into();
        assert_eq!(name_of(&config, FIRST_DOCK), "Mesa");
        assert_eq!(
            name_of(&config, other),
            "Ulanzi D200",
            "the other one is alone now"
        );
    }

    mod plugged {
        use crate::config::{FIRST_DOCK, derived_id, dock_id};
        use crate::engine::test_engine::{engine, known_d200, profile};
        use uuid::Uuid;

        #[test]
        fn the_first_d200_takes_the_first_dock_and_keeps_it_by_its_serial() {
            let mut setup = engine(Vec::new(), vec![profile("Mesa", FIRST_DOCK)]);
            assert_eq!(setup.plug("SN-A", false), FIRST_DOCK);
            let known = setup.engine.config.device(FIRST_DOCK).unwrap();
            assert_eq!(known.serial.as_deref(), Some("SN-A"));
            setup.unplug(FIRST_DOCK);
            assert!(setup.engine.docks.get(FIRST_DOCK).is_none());
            assert_eq!(setup.plug("SN-A", false), FIRST_DOCK, "the same unit again");
            assert_eq!(
                setup.engine.config.profiles.len(),
                1,
                "no profile was added"
            );
        }

        #[test]
        fn another_unit_is_a_dock_of_its_own_with_a_profile_to_start_with() {
            let mut setup = engine(Vec::new(), vec![profile("Mesa", FIRST_DOCK)]);
            setup.plug("SN-A", false);
            let other = setup.plug("SN-B", false);
            assert_eq!(other, dock_id("ulanzi.d200", "SN-B"));
            let profiles: Vec<Uuid> = setup
                .engine
                .config
                .profiles_of(other)
                .map(|p| p.id)
                .collect();
            assert_eq!(profiles, [derived_id(other, other)]);
            assert_eq!(
                setup.engine.config.active_profile_of(other).unwrap().id,
                profiles[0]
            );
            assert_eq!(setup.engine.config.profiles_of(FIRST_DOCK).count(), 1);
        }

        #[test]
        fn two_computers_make_the_same_dock_and_profile_for_a_new_unit() {
            let made = || {
                let mut setup = engine(Vec::new(), vec![profile("Mesa", FIRST_DOCK)]);
                setup.plug("SN-A", false);
                let dock = setup.plug("SN-B", false);
                let profile = setup
                    .engine
                    .config
                    .profiles_of(dock)
                    .next()
                    .unwrap()
                    .clone();
                (dock, profile.id, profile.home_page)
            };
            assert_eq!(made(), made());
        }

        #[test]
        fn a_virtual_dock_never_takes_one_a_real_unit_may_be() {
            let mut setup = engine(Vec::new(), vec![profile("Mesa", FIRST_DOCK)]);
            let virtual_dock = setup.plug("VIRTUAL-1", true);
            assert_ne!(virtual_dock, FIRST_DOCK);
            assert_eq!(setup.engine.config.device(FIRST_DOCK).unwrap().serial, None);
            assert_eq!(setup.plug("SN-A", false), FIRST_DOCK);
        }

        #[test]
        fn a_unit_takes_a_dock_of_its_model_that_no_unit_took_yet() {
            let synced = Uuid::new_v4();
            let mut setup = engine(
                vec![known_d200(synced)],
                vec![profile("Mesa", FIRST_DOCK), profile("Sala", synced)],
            );
            setup.plug("SN-A", false);
            assert_eq!(setup.plug("SN-B", false), synced);
        }
    }

    mod page_buttons {
        use uuid::Uuid;

        use crate::config::{Action, FIRST_DOCK, Key};
        use crate::driver::{DockEvent, Event};
        use crate::engine::commands::{CommandError, KeySlot};
        use crate::engine::gestures::Gesture;
        use crate::engine::test_engine::{Setup, engine, key, profile};

        const PREVIOUS: u8 = 15;
        const NEXT: u8 = 16;

        /// A D200X on the first of the three pages of its profile, which are returned too.
        fn d200x() -> (Setup, [Uuid; 3]) {
            let mut with_pages = profile("Mesa", FIRST_DOCK);
            for name in ["Dos", "Tres"] {
                let mut page = with_pages.pages[0].clone();
                page.id = Uuid::new_v4();
                page.name = name.into();
                with_pages.pages.push(page);
            }
            let pages = [0, 1, 2].map(|i| with_pages.pages[i].id);
            let mut setup = engine(Vec::new(), vec![with_pages]);
            setup.plug("SN-X", false);
            setup
                .engine
                .set_device_model(FIRST_DOCK, "ulanzi.d200x")
                .unwrap();
            (setup, pages)
        }

        impl Setup {
            fn button(&mut self, index: u8, pressed: bool) {
                let connection = self.engine.docks.get(FIRST_DOCK).unwrap().connection;
                self.engine.on_dock(DockEvent {
                    connection,
                    event: Event::Key { index, pressed },
                });
            }

            fn shown(&self) -> Uuid {
                self.engine.current_page_id(FIRST_DOCK)
            }

            fn put(&mut self, page: Uuid, index: u8, key: Key) {
                self.engine.set_key(page, index, Some(key)).unwrap();
            }
        }

        fn does_nothing() -> Vec<Action> {
            vec![Action::Delay { ms: 1 }]
        }

        #[test]
        fn change_the_page_while_they_have_nothing_of_their_own() {
            let (mut setup, [first, second, third]) = d200x();
            setup.button(NEXT, true);
            assert_eq!(setup.shown(), second, "as the button goes down");
            setup.button(NEXT, false);
            assert_eq!(setup.shown(), second);
            setup.button(PREVIOUS, true);
            assert_eq!(setup.shown(), first);
            setup.button(PREVIOUS, true);
            assert_eq!(setup.shown(), third, "around the end");
        }

        #[test]
        fn run_their_actions_instead_on_the_page_that_has_them() {
            let (mut setup, [first, second, third]) = d200x();
            setup.put(second, NEXT, key(does_nothing()));
            setup.button(NEXT, true);
            setup.button(NEXT, false);
            assert_eq!(setup.shown(), second, "the first page has none");
            setup.button(NEXT, true);
            setup.button(NEXT, false);
            assert_eq!(setup.shown(), second, "the second one does");

            setup
                .engine
                .press_key(second, NEXT, Gesture::Press)
                .unwrap();
            assert_eq!(setup.shown(), second, "tried from the editor too");
            setup.engine.set_key(second, NEXT, None).unwrap();
            setup.button(NEXT, true);
            assert_eq!(setup.shown(), third, "emptied, it changes the page again");
            assert_ne!(first, third);
        }

        #[test]
        fn still_change_the_page_with_only_gestures() {
            let (mut setup, [first, second, _]) = d200x();
            let mut held = key(Vec::new());
            held.long_press = does_nothing();
            setup.put(first, NEXT, held);
            setup.button(NEXT, true);
            assert_eq!(setup.shown(), first, "it may be a long press");
            setup.button(NEXT, false);
            assert_eq!(setup.shown(), second);

            setup.engine.show_page(first).unwrap();
            setup
                .engine
                .press_key(first, NEXT, Gesture::LongPress)
                .unwrap();
            assert_eq!(setup.shown(), first, "its gesture does not");
        }

        #[test]
        fn move_and_copy_only_onto_each_other() {
            let (mut setup, [first, second, _]) = d200x();
            setup.put(first, PREVIOUS, key(does_nothing()));
            let at = |page, index| KeySlot { page, index };
            for other in [0, 17] {
                assert!(matches!(
                    setup.engine.copy_key(at(first, PREVIOUS), at(first, other)),
                    Err(CommandError::OtherControl)
                ));
            }
            setup
                .engine
                .copy_key(at(first, PREVIOUS), at(second, NEXT))
                .unwrap();
            setup
                .engine
                .move_key(at(first, PREVIOUS), at(first, NEXT))
                .unwrap();
            let keys = |page| -> Vec<u8> {
                let profile = setup.engine.config.page_owner(page).unwrap();
                profile.page(page).unwrap().keys.keys().copied().collect()
            };
            assert_eq!(keys(first), [NEXT]);
            assert_eq!(keys(second), [NEXT]);
        }
    }
}
