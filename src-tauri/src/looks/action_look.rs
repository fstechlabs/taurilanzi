//! What each action looks like by default: what it says about itself when it knows (the app, the
//! page, the site, the shortcut), and the name of what it does when it does not.

use std::path::Path;

use super::glyphs::{self, Glyph};
use super::shortcut_label::shortcut_label;
use crate::config::{Action, Config, HassCommand, MediaKey, ObsCommand};
use crate::foreground;

const APP_EXTENSIONS: [&str; 4] = ["app", "exe", "lnk", "desktop"];

pub struct ActionLook {
    pub title: Title,
    pub icon: Icon,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Title {
    /// A message, by its key.
    Message(&'static str),
    /// Something with a name of its own, the same in every language.
    Named(String),
}

pub enum Icon {
    Glyph(&'static Glyph),
    /// The icon of an app, as a PNG.
    App(Vec<u8>),
}

/// `None` for the actions that bring their own look: those of plugins draw the key, and those of
/// Home Assistant show their entity.
pub fn action_look(action: &Action, config: &Config) -> Option<ActionLook> {
    use glyphs::*;
    let page_name = |id| {
        let page = config.page_owner(id)?.page(id)?;
        Some(page.name.clone())
    };
    let profile_name = |id| {
        let profile = config.profiles.iter().find(|p| p.id == id)?;
        Some(profile.name.clone())
    };
    let (name, message, glyph) = match action {
        Action::Open { path } => return Some(opened(path)),
        Action::CloseApp { app } => return Some(closed(app)),
        Action::OpenUrl { url } => (site(url), "looks.openUrl", &GLOBE),
        Action::Http { request } => (site(&request.url), "looks.http", &WEBHOOK),
        Action::TypeText { .. } => (None, "looks.typeText", &TYPE),
        Action::Hotkey { keys } => {
            let label = (!keys.key.is_empty()).then(|| shortcut_label(keys));
            (label, "looks.hotkey", &KEYBOARD)
        }
        Action::Media { key } => {
            let (message, glyph) = media(*key);
            (None, message, glyph)
        }
        Action::OpenPage { page, .. } => (page_name(*page), "looks.openPage", &ARROW_RIGHT),
        Action::Back => (None, "defaults.back", &BACK),
        Action::Home => (None, "looks.home", &HOUSE),
        Action::PreviousPage => (None, "looks.previousPage", &CHEVRON_LEFT),
        Action::NextPage => (None, "looks.nextPage", &CHEVRON_RIGHT),
        Action::SwitchProfile { profile } => {
            (profile_name(*profile), "looks.switchProfile", &USER_ROUND)
        }
        Action::PreviousProfile { .. } => (None, "looks.previousProfile", &CHEVRONS_LEFT),
        Action::NextProfile { .. } => (None, "looks.nextProfile", &CHEVRONS_RIGHT),
        Action::Delay { .. } => (None, "looks.delay", &TIMER_RESET),
        Action::Random { .. } => (None, "looks.random", &SHUFFLE),
        Action::PlaySound { name, .. } => (Some(stem(name)), "looks.playSound", &MUSIC),
        Action::StopSounds => (None, "looks.stopSounds", &CIRCLE_STOP),
        Action::Obs { command, .. } => {
            let (name, message, glyph) = obs(command);
            (name.map(str::to_owned), message, glyph)
        }
        Action::HomeAssistant { command, .. } => match command {
            HassCommand::Assist { .. } => (None, "looks.hassAssist", &MESSAGE_SQUARE),
            HassCommand::Event { event, .. } => (Some(event.clone()), "looks.hassEvent", &ZAP),
            _ => return None,
        },
        Action::Plugin { .. } => return None,
    };
    Some(ActionLook {
        title: titled(name, message),
        icon: Icon::Glyph(glyph),
    })
}

fn titled(name: Option<String>, message: &'static str) -> Title {
    // A name on several lines would run over the icon.
    let name = name.map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "));
    match name.filter(|n| !n.is_empty()) {
        Some(name) => Title::Named(name),
        None => Title::Message(message),
    }
}

fn media(key: MediaKey) -> (&'static str, &'static Glyph) {
    use glyphs::*;
    match key {
        MediaKey::PlayPause => ("looks.media.playPause", &PLAY),
        MediaKey::Next => ("looks.media.next", &SKIP_FORWARD),
        MediaKey::Previous => ("looks.media.previous", &SKIP_BACK),
        MediaKey::VolumeUp => ("looks.media.volumeUp", &VOLUME_2),
        MediaKey::VolumeDown => ("looks.media.volumeDown", &VOLUME_1),
        MediaKey::Mute => ("looks.media.mute", &VOLUME_X),
        MediaKey::BrightnessUp => ("looks.media.brightnessUp", &SUN),
        MediaKey::BrightnessDown => ("looks.media.brightnessDown", &SUN_DIM),
    }
}

fn obs(command: &ObsCommand) -> (Option<&str>, &'static str, &'static Glyph) {
    use glyphs::*;
    match command {
        ObsCommand::Record { .. } => (None, "looks.obs.record", &CIRCLE),
        ObsCommand::RecordPause { .. } => (None, "looks.obs.recordPause", &PAUSE),
        ObsCommand::Stream { .. } => (None, "looks.obs.stream", &RADIO),
        ObsCommand::VirtualCam { .. } => (None, "looks.obs.virtualCam", &VIDEO),
        ObsCommand::ReplayBuffer { .. } => (None, "looks.obs.replayBuffer", &REPEAT),
        ObsCommand::SaveReplay => (None, "looks.obs.saveReplay", &SAVE),
        ObsCommand::StudioMode { .. } => (None, "looks.obs.studioMode", &MONITOR),
        ObsCommand::Transition => (None, "looks.obs.transition", &CLAPPERBOARD),
        ObsCommand::SetTransition { transition, .. } => {
            (Some(transition), "looks.obs.setTransition", &WAND)
        }
        ObsCommand::Screenshot { .. } => (None, "looks.obs.screenshot", &CAMERA),
        ObsCommand::SceneCollection { collection } => {
            (Some(collection), "looks.obs.sceneCollection", &LIBRARY)
        }
        ObsCommand::Profile { profile } => (Some(profile), "looks.obs.profile", &ID_CARD),
        ObsCommand::Scene { scene, .. } => (Some(scene), "looks.obs.scene", &FILM),
        ObsCommand::SourceVisibility { source, .. } => {
            (Some(source), "looks.obs.sourceVisibility", &EYE)
        }
        ObsCommand::Chapter { name } => (Some(name), "looks.obs.chapter", &BOOKMARK),
        ObsCommand::Filter { filter, .. } => {
            (Some(filter), "looks.obs.filter", &SLIDERS_HORIZONTAL)
        }
        ObsCommand::Media { input, .. } => (Some(input), "looks.obs.media", &PLAY),
        ObsCommand::Mute { input, .. } | ObsCommand::Volume { input, .. } => {
            (Some(input), "looks.obs.audio", &AUDIO_LINES)
        }
    }
}

fn opened(path: &str) -> ActionLook {
    let at = Path::new(path);
    let glyph = if at.is_dir() && !is_app(path) {
        &glyphs::FOLDER
    } else if path.is_empty() || is_app(path) {
        &glyphs::APP_WINDOW
    } else {
        &glyphs::FILE
    };
    program(path, "looks.open", glyph)
}

fn closed(path: &str) -> ActionLook {
    program(path, "looks.closeApp", &glyphs::CIRCLE_X)
}

/// The app at `path` by its name and icon; anything else, or an app this computer does not have,
/// by the name of its file and `glyph`.
fn program(path: &str, message: &'static str, glyph: &'static Glyph) -> ActionLook {
    let app = (!path.is_empty())
        .then(|| foreground::app_at(Path::new(path)))
        .flatten();
    let icon = app.as_ref().and_then(|app| foreground::app_icon(&app.id));
    let name = app.map_or_else(|| file_title(path), |app| app.name);
    ActionLook {
        title: titled(Some(name), message),
        icon: icon.map_or(Icon::Glyph(glyph), Icon::App),
    }
}

/// The last part of a path of any system: a synced key may come from another.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or_default()
}

fn is_app(path: &str) -> bool {
    file_name(path).rsplit_once('.').is_some_and(|(_, ext)| {
        APP_EXTENSIONS
            .iter()
            .any(|app| ext.eq_ignore_ascii_case(app))
    })
}

fn file_title(path: &str) -> String {
    if is_app(path) {
        stem(file_name(path))
    } else {
        file_name(path).to_owned()
    }
}

fn stem(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_owned(),
        _ => name.to_owned(),
    }
}

/// `https://www.example.com/path` → `example.com`.
fn site(address: &str) -> Option<String> {
    let url = tauri::Url::parse(address.trim()).ok()?;
    let host = url.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::config::{AssetStore, first_run};

    fn config() -> Config {
        let dir = tempfile::tempdir().unwrap();
        first_run(&AssetStore::open(dir.path().to_path_buf()).unwrap()).unwrap()
    }

    fn look(config: &Config, value: Value) -> Option<ActionLook> {
        action_look(&serde_json::from_value(value).unwrap(), config)
    }

    #[test]
    fn titles_say_what_the_action_knows() {
        let mut config = config();
        let profile = &mut config.profiles[0];
        profile.name = "Work".into();
        profile.pages[0].name = "Two\nlines".into();
        let (profile, page) = (profile.id, profile.pages[0].id);
        for (value, expected) in [
            (json!({ "type": "open_page", "page": page }), "Two lines"),
            (
                json!({ "type": "switch_profile", "profile": profile }),
                "Work",
            ),
            (
                json!({ "type": "open_url", "url": " https://www.example.com:8080/a?b " }),
                "example.com",
            ),
            (
                json!({ "type": "open", "path": "/no/such/Tool.app" }),
                "Tool",
            ),
            (
                json!({ "type": "open", "path": "C:\\no\\such\\Tool.exe" }),
                "Tool",
            ),
            (
                json!({ "type": "close_app", "app": "/no/such/Tool.app" }),
                "Tool",
            ),
            (
                json!({ "type": "play_sound", "sound": "x", "name": "clap.mp3", "volume": 1, "mode": "loop" }),
                "clap",
            ),
            (
                json!({ "type": "obs", "command": { "kind": "scene", "scene": "Game" } }),
                "Game",
            ),
        ] {
            let look = look(&config, value.clone()).unwrap();
            assert_eq!(look.title, Title::Named(expected.into()), "{value}");
        }
    }

    #[test]
    fn titles_name_the_action_while_it_knows_nothing() {
        let config = config();
        for (value, expected) in [
            (json!({ "type": "open_url", "url": "" }), "looks.openUrl"),
            (json!({ "type": "open", "path": "" }), "looks.open"),
            (
                json!({ "type": "hotkey", "keys": { "key": "" } }),
                "looks.hotkey",
            ),
            (
                json!({ "type": "open_page", "page": uuid::Uuid::from_u128(1) }),
                "looks.openPage",
            ),
            // What it types may be private.
            (
                json!({ "type": "type_text", "text": "secret" }),
                "looks.typeText",
            ),
        ] {
            let look = look(&config, value.clone()).unwrap();
            assert_eq!(look.title, Title::Message(expected), "{value}");
        }
    }

    #[test]
    fn every_message_of_an_action_exists() {
        let source = include_str!("action_look.rs");
        let code = source.split("#[cfg(test)]").next().unwrap();
        let keys: Vec<&'static str> = code
            .split('"')
            .filter(|text| text.starts_with("looks.") || text.starts_with("defaults."))
            .collect();
        assert!(keys.len() > 40);
        for key in keys {
            assert_ne!(crate::i18n::text(key), key);
        }
    }

    #[test]
    fn plugins_and_entities_keep_their_own_look() {
        let config = config();
        for value in [
            json!({ "type": "plugin", "action": "com.a.b.c.d", "id": uuid::Uuid::nil() }),
            json!({ "type": "home_assistant", "command": { "kind": "show", "entity": "sensor.a" } }),
        ] {
            assert!(look(&config, value).is_none());
        }
    }
}
