//! When a key takes the look of its action, and when it keeps the one it has: what the user set
//! is never replaced, only what an earlier action had brought.

use std::io;
use std::mem::discriminant;

use super::action_look::{ActionLook, Icon, Title, action_look};
use super::glyphs::Glyph;
use crate::config::{Action, Appearance, AssetStore, Config, Key, KeyKind, LayerConfig};
use crate::i18n;
use crate::render::{Fit, ImageFormat, VerticalPosition, fit_line};

/// Under the icon, as on the back key of a new page; long titles shrink down to the smallest and
/// are then cut.
const TITLE_SIZE: f32 = 26.0;
const SMALLEST_TITLE: f32 = 18.0;
/// Room left on each side of a title.
const TITLE_MARGIN: f32 = 12.0;
const GLYPH_INSET: f32 = 0.28;
const APP_INSET: f32 = 0.24;

/// Gives a key the look of its action.
pub struct Dresser<'a> {
    pub config: &'a Config,
    pub assets: &'a AssetStore,
    /// Of the key, in pixels of one 196 px tall.
    pub width: f32,
}

/// The action a key takes its look from: what the key is. None on keys that are something else,
/// or that something else draws.
pub fn face(key: &Key) -> Option<&Action> {
    let is_action = matches!(key.kind, None | Some(KeyKind::Action));
    let drawn = key.second_state.is_some()
        || key.appearance.widgets().next().is_some()
        || key
            .actions
            .iter()
            .any(|action| matches!(action, Action::Plugin { .. }));
    key.actions.first().filter(|_| is_action && !drawn)
}

struct Dress {
    /// In every language, as the key may have been made in another; first in the current one.
    titles: Vec<(String, f32)>,
    asset: String,
    glyph: Option<&'static Glyph>,
}

impl Dresser<'_> {
    /// `appearance` after the action of its key goes from `before` to `after`. A key with nothing
    /// on it takes the whole look of its new action, unless it was already blank with an action of
    /// the same type: then the user wants it so.
    pub fn dress(
        &self,
        mut appearance: Appearance,
        before: Option<&Action>,
        after: Option<&Action>,
    ) -> io::Result<Appearance> {
        if before == after {
            return Ok(appearance);
        }
        let new = self.look(after)?;
        if appearance.layers.is_empty() {
            let same_type = before.map(discriminant) == after.map(discriminant);
            if let Some(new) = new.filter(|_| !same_type) {
                appearance.layers = vec![self.image(&new), self.title(&new)];
            }
            return Ok(appearance);
        }
        if let Some(old) = self.look(before)? {
            self.change_icon(&mut appearance.layers, &old, new.as_ref());
            self.change_title(&mut appearance.layers, &old, new.as_ref());
        }
        Ok(appearance)
    }

    fn change_icon(&self, layers: &mut Vec<LayerConfig>, old: &Dress, new: Option<&Dress>) {
        let worn = layers.iter().position(|layer| {
            matches!(layer, LayerConfig::Image { asset, crop: None, .. } if *asset == old.asset)
        });
        let Some(at) = worn else {
            return;
        };
        let Some(new) = new else {
            layers.remove(at);
            return;
        };
        match &mut layers[at] {
            // The colour and the size the user gave to the icon stay.
            LayerConfig::Image { asset, icon, .. }
                if old.glyph.is_some() && new.glyph.is_some() =>
            {
                asset.clone_from(&new.asset);
                *icon = new.icon();
            }
            layer => *layer = self.image(new),
        }
    }

    fn change_title(&self, layers: &mut Vec<LayerConfig>, old: &Dress, new: Option<&Dress>) {
        let worn = layers
            .iter()
            .enumerate()
            .find_map(|(at, layer)| match layer {
                LayerConfig::Text { content, .. } => {
                    let title = old.titles.iter().find(|(title, _)| title == content)?;
                    Some((at, title.1))
                }
                _ => None,
            });
        let Some((at, old_size)) = worn else {
            return;
        };
        let Some(new) = new else {
            layers.remove(at);
            return;
        };
        if let LayerConfig::Text { content, size, .. } = &mut layers[at] {
            let (title, new_size) = &new.titles[0];
            content.clone_from(title);
            if *size == old_size {
                *size = *new_size;
            }
        }
    }

    fn look(&self, action: Option<&Action>) -> io::Result<Option<Dress>> {
        let Some(ActionLook { title, icon }) = action.and_then(|a| action_look(a, self.config))
        else {
            return Ok(None);
        };
        let titles = match title {
            Title::Named(name) => vec![self.fit(&name)],
            Title::Message(key) => i18n::in_every_language(key).map(|t| self.fit(t)).collect(),
        };
        let (asset, glyph) = match icon {
            Icon::Glyph(glyph) => (
                self.assets.put(ImageFormat::Svg, glyph.svg.as_bytes())?,
                Some(glyph),
            ),
            Icon::App(png) => (self.assets.put(ImageFormat::Png, &png)?, None),
        };
        Ok(Some(Dress {
            titles,
            asset,
            glyph,
        }))
    }

    fn fit(&self, title: &str) -> (String, f32) {
        let style = &self.config.preferences.new_keys;
        let largest = style.text_size.min(TITLE_SIZE);
        let sizes = SMALLEST_TITLE.min(largest)..=largest;
        fit_line(
            title,
            style.font_weight,
            sizes,
            self.width - 2.0 * TITLE_MARGIN,
        )
    }

    fn image(&self, dress: &Dress) -> LayerConfig {
        let glyph = dress.glyph.is_some();
        LayerConfig::Image {
            asset: dress.asset.clone(),
            fit: Fit::Contain,
            inset: if glyph { GLYPH_INSET } else { APP_INSET },
            tint: glyph.then_some(self.config.preferences.new_keys.text_color),
            icon: dress.icon(),
            source: None,
            crop: None,
        }
    }

    fn title(&self, dress: &Dress) -> LayerConfig {
        let style = &self.config.preferences.new_keys;
        let (content, size) = dress.titles[0].clone();
        LayerConfig::Text {
            content,
            font_family: style.font_family.clone(),
            font_weight: style.font_weight,
            size,
            color: style.text_color,
            position: VerticalPosition::Bottom,
            outline: None,
        }
    }
}

