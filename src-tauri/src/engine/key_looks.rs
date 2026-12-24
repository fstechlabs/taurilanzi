//! The look a key gets from its action, for the editor while a key is set up and for the assistant
//! as it writes one.

use super::commands::{CommandError, KeySlot};
use super::runtime::Engine;
use crate::config::{Action, Appearance, Key};
use crate::looks::{Dresser, face};
use crate::render::DESIGN_HEIGHT;

impl Engine {
    pub(super) fn dress_key(
        &self,
        slot: KeySlot,
        appearance: Appearance,
        before: Option<&Action>,
        after: Option<&Action>,
    ) -> Result<Appearance, CommandError> {
        let device = self
            .config
            .device_of_page(slot.page)
            .ok_or(CommandError::UnknownPage(slot.page))?;
        let width = match self.model_of(device) {
            Some(model) => match model.image_size(slot.index) {
                Some(size) => size.width as f32 * DESIGN_HEIGHT / size.height as f32,
                None => return Ok(appearance),
            },
            None => DESIGN_HEIGHT,
        };
        let dresser = Dresser {
            config: &self.config,
            assets: &self.store.assets,
            width,
        };
        Ok(dresser.dress(appearance, before, after)?)
    }

    /// `key` as it goes in `slot`, instead of the one there now.
    pub(super) fn dressed(&self, slot: KeySlot, mut key: Key) -> Result<Key, CommandError> {
        let Some(after) = face(&key) else {
            return Ok(key);
        };
        let before = self
            .owner(slot.page)?
            .page(slot.page)
            .and_then(|page| page.keys.get(&slot.index))
            .and_then(face);
        key.appearance = self.dress_key(slot, key.appearance.clone(), before, Some(after))?;
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use crate::config::{Action, FIRST_DOCK, LayerConfig, MediaKey};
    use crate::engine::commands::Change;
    use crate::engine::test_engine::{engine, key, profile};

    #[test]
    fn keys_an_assistant_writes_take_the_look_of_their_action() {
        let profile = profile("P", FIRST_DOCK);
        let page = profile.home_page;
        let mut setup = engine(Vec::new(), vec![profile]);
        let mut write = |key| {
            let change = Change::SetKey {
                page,
                index: 0,
                key: Some(key),
            };
            setup.engine.apply(vec![change]).unwrap();
            setup.engine.config.profiles[0].pages[0].keys[&0].clone()
        };
        let title = |key: &crate::config::Key| match &key.appearance.layers[..] {
            [LayerConfig::Image { .. }, LayerConfig::Text { content, .. }] => content.clone(),
            layers => panic!("an icon and a title, not {layers:?}"),
        };

        let mut written = write(key(vec![Action::Home]));
        assert_eq!(title(&written), tr!("looks.home"));

        written.actions = vec![Action::Media {
            key: MediaKey::Mute,
        }];
        assert_eq!(title(&write(written)), tr!("looks.media.mute"));
    }
}
