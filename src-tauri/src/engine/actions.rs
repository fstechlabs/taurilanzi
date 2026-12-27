//! A key's actions: checked before they are saved, run in order when it is pressed.

use std::collections::HashMap;
use std::thread;

use log::warn;
use uuid::Uuid;

use super::commands::{CommandError, Input, KeySlot};
use super::gestures::Gesture;
use super::runtime::Engine;
use crate::actions;
use crate::config::{Action, AssetStore, Config, Integration, Key, KeyKind, Profile, rules};
use crate::driver::{ControlKind, DeviceModel};
use crate::plugins::{event, key_fields, settings_object};

const MAX_DELAY_MS: u32 = 60_000;

impl Engine {
    /// On a thread of their own, because opening apps or waiting takes time. Steps that move the
    /// dock come back to the engine as inputs, so they still happen in the order of the list.
    pub(super) fn run_actions(&self, list: Vec<Action>, slot: KeySlot) {
        if list.is_empty() {
            return;
        }
        let inputs = self.inputs.clone();
        let context = self.context.clone();
        let plugins = self.plugin_keys.host().cloned();
        let placements: HashMap<Uuid, _> = list
            .iter()
            .filter_map(|action| match action {
                Action::Plugin { action, id, .. } => {
                    Some((*id, self.placement(action, slot.page, slot.index, *id)))
                }
                _ => None,
            })
            .collect();
        thread::spawn(move || {
            for action in list {
                if let Action::Plugin {
                    action,
                    id,
                    settings,
                    ..
                } = &action
                {
                    if let Some(host) = &plugins
                        && let Some(combo) = host.shortcut(action, settings)
                    {
                        if let Err(err) = actions::press_hotkey(&combo) {
                            warn!("plugin shortcut {action}: {err}");
                        }
                    } else if let Some(host) = &plugins
                        && let Some((instance, dock)) = placements.get(id)
                    {
                        host.to_main(
                            &host.plugin_id(action),
                            &event(
                                "run",
                                instance,
                                key_fields(&settings_object(settings), dock),
                            ),
                        );
                    }
                    continue;
                }
                if action.navigates() {
                    let step = Input::Navigate {
                        page: slot.page,
                        step: action,
                    };
                    if inputs.send(step).is_err() {
                        break;
                    }
                    continue;
                }
                let result = actions::run(&action, &context);
                if let Err(err) = &result {
                    warn!("action failed: {err}");
                }
                if action.shows_result() || (result.is_err() && action.shows_failure()) {
                    let ok = result.is_ok();
                    if inputs.send(Input::KeyResult { slot, ok }).is_err() {
                        break;
                    }
                }
            }
        });
    }

    /// Does what a gesture on a key does, as if it happened on the dock, from any page.
    pub(super) fn press_key(
        &mut self,
        page: Uuid,
        index: u8,
        gesture: Gesture,
    ) -> Result<(), CommandError> {
        let page_button = self
            .config
            .device_of_page(page)
            .and_then(|d| self.model_of(d))
            .is_some_and(|m| m.page_step(index).is_some());
        let page_keys = &self
            .owner(page)?
            .page(page)
            .ok_or(CommandError::UnknownPage(page))?
            .keys;
        if !page_button && !page_keys.contains_key(&index) {
            return Err(CommandError::InvalidKey(index));
        }
        self.perform(page, index, gesture);
        Ok(())
    }

    /// Moves the dock of `from`, the page of the key that asked.
    pub(super) fn navigate_to(&mut self, from: Uuid, step: Action) {
        let Some(device) = self.config.device_of_page(from) else {
            return;
        };
        match step {
            Action::OpenPage { page, .. } => {
                self.navigate(device, |nav, profile| nav.open(profile, page))
            }
            Action::Back => self.navigate(device, |nav, profile| nav.back(profile)),
            Action::Home => self.navigate(device, |nav, profile| nav.home(profile)),
            Action::PreviousPage => self.step_page(device, -1),
            Action::NextPage => self.step_page(device, 1),
            Action::SwitchProfile { profile } => self.switch_profile(profile),
            Action::PreviousProfile { skip_app_profiles } => {
                self.step_profile(device, -1, skip_app_profiles);
            }
            Action::NextProfile { skip_app_profiles } => {
                self.step_profile(device, 1, skip_app_profiles)
            }
            _ => {}
        }
    }

