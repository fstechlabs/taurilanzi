//! Ulanzi's plugin protocol: JSON objects with a `cmd`, addressed by the action `uuid`, the `key`
//! as `column_row` and the instance `actionid`. Events go out without `code`: the SDKs drop any
//! message that has one unless it is marked as a request.

use serde_json::{Map, Value, json};

/// Where an instance of an action is, as the plugin knows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Instance {
    /// The action id, five segments or more.
    pub action: String,
    /// Its place in the grid of its dock, `column_row`.
    pub key: String,
    pub actionid: String,
    /// The known dock it is on, which Stream Deck plugins are told; empty when not known.
    pub device: String,
}

/// The dock a key is on and the size it is drawn at, as the events of the key tell plugins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyDock {
    /// The model's name for Ulanzi's plugins.
    pub model: String,
    pub width: u32,
    pub height: u32,
    /// Which dial it is, from the left, when the control is a dial.
    pub dial: Option<u8>,
}

/// Fields of the host's own, which carry what Stream Deck plugins are told and Ulanzi's never see.
const DEVICE_FIELD: &str = "_device";
const SIZE_FIELD: &str = "_size";
const DIAL_FIELD: &str = "_dial";

/// The known dock of an event, if it says.
pub fn device_of(message: &Value) -> Option<String> {
    Some(text(message, DEVICE_FIELD)).filter(|d| !d.is_empty())
}

/// The size of the key of an event, if it says.
pub fn size_of(message: &Value) -> Option<(u32, u32)> {
    let size = message.get(SIZE_FIELD)?;
    let side = |field| {
        size.get(field)?
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
    };
    Some((side("width")?, side("height")?))
}

/// A message as plugins of this protocol get it, without the host's own fields.
pub fn for_plugin(message: &Value) -> Value {
    match message {
        Value::Object(fields) if fields.keys().any(|k| k.starts_with('_')) => Value::Object(
            fields
                .iter()
                .filter(|(k, _)| !k.starts_with('_'))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ),
        _ => message.clone(),
    }
}

