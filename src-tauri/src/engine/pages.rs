//! Pages as the canvas edits them, in the active profile or, for the assistant, in any other.

use std::collections::BTreeMap;

use log::warn;
use uuid::Uuid;

use super::commands::{CommandError, KeySlot, PageChanges};
use super::runtime::Engine;
use super::transfer::{actions_mut, keep_switches_to};
use crate::config::{Action, Key, Page, Position, back_key};
use crate::driver::DeviceModel;

/// Where a new page's back key goes.
const BACK_KEY: u8 = 0;
const COPY_OFFSET: f32 = 48.0;
const MAX_NAME: usize = 60;

impl Engine {
    /// New pages come with a back key, so there is always a way out of them.
    pub(super) fn create_page(
        &mut self,
        new: NewPage,
        name: Option<String>,
        position: Position,
    ) -> Result<Uuid, CommandError> {
        if let Some(taken) = new.id.filter(|&id| self.config.id_taken(id)) {
            return Err(CommandError::IdTaken(taken));
        }
        let back = back_key(&self.store.assets, &self.config.preferences.new_keys)?;
        let profile = match new.profile {
            Some(id) => self
                .config
                .profiles
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or(CommandError::UnknownProfile(id))?,
            None => self.focused_profile_mut()?,
        };
        let page = Page {
            id: new.id.unwrap_or_else(Uuid::new_v4),
            name: name
                .map(|n| clean_name(&n))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| trf!("pages.numbered", number = profile.pages.len() + 1)),
            keys: BTreeMap::from([(BACK_KEY, back)]),
            position,
        };
        let id = page.id;
        profile.pages.push(page);
        self.save()?;
        Ok(id)
    }

    pub(super) fn update_page(
        &mut self,
        id: Uuid,
        changes: PageChanges,
    ) -> Result<(), CommandError> {
        let page = self
            .owner_mut(id)?
            .page_mut(id)
            .ok_or(CommandError::UnknownPage(id))?;
        if let Some(name) = changes
            .name
            .map(|n| clean_name(&n))
            .filter(|n| !n.is_empty())
        {
            page.name = name;
        }
        if let Some(position) = changes.position {
            page.position = position;
        }
        self.save()
    }

    /// The copy keeps the keys and their lines, and sits a little below and to the right.
    pub(super) fn duplicate_page(
        &mut self,
        id: Uuid,
        copy_id: Option<Uuid>,
    ) -> Result<Uuid, CommandError> {
        if let Some(taken) = copy_id.filter(|&c| self.config.id_taken(c)) {
            return Err(CommandError::IdTaken(taken));
        }
        let profile = self.owner_mut(id)?;
        let original = profile.page(id).ok_or(CommandError::UnknownPage(id))?;
        let mut copy = Page {
            id: copy_id.unwrap_or_else(Uuid::new_v4),
            name: clean_name(&trf!("pages.copy", name = original.name)),
            keys: original.keys.clone(),
            position: Position {
                x: original.position.x + COPY_OFFSET,
                y: original.position.y + COPY_OFFSET,
            },
        };
        Self::renew_plugin_ids(copy.keys.values_mut());
        let copy_id = copy.id;
        profile.pages.push(copy);
        self.save()?;
        Ok(copy_id)
    }

    /// Lines into the page go with it: keys that led there stop navigating.
    pub(super) fn delete_page(&mut self, id: Uuid) -> Result<(), CommandError> {
        let owner = self.owner(id)?;
        let device = owner.device;
        let on_screen = self.config.is_active(owner.id) && self.navigation.current(owner) == id;
        let profile = self.owner_mut(id)?;
        if profile.home_page == id {
            return Err(CommandError::DeleteHome);
        }
        let before = profile.pages.len();
        profile.pages.retain(|page| page.id != id);
        if profile.pages.len() == before {
            return Err(CommandError::UnknownPage(id));
        }
        for key in profile.pages.iter_mut().flat_map(|p| p.keys.values_mut()) {
            key.actions
                .retain(|action| !matches!(action, Action::OpenPage { page, .. } if *page == id));
        }
        self.save()?;
        self.navigation.forget(id);
        self.save_navigation();
        if on_screen {
            self.show_current_page(device);
        }
        Ok(())
    }

    pub(super) fn set_home_page(&mut self, id: Uuid) -> Result<(), CommandError> {
        self.owner_mut(id)?.home_page = id;
        self.save()
    }

    /// Swaps with whatever is at the destination, so dropping a key on another never loses one.
    pub(super) fn move_key(&mut self, from: KeySlot, to: KeySlot) -> Result<(), CommandError> {
        let device = self
            .config
            .device_of_page(from.page)
            .ok_or(CommandError::UnknownPage(from.page))?;
        if self.config.device_of_page(to.page) != Some(device) {
            return Err(CommandError::OtherDevice);
        }
        self.check_index(device, from.index)?;
        self.check_index(device, to.index)?;
        if from == to {
            return Ok(());
        }
        self.check_same_kind(device, from.index, to.index)?;
        self.check_same_profile(from.page, to.page)?;
        let owner = self.owner(from.page)?.id;
        let on_dock = self.config.is_active(owner);
        let profile = self.owner_mut(from.page)?;
        let Some(mut moving) = profile
            .page_mut(from.page)
            .and_then(|p| p.keys.remove(&from.index))
        else {
            return Ok(());
        };
        let displaced = profile
            .page_mut(to.page)
            .and_then(|p| p.keys.remove(&to.index));
        drop_link_to(&mut moving, to.page);
        if let Some(page) = profile.page_mut(to.page) {
            page.keys.insert(to.index, moving);
        }
        if let Some(mut displaced) = displaced {
            drop_link_to(&mut displaced, from.page);
            if let Some(page) = profile.page_mut(from.page) {
                page.keys.insert(from.index, displaced);
            }
        }
        self.save()?;
        let on_screen = self.current_page_id(device);
        if on_dock && (on_screen == from.page || on_screen == to.page) {
            self.show_current_page(device);
        }
        Ok(())
    }

    /// The copy replaces whatever is at the destination, in any profile of any dock, and is a key
    /// of its own: its plugin placements get new ids, so the plugin tells it apart from the
    /// original. Answers whether it lost actions that lead to pages or profiles out of its reach.
    pub(super) fn copy_key(&mut self, from: KeySlot, to: KeySlot) -> Result<bool, CommandError> {
        let source = self.owner(from.page)?;
        let target = self.owner(to.page)?;
        let (source_device, device) = (source.device, target.device);
        self.check_index(source_device, from.index)?;
        self.check_index(device, to.index)?;
        if from == to {
            return Ok(false);
        }
        let original = source
            .page(from.page)
            .and_then(|p| p.keys.get(&from.index))
            .ok_or(CommandError::EmptyKey(from.index))?;
        if source_device == device {
            self.check_same_kind(device, from.index, to.index)?;
        } else if let (Some(source_model), Some(model)) =
            (self.model_of(source_device), self.model_of(device))
        {
            if !source_model.same_kind_on(from.index, model, to.index) {
                return Err(CommandError::OtherControl);
            }
            if !self.key_runs_on(original, model, to.index) {
                return Err(CommandError::UnsupportedThere);
            }
        }
        let mut copy = original.clone();
        let before = actions_mut(&mut copy).count();
        copy.actions.retain(|action| match action {
            Action::OpenPage { page, .. } => *page != to.page && target.page(*page).is_some(),
            _ => true,
        });
        keep_switches_to(&mut copy, |profile| {
            self.config.profiles_of(device).any(|p| p.id == profile)
        });
        let left_out = actions_mut(&mut copy).count() < before;
        Self::renew_plugin_ids(std::iter::once(&mut copy));
        self.set_key(to.page, to.index, Some(copy))?;
        Ok(left_out)
    }

    /// Copies a key to the free slot of its page nearest to it, of its own shape. When there is
    /// none the copy goes to a new page at `new_page`, in the same place as the original, or next
    /// to the back key the new page comes with if that is where it was.
    pub(super) fn duplicate_key(
        &mut self,
        from: KeySlot,
        new_page: Position,
    ) -> Result<KeySlot, CommandError> {
        let profile = self.owner(from.page)?;
        let device = profile.device;
        self.check_index(device, from.index)?;
        let model = self
            .model_of(device)
            .ok_or(CommandError::UnknownDevice(device))?;
        let page = profile
            .page(from.page)
            .ok_or(CommandError::UnknownPage(from.page))?;
        if !page.keys.contains_key(&from.index) {
            return Err(CommandError::EmptyKey(from.index));
        }
        let (owner, nearest) = (profile.id, nearest_free(model, page, from.index));
        if let Some(index) = nearest {
            let to = KeySlot {
                page: from.page,
                index,
            };
            self.copy_key(from, to)?;
            return Ok(to);
        }
        let before = self.config.profiles.clone();
        let new = NewPage {
            profile: Some(owner),
            id: None,
        };
        let id = self.create_page(new, None, new_page)?;
        let index = if from.index == BACK_KEY {
            BACK_KEY + 1
        } else {
            from.index
        };
        let to = KeySlot { page: id, index };
        if let Err(err) = self.copy_key(from, to) {
            // The page was only there for the copy.
            self.config.profiles = before;
            if let Err(save) = self.save() {
                warn!("could not remove the page made for a copy that failed: {save}");
            }
            return Err(err);
        }
        Ok(to)
    }

    /// A key only goes onto a key, a dial onto a dial and a page button onto a page button.
    fn check_same_kind(&self, device: Uuid, from: u8, to: u8) -> Result<(), CommandError> {
        match self.model_of(device) {
            Some(model) if !model.same_kind(from, to) => Err(CommandError::OtherControl),
            _ => Ok(()),
        }
    }

    /// Keys move only between pages of one profile.
    fn check_same_profile(&self, from: Uuid, to: Uuid) -> Result<(), CommandError> {
        let profile = self.owner(from)?;
        if profile.page(to).is_some() {
            return Ok(());
        }
        Err(match self.config.page_owner(to) {
            Some(_) => CommandError::OtherProfile(to),
            None => CommandError::UnknownPage(to),
        })
    }

    /// Shows a page on its dock, with its profile if the dock showed another.
    pub(super) fn show_page(&mut self, id: Uuid) -> Result<(), CommandError> {
        let owner = self.owner(id)?;
        let (profile, device) = (owner.id, owner.device);
        if !self.config.is_active(profile) {
            self.set_profile(profile)?;
        }
        self.navigate(device, |nav, profile| nav.open(profile, id));
        Ok(())
    }
}

