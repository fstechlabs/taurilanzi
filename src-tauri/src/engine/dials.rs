//! Dials: a turn runs the actions of its way once per step, a press runs the dial's actions, and
//! a plugin on the dial hears every turn, press and release instead of a run.

use serde_json::{Value, json};
use uuid::Uuid;

use super::commands::{CommandError, KeySlot};
use super::plugins::plugin_action;
use super::runtime::Engine;
use crate::config::{Action, Key};
use crate::driver::DialInput;
use crate::plugins::{event, key_fields, settings_object};

impl Engine {
    /// What a dial of `page` does with `input`, whether the dock or the editor turned it.
    pub(super) fn use_dial(&mut self, page: Uuid, index: u8, input: DialInput) {
        let Some(key) = self
            .config
            .page_owner(page)
            .and_then(|profile| profile.page(page))
            .and_then(|p| p.keys.get(&index))
            .cloned()
        else {
            return;
        };
        self.plugin_dial(page, index, &key, input);
        let slot = KeySlot { page, index };
        let own = |list: &[Action]| -> Vec<Action> {
            list.iter()
                .filter(|a| !matches!(a, Action::Plugin { .. }))
                .cloned()
                .collect()
        };
        match input {
            DialInput::Press => self.run_actions(own(&key.actions), slot),
            DialInput::Release => {}
            DialInput::Turn { steps } => {
                let turns = key.turns.unwrap_or_default();
                let list = if steps < 0 { turns.left } else { turns.right };
                for _ in 0..steps.unsigned_abs() {
                    self.run_actions(own(&list), slot);
                }
            }
        }
    }

    /// The editor's stand-in for a dial of a dock that is not at hand: a press is a press and a
    /// release, as the dial sends them together.
    pub(super) fn try_dial(
        &mut self,
        page: Uuid,
        index: u8,
        input: DialInput,
    ) -> Result<(), CommandError> {
        let device = self
            .config
            .device_of_page(page)
            .ok_or(CommandError::UnknownPage(page))?;
        if !self.model_of(device).is_some_and(|m| m.is_dial(index)) {
            return Err(CommandError::InvalidKey(index));
        }
        self.use_dial(page, index, input);
        if input == DialInput::Press {
            self.use_dial(page, index, DialInput::Release);
        }
        Ok(())
    }

    /// Ulanzi's plugins hear `dialdown`, `dialup` and one `dialrotate` per step; the hub tells
    /// Stream Deck plugins `dialDown`, `dialUp` and `dialRotate`.
    fn plugin_dial(&self, page: Uuid, index: u8, key: &Key, input: DialInput) {
        let Some(host) = self.plugin_keys.host() else {
            return;
        };
        let Some((action, id, settings)) = plugin_action(key) else {
            return;
        };
        let (instance, dock) = self.placement(action, page, index, id);
        let fields = key_fields(&settings_object(settings), &dock);
        let plugin = host.plugin_id(action);
        let send = |cmd: &str, fields: Value| {
            host.to_main(&plugin, &event(cmd, &instance, fields));
        };
        match input {
            DialInput::Press => send("dialdown", fields),
            DialInput::Release => send("dialup", fields),
            DialInput::Turn { steps } => {
                let way = if steps < 0 { "left" } else { "right" };
                for _ in 0..steps.unsigned_abs() {
                    let mut fields = fields.clone();
                    fields["rotateEvent"] = json!(way);
                    send("dialrotate", fields);
                }
            }
        }
    }
}
