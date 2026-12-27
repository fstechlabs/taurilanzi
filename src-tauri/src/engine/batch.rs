//! Lots of edits applied all or none, for the assistant: each edit goes through the same rules
//! as the editor's, nothing is saved or drawn until all of them went through, and undo takes the
//! whole lot back at once.

use super::commands::{Change, CommandError, KeySlot};
use super::history::Target;
use super::pages::NewPage;
use super::profiles::NewProfile;
use super::runtime::Engine;

impl Engine {
    /// Whether anything changed: a lot that changes nothing leaves no step to undo.
    pub(super) fn apply(&mut self, changes: Vec<Change>) -> Result<bool, CommandError> {
        let config = self.config.clone();
        let navigation = self.navigation.clone();
        self.applying = true;
        let result = self.edit(Target::Other, |engine| {
            for (at, change) in changes.into_iter().enumerate() {
                engine
                    .apply_change(change)
                    .map_err(|error| CommandError::Change {
                        at,
                        error: Box::new(error),
                    })?;
            }
            Ok(())
        });
        self.applying = false;
        match result {
            Ok(()) => {
                let changed = self.config.profiles != config.profiles;
                let saved = self.save();
                self.save_navigation();
                self.show_all_pages();
                saved.map(|()| changed)
            }
            Err(err) => {
                self.config = config;
                self.navigation = navigation;
                self.forget_stale_states();
                self.changed = true;
                Err(err)
            }
        }
    }