/// Where a new page goes and the id it gets; by default, the focused dock's profile and a new id.
#[derive(Debug, Clone, Copy, Default)]
pub struct NewPage {
    pub profile: Option<Uuid>,
    pub id: Option<Uuid>,
}

/// A key moved onto the page it leads to would lead nowhere.
fn drop_link_to(key: &mut Key, page: Uuid) {
    key.actions.retain(
        |action| !matches!(action, Action::OpenPage { page: target, .. } if *target == page),
    );
}

/// The free control closest to `index` of the same shape, so a copy never changes size: a wide
/// key has no other, a dial only goes on a dial and a page button on the other one. Among equally close ones, those on its row win,
/// then those after it, as one reads.
fn nearest_free(model: &DeviceModel, page: &Page, index: u8) -> Option<u8> {
    let cell = |i: u8| {
        model.control(i).map_or((0, 0), |c| {
            (i32::from(c.cell.column), i32::from(c.cell.row))
        })
    };
    let (x, y) = cell(index);
    model
        .indexes()
        .filter(|&i| model.same_kind(i, index) && model.image_size(i) == model.image_size(index))
        .filter(|i| !page.keys.contains_key(i))
        .min_by_key(|&i| {
            let (ix, iy) = cell(i);
            let (dx, dy) = (ix - x, iy - y);
            (dx * dx + dy * dy, dy.abs(), i < index, i)
        })
}