    fn switch_profile(&mut self, profile: Uuid) {
        if let Err(err) = self.set_profile(profile) {
            warn!("could not switch profile: {err}");
        }
    }

    /// In the order of the profile's pages, wrapping around, so one key can cycle through all.
    pub(super) fn step_page(&mut self, device: Uuid, by: isize) {
        self.navigate(device, |nav, profile| {
            let current = nav.current(profile);
            let at = profile.pages.iter().position(|page| page.id == current);
            match neighbor(&profile.pages, at, by, |_| true) {
                Some(next) => {
                    let next = next.id;
                    nav.open(profile, next)
                }
                None => false,
            }
        });
    }

    /// In the order of the dock's profiles, wrapping around. Profiles linked to apps are included
    /// unless the key skips them: the list, the menu bar and a key that switches to one all
    /// choose them by hand too.
    fn step_profile(&mut self, device: Uuid, by: isize, skip_app_profiles: bool) {
        let profiles: Vec<&Profile> = self.config.profiles_of(device).collect();
        let active = self.config.active_profile_of(device).map(|p| p.id);
        let at = profiles.iter().position(|p| Some(p.id) == active);
        let next = neighbor(&profiles, at, by, |p| {
            !skip_app_profiles || p.apps.is_empty()
        });
        if let Some(next) = next.map(|p| p.id) {
            self.switch_profile(next);
        }
    }
}

/// The first item `eligible` accepts after the one at `current`, a place at a time in the
/// direction of `by` and going around the ends; from the first or the last one when there is no
/// current. Never the current one itself.
fn neighbor<T>(
    items: &[T],
    current: Option<usize>,
    by: isize,
    eligible: impl Fn(&T) -> bool,
) -> Option<&T> {
    let count = items.len() as isize;
    let step = by.signum();
    let (start, steps) = match current {
        Some(at) => (at as isize, count - 1),
        None if step > 0 => (-1, count),
        None => (count, count),
    };
    (1..=steps)
        .map(|n| &items[(start + n * step).rem_euclid(count) as usize])
        .find(|item| eligible(item))
}

/// Each list of a key follows the rules of a list; the line on the canvas is only for a simple
/// press, and two states do not mix with gestures. The rest is what the editor could make.
pub(super) fn check_key(
    config: &Config,
    profile: &Profile,
    page: Uuid,
    key: &Key,
    assets: &AssetStore,
) -> Result<(), CommandError> {
    check_actions(config, profile, page, &key.actions)?;
    let plugins = key
        .actions
        .iter()
        .filter(|a| matches!(a, Action::Plugin { .. }))
        .count();
    if plugins > 1 {
        return Err(CommandError::InvalidActions(
            "a key can hold one plugin action at most",
        ));
    }
    if plugins == 1 && key.second_state.is_some() {
        return Err(CommandError::InvalidActions(
            "a key of a plugin cannot have two states: the plugin draws it",
        ));
    }
    if key.second_state.is_some() && key.has_gestures() {
        return Err(CommandError::InvalidActions(
            "a key with two states cannot have gestures",
        ));
    }
    let others = [&key.double_press, &key.long_press]
        .into_iter()
        .chain(key.second_state.iter().map(|state| &state.actions))
        .chain(key.turns.iter().flat_map(|t| [&t.left, &t.right]));
    for list in others {
        if list.iter().any(|a| matches!(a, Action::OpenPage { .. })) {
            return Err(CommandError::InvalidActions(
                "only a simple press can lead to a page of the canvas",
            ));
        }
        if list.iter().any(|a| matches!(a, Action::Plugin { .. })) {
            return Err(CommandError::InvalidActions(
                "a plugin action only goes in the list of a simple press",
            ));
        }
        check_actions(config, profile, page, list)?;
    }
    Ok(rules::check_key(
        key,
        &rules::KnownAssets::new(assets, &config.profiles),
    )?)
}