impl Dress {
    fn icon(&self) -> Option<String> {
        self.glyph.and_then(|glyph| glyph.icon).map(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use tempfile::TempDir;

    use super::*;
    use crate::config::first_run;
    use crate::i18n::Language;
    use crate::render::{Background, Color};

    struct Setup {
        config: Config,
        assets: AssetStore,
        _dir: TempDir,
    }

    fn setup() -> Setup {
        let dir = tempfile::tempdir().unwrap();
        let assets = AssetStore::open(dir.path().to_path_buf()).unwrap();
        let config = first_run(&assets).unwrap();
        Setup {
            config,
            assets,
            _dir: dir,
        }
    }

    impl Setup {
        fn dress(
            &self,
            layers: Vec<LayerConfig>,
            before: Option<&Action>,
            after: Option<&Action>,
        ) -> Vec<LayerConfig> {
            let appearance = Appearance {
                background: Background::Solid {
                    color: Color::BLACK,
                },
                layers,
            };
            let dresser = Dresser {
                config: &self.config,
                assets: &self.assets,
                width: 196.0,
            };
            dresser.dress(appearance, before, after).unwrap().layers
        }

        fn fresh(&self, action: &Action) -> Vec<LayerConfig> {
            self.dress(Vec::new(), None, Some(action))
        }
    }

    fn action(value: Value) -> Action {
        serde_json::from_value(value).unwrap()
    }

    fn url(address: &str) -> Action {
        action(json!({ "type": "open_url", "url": address }))
    }

    fn icon(layers: &[LayerConfig]) -> Option<&str> {
        layers.iter().find_map(|layer| match layer {
            LayerConfig::Image { icon, .. } => icon.as_deref(),
            _ => None,
        })
    }

    fn title(layers: &[LayerConfig]) -> Option<&str> {
        layers.iter().find_map(|layer| match layer {
            LayerConfig::Text { content, .. } => Some(content.as_str()),
            _ => None,
        })
    }

    #[test]
    fn a_blank_key_takes_the_title_and_icon_of_its_action() {
        let setup = setup();
        let layers = setup.fresh(&Action::Home);
        assert_eq!(icon(&layers), Some("lucide:house"));
        assert_eq!(title(&layers), Some(tr!("looks.home")));
    }

    #[test]
    fn what_an_action_brought_goes_with_it() {
        let setup = setup();
        let site = url("https://example.com");
        let layers = setup.dress(setup.fresh(&Action::Home), Some(&Action::Home), Some(&site));
        assert_eq!(layers, setup.fresh(&site));
        assert!(setup.dress(layers, Some(&site), None).is_empty());
    }

    #[test]
    fn what_the_user_set_stays() {
        let setup = setup();
        let mut layers = setup.fresh(&Action::Home);
        let blue = Color::rgb(0, 0, 255);
        for layer in &mut layers {
            match layer {
                LayerConfig::Text { content, .. } => *content = "Mine".into(),
                LayerConfig::Image { tint, .. } => *tint = Some(blue),
                _ => {}
            }
        }
        let layers = setup.dress(layers, Some(&Action::Home), Some(&Action::NextPage));
        assert_eq!(title(&layers), Some("Mine"));
        assert_eq!(icon(&layers), Some("lucide:chevron-right"));
        assert!(matches!(&layers[0], LayerConfig::Image { tint, .. } if *tint == Some(blue)));

        // Nothing is added to a key that has something of its own.
        let only_title = vec![layers[1].clone()];
        assert_eq!(
            setup.dress(only_title.clone(), None, Some(&Action::Home)),
            only_title
        );
    }

    #[test]
    fn a_key_left_blank_stays_so_until_its_action_is_of_another_type() {
        let setup = setup();
        let (one, other) = (url("https://a.example"), url("https://b.example"));
        assert!(setup.dress(Vec::new(), Some(&one), Some(&other)).is_empty());
        assert!(
            !setup
                .dress(Vec::new(), Some(&one), Some(&Action::Home))
                .is_empty()
        );
    }

    #[test]
    fn a_title_made_in_another_language_is_still_the_actions() {
        let setup = setup();
        for (made, now) in [(Language::Es, Language::En), (Language::En, Language::Es)] {
            i18n::set(made);
            let layers = setup.fresh(&Action::NextPage);
            i18n::set(now);
            let layers = setup.dress(layers, Some(&Action::NextPage), Some(&Action::StopSounds));
            assert_eq!(title(&layers), Some(tr!("looks.stopSounds")));
        }
    }

    #[test]
    fn long_titles_shrink_and_are_then_cut() {
        let setup = setup();
        let written = |address| match &setup.fresh(&url(address))[1] {
            LayerConfig::Text { content, size, .. } => (content.clone(), *size),
            _ => panic!("a title"),
        };
        assert_eq!(
            written("https://a.example"),
            ("a.example".into(), TITLE_SIZE)
        );
        let (content, size) = written("https://a-very-long-name-for-a-site.example");
        assert!(content.ends_with('…'), "{content}");
        assert_eq!(size, SMALLEST_TITLE);
    }

    #[test]
    fn only_keys_that_are_their_action_have_a_face() {
        let key = |kind: Option<&str>, layers: Value, actions: Value| -> Key {
            serde_json::from_value(json!({
                "kind": kind,
                "appearance": {
                    "background": { "type": "solid", "color": { "r": 0, "g": 0, "b": 0 } },
                    "layers": layers,
                },
                "actions": actions,
            }))
            .unwrap()
        };
        let home = json!([{ "type": "home" }]);
        for kind in [None, Some("action")] {
            assert_eq!(
                face(&key(kind, json!([]), home.clone())),
                Some(&Action::Home)
            );
        }
        assert_eq!(face(&key(Some("basic"), json!([]), home)), None);
        assert_eq!(face(&key(None, json!([]), json!([]))), None);
        let plugin = json!([
            { "type": "home" },
            { "type": "plugin", "action": "com.a.b.c.d", "id": uuid::Uuid::nil() },
        ]);
        assert_eq!(face(&key(None, json!([]), plugin)), None);
    }
}
