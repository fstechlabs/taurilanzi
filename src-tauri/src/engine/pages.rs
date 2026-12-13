//! Pages as the canvas edits them, in the active profile or, for the assistant, in any other.

use std::collections::BTreeMap;

use log::warn;
use uuid::Uuid;

use super::commands::{CommandError, KeySlot, PageChanges};
use super::runtime::{Engine, check_index};
use crate::config::{Action, Key, Page, Position, back_key};
use crate::driver::d200::{COLUMNS, KEY_COUNT, WIDE_KEY};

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
            None => self.profile_mut()?,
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
        let on_screen =
            owner.id == self.config.active_profile && self.navigation.current(owner) == id;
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
            self.show_current_page();
        }
        Ok(())
    }

    pub(super) fn set_home_page(&mut self, id: Uuid) -> Result<(), CommandError> {
        self.owner_mut(id)?.home_page = id;
        self.save()
    }

    /// Swaps with whatever is at the destination, so dropping a key on another never loses one.
    pub(super) fn move_key(&mut self, from: KeySlot, to: KeySlot) -> Result<(), CommandError> {
        check_index(from.index)?;
        check_index(to.index)?;
        if from == to {
            return Ok(());
        }
        self.check_same_profile(from.page, to.page)?;
        let active = self.config.active_profile;
        let profile = self.owner_mut(from.page)?;
        let on_dock = profile.id == active;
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
        let on_screen = self.navigation.current(self.profile()?);
        if on_dock && (on_screen == from.page || on_screen == to.page) {
            self.show_current_page();
        }
        Ok(())
    }

    /// The copy replaces whatever is at the destination and is a key of its own: its plugin
    /// placements get new ids, so the plugin tells it apart from the original.
    pub(super) fn copy_key(&mut self, from: KeySlot, to: KeySlot) -> Result<(), CommandError> {
        check_index(from.index)?;
        check_index(to.index)?;
        if from == to {
            return Ok(());
        }
        self.check_same_profile(from.page, to.page)?;
        let mut copy = self
            .owner(from.page)?
            .page(from.page)
            .and_then(|p| p.keys.get(&from.index))
            .cloned()
            .ok_or(CommandError::EmptyKey(from.index))?;
        Self::renew_plugin_ids(std::iter::once(&mut copy));
        drop_link_to(&mut copy, to.page);
        self.set_key(to.page, to.index, Some(copy))
    }

    /// Copies a key to the free slot of its page nearest to it, of its own shape. When there is
    /// none the copy goes to a new page at `new_page`, in the same place as the original, or next
    /// to the back key the new page comes with if that is where it was.
    pub(super) fn duplicate_key(
        &mut self,
        from: KeySlot,
        new_page: Position,
    ) -> Result<KeySlot, CommandError> {
        check_index(from.index)?;
        let profile = self.owner(from.page)?;
        let page = profile
            .page(from.page)
            .ok_or(CommandError::UnknownPage(from.page))?;
        if !page.keys.contains_key(&from.index) {
            return Err(CommandError::EmptyKey(from.index));
        }
        let (owner, nearest) = (profile.id, nearest_free(page, from.index));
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

    /// Keys move and copy only between pages of one profile.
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

    pub(super) fn show_page(&mut self, id: Uuid) -> Result<(), CommandError> {
        if self.profile()?.page(id).is_none() {
            return Err(CommandError::UnknownPage(id));
        }
        self.navigate(|nav, profile| nav.open(profile, id));
        Ok(())
    }
}

/// Where a new page goes and the id it gets; by default, the active profile and a new id.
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

/// The free slot closest to `index` of the same shape, so a copy never changes size: the wide
/// key has no other. Among equally close ones, those on its row win, then those after it, as one
/// reads.
fn nearest_free(page: &Page, index: u8) -> Option<u8> {
    let free = |i: &u8| !page.keys.contains_key(i);
    if index == WIDE_KEY {
        return Some(WIDE_KEY).filter(free);
    }
    let place = |i: u8| (i32::from(i % COLUMNS), i32::from(i / COLUMNS));
    let (x, y) = place(index);
    (0..KEY_COUNT).filter(free).min_by_key(|&i| {
        let (ix, iy) = place(i);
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

    #[test]
    fn a_duplicate_goes_to_the_nearest_free_slot_on_its_row_first() {
        assert_eq!(nearest_free(&page_with([6]), 6), Some(7));
        assert_eq!(nearest_free(&page_with([6, 7]), 6), Some(5));
        assert_eq!(nearest_free(&page_with([5, 6, 7]), 6), Some(11));
    }

    #[test]
    fn a_duplicate_keeps_its_shape() {
        assert_eq!(nearest_free(&page_with([WIDE_KEY]), WIDE_KEY), None);
        assert_eq!(nearest_free(&page_with(0..KEY_COUNT), 11), None);
    }

    #[test]
    fn a_full_page_has_no_slot_for_a_duplicate() {
        assert_eq!(
            nearest_free(&page_with((0..KEY_COUNT).chain([WIDE_KEY])), 6),
            None
        );
    }
}