pub fn text(message: &Value, field: &str) -> String {
    match message.get(field) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// An event for one instance, as Ulanzi Studio sends it.
pub fn event(cmd: &str, instance: &Instance, extra: Value) -> Value {
    let mut message = Map::new();
    message.insert("cmd".into(), cmd.into());
    message.insert("uuid".into(), instance.action.clone().into());
    message.insert("key".into(), instance.key.clone().into());
    message.insert("actionid".into(), instance.actionid.clone().into());
    if !instance.device.is_empty() {
        message.insert(DEVICE_FIELD.into(), instance.device.clone().into());
    }
    if let Value::Object(fields) = extra {
        message.extend(fields);
    }
    Value::Object(message)
}

/// Which dial an event is about, from the left, if it is about one.
pub fn dial_of(message: &Value) -> Option<u8> {
    message
        .get(DIAL_FIELD)?
        .as_u64()
        .and_then(|v| u8::try_from(v).ok())
}

/// The fields Ulanzi Studio adds to the events of a key or a dial.
pub fn key_fields(param: &Value, dock: &KeyDock) -> Value {
    let mut fields = json!({
        "param": param,
        "controller": if dock.dial.is_some() { "Encoder" } else { "Keypad" },
        "device": dock.model,
        "isInMultiAction": false,
        "multiActionState": -1,
        SIZE_FIELD: { "width": dock.width, "height": dock.height },
    });
    if let Some(dial) = dock.dial {
        fields[DIAL_FIELD] = dial.into();
    }
    fields
}

/// What the host answers to every command; the SDKs ignore it, as it has a `code`.
pub fn ack(cmd: &str) -> Value {
    json!({ "cmd": cmd, "cmdType": "NOTIFY", "code": 0, "param": null })
}

/// The answer to a file or folder dialog: a request, so the SDKs do process it.
pub fn dialog_answer(kind: &str, filter: &str, path: &str) -> Value {
    json!({
        "cmd": "selectdialog",
        "cmdType": "REQUEST",
        "code": 0,
        "type": kind,
        "filter": filter,
        "path": path,
    })
}

/// Ulanzi Studio puts settings in `settings`, but plugins written against other versions read
/// `param` or `payload`: all three carry them.
pub fn with_settings(message: &Value, cmd: &str, settings: Value) -> Value {
    let mut answer = message.clone();
    answer["cmd"] = cmd.into();
    answer["param"] = settings.clone();
    answer["payload"] = settings.clone();
    answer["settings"] = settings;
    answer
}

/// Settings are always an object, even when a plugin never saved any.
pub fn settings_object(value: &Value) -> Value {
    if value.is_object() {
        value.clone()
    } else {
        Value::Object(Map::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance() -> Instance {
        Instance {
            action: "com.a.b.c.act".into(),
            key: "2_1".into(),
            actionid: "id-1".into(),
            device: "dock-1".into(),
        }
    }

    fn d200() -> KeyDock {
        KeyDock {
            model: "D200".into(),
            width: 196,
            height: 196,
            dial: None,
        }
    }

    #[test]
    fn events_address_an_instance_without_a_code() {
        let message = event(
            "keydown",
            &instance(),
            key_fields(&json!({ "n": 1 }), &d200()),
        );
        assert_eq!(device_of(&message).as_deref(), Some("dock-1"));
        assert_eq!(size_of(&message), Some((196, 196)));
        assert_eq!(
            for_plugin(&message),
            json!({
                "cmd": "keydown",
                "uuid": "com.a.b.c.act",
                "key": "2_1",
                "actionid": "id-1",
                "param": { "n": 1 },
                "controller": "Keypad",
                "device": "D200",
                "isInMultiAction": false,
                "multiActionState": -1,
            })
        );
        assert!(message.get("code").is_none());
        assert_eq!(
            for_plugin(&event("setactive", &instance(), Value::Null)),
            json!({ "cmd": "setactive", "uuid": "com.a.b.c.act", "key": "2_1", "actionid": "id-1" })
        );
    }

    #[test]
    fn acks_are_notifications_and_dialog_answers_requests() {
        assert_eq!(
            ack("setTitle"),
            json!({ "cmd": "setTitle", "cmdType": "NOTIFY", "code": 0, "param": null })
        );
        let answer = dialog_answer("file", "png", "/tmp/a.png");
        assert_eq!(answer["cmdType"], "REQUEST");
        assert_eq!(answer["cmd"], "selectdialog");
        assert_eq!(answer["code"], 0);
        assert_eq!(answer["path"], "/tmp/a.png");
        assert_eq!(answer["type"], "file");
        assert_eq!(answer["filter"], "png");
    }

    #[test]
    fn settings_go_in_settings_param_and_payload() {
        let message = json!({ "cmd": "getSettings", "uuid": "com.a.b.c.act", "actionid": "id-1" });
        let answer = with_settings(&message, "didReceiveSettings", json!({ "a": 1 }));
        assert_eq!(answer["cmd"], "didReceiveSettings");
        assert_eq!(answer["uuid"], "com.a.b.c.act");
        assert_eq!(answer["actionid"], "id-1");
        for field in ["settings", "param", "payload"] {
            assert_eq!(answer[field], json!({ "a": 1 }), "{field}");
        }
    }

    #[test]
    fn settings_are_always_an_object() {
        assert_eq!(settings_object(&json!({ "a": 1 })), json!({ "a": 1 }));
        assert_eq!(settings_object(&Value::Null), json!({}));
        assert_eq!(settings_object(&json!([1, 2])), json!({}));
        assert_eq!(settings_object(&json!("text")), json!({}));
    }

    #[test]
    fn text_reads_strings_and_numbers() {
        let message = json!({ "a": "x", "b": 3, "c": true });
        assert_eq!(text(&message, "a"), "x");
        assert_eq!(text(&message, "b"), "3");
        assert_eq!(text(&message, "c"), "");
        assert_eq!(text(&message, "missing"), "");
    }
}