fn clean_name(name: &str) -> String {
    name.trim().chars().take(MAX_NAME).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Appearance;
    use crate::driver::ulanzi::{KEY_COUNT, WIDE_KEY};
    use crate::render::{Background, Color};

    #[test]
    fn moving_a_key_onto_its_target_drops_the_line() {
        let (here, there) = (Uuid::new_v4(), Uuid::new_v4());
        let mut key = Key {
            kind: None,
            appearance: Appearance {
                background: Background::Solid {
                    color: Color::BLACK,
                },
                layers: Vec::new(),
            },
            actions: vec![
                Action::OpenPage {
                    page: there,
                    waypoints: vec![Position { x: 10.0, y: 20.0 }],
                },
                Action::OpenUrl {
                    url: "https://example.com".into(),
                },
            ],
            double_press: Vec::new(),
            long_press: Vec::new(),
            second_state: None,
            turns: None,
        };
        drop_link_to(&mut key, here);
        assert_eq!(key.actions.len(), 2, "lines elsewhere stay");
        drop_link_to(&mut key, there);
        assert!(matches!(key.actions[..], [Action::OpenUrl { .. }]));
    }

    fn empty_key() -> Key {
        Key {
            kind: None,
            appearance: Appearance {
                background: Background::Solid {
                    color: Color::BLACK,
                },
                layers: Vec::new(),
            },
            actions: Vec::new(),
            double_press: Vec::new(),
            long_press: Vec::new(),
            second_state: None,
            turns: None,
        }
    }

    fn page_with(keys: impl IntoIterator<Item = u8>) -> Page {
        Page {
            id: Uuid::new_v4(),
            name: "Página".into(),
            keys: keys.into_iter().map(|i| (i, empty_key())).collect(),
            position: Position::default(),
        }
    }

    fn model(id: &str) -> &'static DeviceModel {
        crate::driver::model(id).unwrap()
    }

    #[test]
    fn a_duplicate_goes_to_the_nearest_free_slot_on_its_row_first() {
        let d200 = model("ulanzi.d200");
        assert_eq!(nearest_free(d200, &page_with([6]), 6), Some(7));
        assert_eq!(nearest_free(d200, &page_with([6, 7]), 6), Some(5));
        assert_eq!(nearest_free(d200, &page_with([5, 6, 7]), 6), Some(11));
    }

    #[test]
    fn a_duplicate_keeps_its_shape() {
        let d200 = model("ulanzi.d200");
        assert_eq!(nearest_free(d200, &page_with([WIDE_KEY]), WIDE_KEY), None);
        assert_eq!(nearest_free(d200, &page_with(0..KEY_COUNT), 11), None);
        let d200x = model("ulanzi.d200x");
        assert_eq!(
            nearest_free(d200x, &page_with([17]), 17),
            Some(18),
            "a dial goes on a dial"
        );
        assert_eq!(nearest_free(d200x, &page_with([17, 18, 19]), 17), None);
        assert_eq!(
            nearest_free(d200x, &page_with([15]), 15),
            Some(16),
            "a page button goes on the other one"
        );
        assert_eq!(nearest_free(d200x, &page_with([15, 16]), 15), None);
    }

    #[test]
    fn a_full_page_has_no_slot_for_a_duplicate() {
        assert_eq!(
            nearest_free(
                model("ulanzi.d200"),
                &page_with((0..KEY_COUNT).chain([WIDE_KEY])),
                6
            ),
            None
        );
    }
}
