//! A shortcut as the keyboard of each system prints it: `⌃⇧A` on a Mac, `Ctrl+Shift+A` elsewhere.
//! The same as the editor writes it (`lib/actions/keys.ts`).

use crate::config::KeyCombo;

const MAC: bool = cfg!(target_os = "macos");
const SUPER: &str = if cfg!(target_os = "windows") {
    "Win"
} else {
    "Super"
};

pub fn shortcut_label(keys: &KeyCombo) -> String {
    label(keys, MAC)
}

fn label(keys: &KeyCombo, mac: bool) -> String {
    let modifiers = if mac {
        [
            (keys.control, "⌃"),
            (keys.option, "⌥"),
            (keys.shift, "⇧"),
            (keys.command, "⌘"),
        ]
    } else {
        [
            (keys.command, SUPER),
            (keys.control, "Ctrl"),
            (keys.option, "Alt"),
            (keys.shift, tr!("looks.keys.shift")),
        ]
    };
    let key = key_name(&keys.key, mac);
    modifiers
        .into_iter()
        .filter_map(|(held, name)| held.then_some(name))
        .chain([key.as_str()])
        .collect::<Vec<_>>()
        .join(if mac { "" } else { "+" })
}

fn key_name(code: &str, mac: bool) -> String {
    let on_mac = match code {
        "Enter" => "↩",
        "NumpadEnter" => "⌤",
        "Tab" => "⇥",
        "Backspace" => "⌫",
        "Delete" => "⌦",
        "IntlBackslash" => "§",
        "NumLock" => "Clear",
        _ => "",
    };
    if mac && !on_mac.is_empty() {
        return on_mac.into();
    }
    let name = match code {
        "Space" => tr!("looks.keys.space"),
        "Home" => tr!("looks.keys.home"),
        "End" => tr!("looks.keys.end"),
        "PageUp" => tr!("looks.keys.pageUp"),
        "PageDown" => tr!("looks.keys.pageDown"),
        "Enter" => tr!("looks.keys.enter"),
        "NumpadEnter" => tr!("looks.keys.numpadEnter"),
        "Backspace" => tr!("looks.keys.backspace"),
        "Delete" => tr!("looks.keys.delete"),
        "NumLock" => tr!("looks.keys.numLock"),
        "Escape" => "Esc",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backslash" => "\\",
        "Semicolon" => ";",
        "Quote" => "'",
        "Backquote" => "`",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "IntlBackslash" => "<",
        "NumpadDecimal" => "Num .",
        "NumpadMultiply" => "Num *",
        "NumpadAdd" => "Num +",
        "NumpadSubtract" => "Num -",
        "NumpadDivide" => "Num /",
        "NumpadEqual" => "Num =",
        _ => {
            return match code.strip_prefix("Numpad") {
                Some(rest) => format!("Num {rest}"),
                None => code
                    .strip_prefix("Key")
                    .or_else(|| code.strip_prefix("Digit"))
                    .unwrap_or(code)
                    .to_owned(),
            };
        }
    };
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_read_as_each_system_prints_them() {
        let combo = |key: &str| KeyCombo {
            key: key.into(),
            command: false,
            shift: true,
            option: false,
            control: true,
        };
        let shift = tr!("looks.keys.shift");
        assert_eq!(label(&combo("KeyA"), true), "⌃⇧A");
        assert_eq!(label(&combo("KeyA"), false), format!("Ctrl+{shift}+A"));
        assert_eq!(label(&combo("Enter"), true), "⌃⇧↩");
        assert_eq!(
            label(&combo("Enter"), false),
            format!("Ctrl+{shift}+{}", tr!("looks.keys.enter"))
        );
        assert_eq!(
            label(&combo("Numpad7"), false),
            format!("Ctrl+{shift}+Num 7")
        );
    }
}