/// What a control takes: only keys have a screen and a second state, only dials turn, and dials
/// have no gestures.
pub(super) fn check_control(model: &DeviceModel, index: u8, key: &Key) -> Result<(), CommandError> {
    let invalid = |reason| Err(CommandError::InvalidActions(reason));
    let Some(control) = model.control(index) else {
        return Err(CommandError::InvalidKey(index));
    };
    let dial = control.kind == ControlKind::Dial;
    if !dial && key.turns.is_some() {
        return invalid("only a dial turns");
    }
    if matches!(control.kind, ControlKind::Key { .. }) {
        return Ok(());
    }
    if dial && key.has_gestures() {
        return invalid("a dial has no gestures");
    }
    if key.second_state.is_some() {
        return invalid("a control without a screen has no second state");
    }
    if !key.appearance.layers.is_empty() || !matches!(key.kind, None | Some(KeyKind::Basic)) {
        return invalid("a control without a screen shows nothing");
    }
    Ok(())
}

/// A key may move the dock once, only to another page of its profile, and never from inside
/// a random pick.
pub(super) fn check_actions(
    config: &Config,
    profile: &Profile,
    page: Uuid,
    list: &[Action],
) -> Result<(), CommandError> {
    if list.iter().filter(|a| a.navigates()).count() > 1 {
        return Err(CommandError::InvalidActions(
            "a key can only move the dock once",
        ));
    }
    for action in list {
        check(config, profile, page, action)?;
    }
    Ok(())
}

fn check(
    config: &Config,
    profile: &Profile,
    page: Uuid,
    action: &Action,
) -> Result<(), CommandError> {
    let invalid = |reason| Err(CommandError::InvalidActions(reason));
    match action {
        Action::OpenPage { page: target, .. } => {
            if *target == page {
                return invalid("a key cannot lead to its own page");
            }
            if profile.page(*target).is_none() {
                return Err(CommandError::UnknownPage(*target));
            }
        }
        Action::SwitchProfile { profile: target } => {
            if !config.profiles_of(profile.device).any(|p| p.id == *target) {
                return Err(CommandError::UnknownProfile(*target));
            }
        }
        Action::Open { path } | Action::CloseApp { app: path } if path.trim().is_empty() => {
            return invalid("choose what to open or close");
        }
        Action::TypeText { text, .. } if text.is_empty() => return invalid("write the text"),
        Action::Hotkey { keys } if keys.key.is_empty() => return invalid("record the shortcut"),
        Action::Delay { ms } if *ms > MAX_DELAY_MS => {
            return invalid("a wait can be at most a minute");
        }
        Action::PlaySound { volume, .. } if *volume > 100 => {
            return invalid("the volume goes up to 100");
        }
        Action::Random { actions } => {
            if actions.is_empty() {
                return invalid("a random action needs actions to pick from");
            }
            if actions.iter().any(|a| {
                a.navigates() || matches!(a, Action::Random { .. } | Action::Plugin { .. })
            }) {
                return invalid("a random action cannot move the dock or hold another one");
            }
            for inner in actions {
                check(config, profile, page, inner)?;
            }
        }
        Action::Obs { server, command } => {
            if !has_server(config, *server, false) {
                return invalid("choose the OBS server");
            }
            if let Some(problem) = command.problem() {
                return invalid(problem);
            }
        }
        Action::Http { request } => {
            if let Some(problem) = request.problem() {
                return invalid(problem);
            }
        }
        Action::HomeAssistant { server, command } => {
            if !has_server(config, *server, true) {
                return invalid("choose the Home Assistant server");
            }
            if let Some(problem) = command.problem() {
                return invalid(problem);
            }
        }
        Action::Plugin { action, .. } if !crate::plugins::valid_action_id(action) => {
            return invalid("that is not the id of a plugin action");
        }
        _ => {}
    }
    Ok(())
}