    fn apply_change(&mut self, change: Change) -> Result<(), CommandError> {
        match change {
            Change::SetKey { page, index, key } => {
                let key = key
                    .map(|key| self.dressed(KeySlot { page, index }, key))
                    .transpose()?;
                self.set_key(page, index, key)
            }
            Change::MoveKey { from, to } => self.move_key(from, to),
            Change::CopyKey { from, to } => self.copy_key(from, to).map(|_| ()),
            Change::CreatePage {
                profile,
                id,
                name,
                position,
            } => {
                let new = NewPage {
                    profile: Some(profile),
                    id: Some(id),
                };
                self.create_page(new, name, position).map(|_| ())
            }
            Change::UpdatePage { page, changes } => self.update_page(page, changes),
            Change::DuplicatePage { page, id } => self.duplicate_page(page, Some(id)).map(|_| ()),
            Change::DeletePage { page } => self.delete_page(page),
            Change::SetHomePage { page } => self.set_home_page(page),
            Change::CreateProfile {
                id,
                home,
                name,
                device,
            } => {
                let ids = NewProfile {
                    id: Some(id),
                    home: Some(home),
                    device,
                };
                self.create_profile(ids, name).map(|_| ())
            }
            Change::TransferProfile {
                profile,
                device,
                copy,
            } => self.transfer_profile(profile, device, copy).map(|_| ()),
            Change::RenameProfile { profile, name } => self.rename_profile(profile, name),
            Change::DuplicateProfile { profile, id } => {
                self.duplicate_profile(profile, Some(id)).map(|_| ())
            }
            Change::DeleteProfile { profile } => self.delete_profile(profile),
            Change::MoveProfile { profile, index } => self.move_profile(profile, index),
            Change::LinkApp { profile, app } => self.link_app(profile, app),
            Change::UnlinkApp { profile, app } => self.unlink_app(profile, app),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::mpsc;

    use tempfile::TempDir;
    use tokio::sync::broadcast;
    use uuid::Uuid;

    use super::*;
    use crate::actions::{Context, SoundPlayer};
    use crate::config::{
        Action, Appearance, Config, DeviceSettings, Key, Page, Position, Profile, Store,
    };
    use crate::engine::handle::Activity;
    use crate::engine::runtime::Links;
    use crate::render::{Background, Color, Renderer};
    use crate::secrets::Secrets;

    use crate::driver::ulanzi::{KEY_COUNT, WIDE_KEY};
    use crate::engine::history::Target;

    struct Setup {
        engine: Engine,
        dir: TempDir,
    }

    fn profile(name: &str) -> Profile {
        let home = Page {
            id: Uuid::new_v4(),
            name: "Inicio".into(),
            keys: BTreeMap::new(),
            position: Position::default(),
        };
        Profile {
            id: Uuid::new_v4(),
            device: crate::config::FIRST_DOCK,
            name: name.into(),
            home_page: home.id,
            pages: vec![home],
            apps: Vec::new(),
        }
    }

    fn key(actions: Vec<Action>) -> Key {
        Key {
            kind: None,
            appearance: Appearance {
                background: Background::Solid {
                    color: Color::BLACK,
                },
                layers: Vec::new(),
            },
            actions,
            double_press: Vec::new(),
            long_press: Vec::new(),
            second_state: None,
            turns: None,
        }
    }

    fn engine(profiles: Vec<Profile>) -> Setup {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().to_path_buf()).unwrap();
        let config = Config {
            schema: crate::config::SCHEMA_VERSION,
            revision: 0,
            devices: vec![crate::config::first_device(DeviceSettings {
                brightness: 50,
                sleep_minutes: 0,
            })],
            preferences: Default::default(),
            active_profiles: std::collections::BTreeMap::from([(
                crate::config::FIRST_DOCK,
                profiles[0].id,
            )]),
            profiles,
            plugin_settings: Default::default(),
            integrations: Vec::new(),
            local_profiles: Default::default(),
            pinned_profiles: Default::default(),
            resting_profiles: Default::default(),
            plugins: Default::default(),
            declined_plugins: Default::default(),
        };
        let (events, _) = broadcast::channel(16);
        let context = Context {
            assets: store.assets.clone(),
            sounds: SoundPlayer::start(),
            obs: Default::default(),
            hass: Default::default(),
            secrets: Secrets::new(dir.path(), "com.taurilanzi.test"),
        };
        let links = Links {
            events,
            activity: Activity::new(),
            inputs: mpsc::channel().0,
            plugins: super::super::plugins::PluginKeys::new(None, Default::default()),
        };
        let engine = Engine::new(store, config, Renderer::new(), links, context);
        Setup { engine, dir }
    }

    fn saved(setup: &Setup) -> Option<String> {
        std::fs::read_to_string(setup.dir.path().join("config.json")).ok()
    }

    #[test]
    fn a_lot_builds_a_profile_that_is_not_on_the_dock_and_undoes_at_once() {
        let work = profile("Trabajo");
        let active = work.id;
        let mut setup = engine(vec![work]);
        let (profile, page) = (Uuid::new_v4(), Uuid::new_v4());
        setup
            .engine
            .apply(vec![
                Change::CreateProfile {
                    id: profile,
                    home: Uuid::new_v4(),
                    name: Some("Streaming".into()),
                    device: None,
                },
                Change::CreatePage {
                    profile,
                    id: page,
                    name: Some("Escenas".into()),
                    position: Position { x: 300.0, y: 0.0 },
                },
            ])
            .unwrap();
        let home = setup
            .engine
            .config
            .profiles
            .iter()
            .find(|p| p.id == profile)
            .unwrap()
            .home_page;
        setup
            .engine
            .apply(vec![
                Change::SetKey {
                    page: home,
                    index: 3,
                    key: Some(key(vec![Action::OpenPage {
                        page,
                        waypoints: Vec::new(),
                    }])),
                },
                Change::MoveKey {
                    from: KeySlot {
                        page: home,
                        index: 3,
                    },
                    to: KeySlot {
                        page: home,
                        index: 13,
                    },
                },
            ])
            .unwrap();

        let config = &setup.engine.config;
        assert_eq!(
            config
                .active_profile_of(crate::config::FIRST_DOCK)
                .unwrap()
                .id,
            active,
            "the dock stays where it was"
        );
        let streaming = config.profiles.iter().find(|p| p.id == profile).unwrap();
        assert_eq!(streaming.pages.len(), 2);
        assert!(streaming.page(home).unwrap().keys.contains_key(&13));
        assert!(saved(&setup).unwrap().contains("Escenas"));

        setup.engine.undo().unwrap();
        let streaming = setup
            .engine
            .config
            .profiles
            .iter()
            .find(|p| p.id == profile)
            .unwrap();
        assert!(
            streaming.page(home).unwrap().keys.is_empty(),
            "the second lot is undone whole"
        );
        setup.engine.undo().unwrap();
        assert_eq!(setup.engine.config.profiles.len(), 1);
    }

    #[test]
    fn a_change_that_fails_leaves_everything_as_it_was() {
        let work = profile("Trabajo");
        let home = work.home_page;
        let mut setup = engine(vec![work]);
        let before = setup.engine.config.clone();
        let file = saved(&setup);
        let err = setup
            .engine
            .apply(vec![
                Change::SetKey {
                    page: home,
                    index: 1,
                    key: Some(key(vec![Action::Home])),
                },
                Change::CreatePage {
                    profile: before.profiles[0].id,
                    id: Uuid::new_v4(),
                    name: None,
                    position: Position::default(),
                },
                Change::SetKey {
                    page: home,
                    index: 2,
                    key: Some(key(vec![Action::Home, Action::Back])),
                },
            ])
            .unwrap_err();
        assert!(matches!(err, CommandError::Change { at: 2, .. }), "{err}");
        assert_eq!(setup.engine.config, before);
        assert_eq!(saved(&setup), file, "nothing was written");
        assert!(!setup.engine.history.can_undo());
    }

    #[test]
    fn new_ids_must_be_free() {
        let work = profile("Trabajo");
        let (id, home) = (work.id, work.home_page);
        let mut setup = engine(vec![work]);
        let err = setup
            .engine
            .apply(vec![Change::CreatePage {
                profile: id,
                id: home,
                name: None,
                position: Position::default(),
            }])
            .unwrap_err();
        assert!(err.to_string().contains("already used"), "{err}");
    }

    #[test]
    fn a_lot_that_changes_nothing_says_so_and_leaves_no_step() {
        let work = profile("Trabajo");
        let id = work.id;
        let mut setup = engine(vec![work]);
        assert!(!setup.engine.apply(Vec::new()).unwrap());
        let same = Change::RenameProfile {
            profile: id,
            name: "Trabajo".into(),
        };
        assert!(!setup.engine.apply(vec![same]).unwrap());
        assert!(!setup.engine.history.can_undo());
    }

    fn slot(page: Uuid, index: u8) -> KeySlot {
        KeySlot { page, index }
    }

    fn plugin_key(id: Uuid) -> Key {
        key(vec![Action::Plugin {
            action: "com.example.test.plugin.action".into(),
            id,
            settings: serde_json::json!({ "volume": 40 }),
            resources: serde_json::Value::Null,
        }])
    }

    fn page_of(setup: &Setup, id: Uuid) -> &Page {
        setup
            .engine
            .config
            .page_owner(id)
            .unwrap()
            .page(id)
            .unwrap()
    }

    #[test]
    fn a_copied_plugin_key_is_a_placement_of_its_own_with_the_same_settings() {
        let work = profile("Trabajo");
        let home = work.home_page;
        let mut setup = engine(vec![work]);
        let original = Uuid::new_v4();
        setup
            .engine
            .apply(vec![Change::SetKey {
                page: home,
                index: 1,
                key: Some(plugin_key(original)),
            }])
            .unwrap();
        setup
            .engine
            .apply(vec![Change::CopyKey {
                from: slot(home, 1),
                to: slot(home, 2),
            }])
            .unwrap();

        let keys = &page_of(&setup, home).keys;
        let Action::Plugin { id, settings, .. } = &keys[&2].actions[0] else {
            panic!("the copy is a plugin key");
        };
        assert_ne!(*id, original);
        assert_eq!(settings["volume"], 40);
        assert!(matches!(&keys[&1].actions[0], Action::Plugin { id, .. } if *id == original));

        setup.engine.undo().unwrap();
        assert!(
            !page_of(&setup, home).keys.contains_key(&2),
            "one undo takes it back"
        );
    }

    #[test]
    fn a_copy_drops_its_line_to_the_page_it_lands_on() {
        let work = profile("Trabajo");
        let (id, home) = (work.id, work.home_page);
        let mut setup = engine(vec![work]);
        let scenes = Uuid::new_v4();
        setup
            .engine
            .apply(vec![
                Change::CreatePage {
                    profile: id,
                    id: scenes,
                    name: None,
                    position: Position::default(),
                },
                Change::SetKey {
                    page: home,
                    index: 1,
                    key: Some(key(vec![Action::OpenPage {
                        page: scenes,
                        waypoints: Vec::new(),
                    }])),
                },
                Change::CopyKey {
                    from: slot(home, 1),
                    to: slot(scenes, 2),
                },
            ])
            .unwrap();
        assert!(page_of(&setup, scenes).keys[&2].actions.is_empty());
        assert_eq!(page_of(&setup, home).keys[&1].actions.len(), 1);
    }

    #[test]
    fn a_key_copies_to_another_profile_without_its_links_but_does_not_move_there() {
        let (work, games) = (profile("Trabajo"), profile("Juegos"));
        let (id, home, other) = (work.id, work.home_page, games.home_page);
        let mut setup = engine(vec![work, games]);
        let scenes = Uuid::new_v4();
        setup
            .engine
            .apply(vec![
                Change::CreatePage {
                    profile: id,
                    id: scenes,
                    name: None,
                    position: Position::default(),
                },
                Change::SetKey {
                    page: home,
                    index: 1,
                    key: Some(key(vec![
                        Action::Delay { ms: 100 },
                        Action::OpenPage {
                            page: scenes,
                            waypoints: Vec::new(),
                        },
                    ])),
                },
            ])
            .unwrap();
        assert!(
            setup
                .engine
                .copy_key(slot(home, 1), slot(other, 2))
                .unwrap()
        );
        assert_eq!(
            page_of(&setup, other).keys[&2].actions,
            [Action::Delay { ms: 100 }]
        );
        assert_eq!(page_of(&setup, home).keys[&1].actions.len(), 2);

        let err = setup
            .engine
            .apply(vec![Change::MoveKey {
                from: slot(home, 1),
                to: slot(other, 1),
            }])
            .unwrap_err();
        assert!(
            matches!(&err, CommandError::Change { error, .. } if matches!(**error, CommandError::OtherProfile(page) if page == other)),
            "{err}"
        );
    }

    #[test]
    fn a_duplicate_goes_next_to_the_original() {
        let work = profile("Trabajo");
        let home = work.home_page;
        let mut setup = engine(vec![work]);
        setup
            .engine
            .apply(vec![Change::SetKey {
                page: home,
                index: 6,
                key: Some(key(vec![Action::Home])),
            }])
            .unwrap();
        let to = setup
            .engine
            .edit(Target::Other, |e| {
                e.duplicate_key(slot(home, 6), Position::default())
            })
            .unwrap();
        assert_eq!(to, slot(home, 7));
    }

    #[test]
    fn a_duplicate_from_a_full_page_goes_to_a_new_page_with_its_way_back() {
        let work = profile("Trabajo");
        let home = work.home_page;
        let mut setup = engine(vec![work]);
        let full = (0..KEY_COUNT)
            .chain([WIDE_KEY])
            .map(|index| Change::SetKey {
                page: home,
                index,
                key: Some(key(vec![Action::Home])),
            })
            .collect();
        setup.engine.apply(full).unwrap();

        for (from, expected) in [(6, 6), (0, 1), (WIDE_KEY, WIDE_KEY)] {
            let to = setup
                .engine
                .edit(Target::Other, |e| {
                    e.duplicate_key(slot(home, from), Position::default())
                })
                .unwrap();
            assert_ne!(to.page, home);
            assert_eq!(to.index, expected);
            let page = page_of(&setup, to.page);
            assert!(
                matches!(page.keys[&0].actions[..], [Action::Back]),
                "the new page keeps its back key"
            );
            assert_eq!(page.keys.len(), 2);
        }

        let pages = setup.engine.config.profiles[0].pages.len();
        setup.engine.undo().unwrap();
        assert_eq!(
            setup.engine.config.profiles[0].pages.len(),
            pages - 1,
            "one undo takes the page and its copy back"
        );
    }

    #[test]
    fn a_duplicate_that_cannot_be_made_leaves_no_page_behind() {
        let work = profile("Trabajo");
        let home = work.home_page;
        let mut setup = engine(vec![work]);
        let full = (0..KEY_COUNT)
            .chain([WIDE_KEY])
            .map(|index| Change::SetKey {
                page: home,
                index,
                key: Some(key(vec![Action::Home])),
            })
            .collect();
        setup.engine.apply(full).unwrap();
        // A key the rules refuse, as an older version could have saved it.
        setup.engine.config.profiles[0].pages[0]
            .keys
            .insert(3, key(vec![Action::Home, Action::Back]));
        let before = setup.engine.config.profiles.clone();

        let err = setup
            .engine
            .edit(Target::Other, |e| {
                e.duplicate_key(slot(home, 3), Position::default())
            })
            .unwrap_err();
        assert!(!matches!(err, CommandError::EmptyKey(_)), "{err}");
        assert_eq!(setup.engine.config.profiles, before);
    }
}