fn has_server(config: &Config, server: Uuid, hass: bool) -> bool {
    config.integrations.iter().any(|integration| {
        integration.id() == server
            && matches!(integration, Integration::HomeAssistant { .. }) == hass
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::config::{DeviceSettings, KeyCombo, Page, Position};

    fn config() -> Config {
        let pages: Vec<Page> = (0..2)
            .map(|i| Page {
                id: Uuid::new_v4(),
                name: format!("P{i}"),
                keys: BTreeMap::new(),
                position: Position::default(),
            })
            .collect();
        let profile = Profile {
            id: Uuid::new_v4(),
            device: crate::config::FIRST_DOCK,
            name: "Test".into(),
            home_page: pages[0].id,
            pages,
            apps: Vec::new(),
        };
        Config {
            schema: crate::config::SCHEMA_VERSION,
            revision: 0,
            devices: vec![crate::config::first_device(DeviceSettings {
                brightness: 50,
                sleep_minutes: 0,
            })],
            preferences: Default::default(),
            active_profiles: std::collections::BTreeMap::from([(
                crate::config::FIRST_DOCK,
                profile.id,
            )]),
            profiles: vec![profile],
            plugin_settings: Default::default(),
            integrations: Vec::new(),
            local_profiles: Default::default(),
            pinned_profiles: Default::default(),
            resting_profiles: Default::default(),
            plugins: Default::default(),
            declined_plugins: Default::default(),
        }
    }

    fn assets() -> (tempfile::TempDir, AssetStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = AssetStore::open(dir.path().to_path_buf()).unwrap();
        (dir, store)
    }

    fn open_page(page: Uuid) -> Action {
        Action::OpenPage {
            page,
            waypoints: Vec::new(),
        }
    }

    #[test]
    fn keys_move_the_dock_once_and_only_to_other_pages() {
        let config = config();
        let p = &config.profiles[0];
        let (home, other) = (p.pages[0].id, p.pages[1].id);
        let url = Action::OpenUrl {
            url: "https://example.com".into(),
        };
        let check = |list: &[Action]| check_actions(&config, p, home, list);
        assert!(check(&[url.clone(), open_page(other)]).is_ok());
        assert!(check(&[Action::Back, url]).is_ok());
        assert!(check(&[Action::Back, Action::NextPage]).is_err());
        assert!(check(&[open_page(home)]).is_err());
        assert!(matches!(
            check(&[open_page(Uuid::new_v4())]),
            Err(CommandError::UnknownPage(_))
        ));
        assert!(matches!(
            check(&[Action::SwitchProfile {
                profile: Uuid::new_v4()
            }]),
            Err(CommandError::UnknownProfile(_))
        ));
    }

    #[test]
    fn each_control_takes_only_what_it_can_do() {
        use crate::config::KeyState;
        use crate::engine::test_engine::key;

        const KEY: u8 = 0;
        const BUTTON: u8 = 15;
        const DIAL: u8 = 17;
        let d200x = crate::driver::model("ulanzi.d200x").unwrap();
        let takes = |index: u8, key: &Key| check_control(d200x, index, key).is_ok();

        let plain = key(vec![Action::Home]);
        assert!([KEY, BUTTON, DIAL].iter().all(|&i| takes(i, &plain)));
        assert!(!takes(14, &plain), "no such control");

        let mut gestures = key(Vec::new());
        gestures.long_press = vec![Action::Home];
        assert!(takes(KEY, &gestures) && takes(BUTTON, &gestures));
        assert!(!takes(DIAL, &gestures));

        let mut turns = key(Vec::new());
        turns.turns = Some(Default::default());
        assert!(takes(DIAL, &turns));
        assert!(!takes(KEY, &turns) && !takes(BUTTON, &turns));

        let mut states = key(Vec::new());
        states.second_state = Some(KeyState {
            appearance: states.appearance.clone(),
            actions: Vec::new(),
        });
        assert!(takes(KEY, &states));
        assert!(!takes(BUTTON, &states) && !takes(DIAL, &states));

        let mut typed = key(vec![Action::Home]);
        typed.kind = Some(KeyKind::Action);
        assert!(takes(KEY, &typed));
        assert!(!takes(BUTTON, &typed) && !takes(DIAL, &typed));
    }

    #[test]
    fn stepping_goes_around_the_ends() {
        let items = [0, 1, 2];
        let any = |_: &i32| true;
        assert_eq!(neighbor(&items, Some(0), 1, any), Some(&1));
        assert_eq!(neighbor(&items, Some(2), 1, any), Some(&0));
        assert_eq!(neighbor(&items, Some(0), -1, any), Some(&2));
        assert_eq!(neighbor(&items, Some(1), -1, any), Some(&0));
        assert_eq!(neighbor(&items, None, 1, any), Some(&0));
        assert_eq!(neighbor(&items, None, -1, any), Some(&2));
        assert_eq!(neighbor(&items[..1], Some(0), 1, any), None);
        assert_eq!(neighbor(&[] as &[i32], None, -1, any), None);
    }

    #[test]
    fn stepping_passes_over_what_it_skips() {
        let items = [0, 1, 2, 3];
        let odd = |n: &i32| n % 2 == 1;
        assert_eq!(neighbor(&items, Some(1), 1, odd), Some(&3));
        assert_eq!(neighbor(&items, Some(3), 1, odd), Some(&1));
        assert_eq!(neighbor(&items, Some(0), -1, odd), Some(&3));
        assert_eq!(neighbor(&items[..2], Some(1), 1, odd), None, "never itself");
    }

    #[test]
    fn gestures_and_states_follow_their_own_rules() {
        use crate::config::{Appearance, KeyState};
        use crate::render::{Background, Color};

        let config = config();
        let p = &config.profiles[0];
        let (home, other) = (p.pages[0].id, p.pages[1].id);
        let look = || Appearance {
            background: Background::Solid {
                color: Color::BLACK,
            },
            layers: Vec::new(),
        };
        let key = |long_press: Vec<Action>, second_state: Option<KeyState>| Key {
            kind: None,
            appearance: look(),
            actions: vec![open_page(other)],
            double_press: Vec::new(),
            long_press,
            second_state,
            turns: None,
        };
        let (_dir, assets) = assets();
        let check = |key: &Key| check_key(&config, p, home, key, &assets);
        assert!(check(&key(vec![Action::Home], None)).is_ok());
        assert!(
            check(&key(vec![open_page(other)], None)).is_err(),
            "lines only for a press"
        );
        let second = KeyState {
            appearance: look(),
            actions: vec![Action::Back],
        };
        assert!(check(&key(Vec::new(), Some(second.clone()))).is_ok());
        assert!(
            check(&key(vec![Action::Home], Some(second))).is_err(),
            "two states and gestures do not mix"
        );
    }

    #[test]
    fn random_picks_only_from_actions_that_stay_on_the_page() {
        let config = config();
        let p = &config.profiles[0];
        let home = p.pages[0].id;
        let hotkey = Action::Hotkey {
            keys: KeyCombo {
                key: "KeyC".into(),
                command: true,
                shift: false,
                option: false,
                control: false,
            },
        };
        let random = |actions| Action::Random { actions };
        let check = |list: &[Action]| check_actions(&config, p, home, list);
        assert!(check(&[random(vec![hotkey.clone(), Action::StopSounds])]).is_ok());
        assert!(check(&[random(Vec::new())]).is_err());
        assert!(check(&[random(vec![Action::Home])]).is_err());
        assert!(check(&[random(vec![random(vec![hotkey])])]).is_err());
        assert!(check(&[Action::Delay { ms: 61_000 }]).is_err());
    }

    #[test]
    fn a_plugin_action_goes_alone_in_a_simple_press() {
        use crate::config::{Appearance, KeyState};
        use crate::render::{Background, Color};

        let config = config();
        let p = &config.profiles[0];
        let home = p.pages[0].id;
        let look = || Appearance {
            background: Background::Solid {
                color: Color::BLACK,
            },
            layers: Vec::new(),
        };
        let plugin = || Action::Plugin {
            action: "com.a.b.c.act".into(),
            id: Uuid::new_v4(),
            settings: serde_json::Value::Null,
            resources: serde_json::Value::Null,
        };
        let key = |actions: Vec<Action>| Key {
            kind: None,
            appearance: look(),
            actions,
            double_press: Vec::new(),
            long_press: Vec::new(),
            second_state: None,
            turns: None,
        };
        let (_dir, assets) = assets();
        let check = |key: &Key| check_key(&config, p, home, key, &assets);
        assert!(check(&key(vec![plugin()])).is_ok());
        assert!(check(&key(vec![Action::StopSounds, plugin(), Action::Back])).is_ok());
        assert!(
            check(&key(vec![plugin(), plugin()])).is_err(),
            "one per key"
        );
        let named = |action: &str| Action::Plugin {
            action: action.into(),
            id: Uuid::new_v4(),
            settings: serde_json::Value::Null,
            resources: serde_json::Value::Null,
        };
        assert!(
            check(&key(vec![named("com.mutedeck.plugin.togglemute")])).is_ok(),
            "Stream Deck actions have fewer parts"
        );
        assert!(
            check(&key(vec![named("com.a")])).is_err(),
            "the id of a plugin, not of an action"
        );
        assert!(check(&key(vec![named("not an action")])).is_err());
        assert!(
            check(&key(vec![Action::Random {
                actions: vec![plugin()]
            }]))
            .is_err()
        );

        let mut long = key(Vec::new());
        long.long_press = vec![plugin()];
        assert!(check(&long).is_err());
        let mut double = key(Vec::new());
        double.double_press = vec![plugin()];
        assert!(check(&double).is_err());
        let mut gesture = key(vec![plugin()]);
        gesture.long_press = vec![Action::StopSounds];
        assert!(
            check(&gesture).is_ok(),
            "other gestures can do other things"
        );

        let state = |actions| KeyState {
            appearance: look(),
            actions,
        };
        let mut two_states = key(vec![plugin()]);
        two_states.second_state = Some(state(Vec::new()));
        assert!(check(&two_states).is_err(), "the plugin draws the key");
        let mut in_second = key(Vec::new());
        in_second.second_state = Some(state(vec![plugin()]));
        assert!(check(&in_second).is_err());
    }

    /// Whether a configuration of a real data folder still passes every rule, so an update
    /// with stricter rules does not leave keys the editor cannot save. Run on a copy:
    /// `TAURILANZI_CHECK_DIR=<copy> cargo test --lib stored_configuration -- --ignored --nocapture`
    #[test]
    #[ignore = "reads the data folder in TAURILANZI_CHECK_DIR"]
    fn stored_configuration_passes_the_rules() {
        use crate::config::{Store, rules};

        let dir = std::env::var_os("TAURILANZI_CHECK_DIR").expect("TAURILANZI_CHECK_DIR");
        let store = Store::open(dir.into()).unwrap();
        let config = store.load().unwrap().expect("a configuration");
        let mut problems = Vec::new();
        for profile in &config.profiles {
            for page in &profile.pages {
                for (index, key) in &page.keys {
                    if let Err(err) = check_key(&config, profile, page.id, key, &store.assets) {
                        problems.push(format!(
                            "{} / {} / key {index}: {err}",
                            profile.name, page.name
                        ));
                    }
                }
            }
        }
        let defaults = crate::config::Preferences::default();
        if let Err(err) = rules::check_preferences(&config.preferences, &defaults, &store.assets) {
            problems.push(format!("preferences: {err}"));
        }
        let device = DeviceSettings {
            brightness: 100,
            sleep_minutes: 0,
        };
        for known in &config.devices {
            let offered = crate::driver::model(&known.model).map_or(&[][..], |m| &m.sleep_minutes);
            if let Err(err) = rules::check_device(&known.settings, &device, offered) {
                problems.push(format!("dock {}: {err}", known.id));
            }
        }
        for integration in &config.integrations {
            if let Err(err) = rules::check_integration(integration) {
                problems.push(format!("integration: {err}"));
            }
        }
        let keys: usize = config
            .profiles
            .iter()
            .flat_map(|p| &p.pages)
            .map(|p| p.keys.len())
            .sum();
        println!("{keys} keys checked");
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
