//! Icons for the actions of the app: Lucide's (ISC license, next to them), the same the editor's
//! catalog shows. Built in, so a key gets its icon without a connection.

/// An icon drawn in one colour, `currentColor`, which the key tints.
#[derive(Debug, PartialEq, Eq)]
pub struct Glyph {
    /// Its Iconify key, so the editor shows it as one picked there.
    pub icon: Option<&'static str>,
    pub svg: &'static str,
}

macro_rules! glyphs {
    ($($name:ident = $file:literal,)*) => {
        $(pub static $name: Glyph = Glyph {
            icon: Some(concat!("lucide:", $file)),
            svg: include_str!(concat!("../../assets/action-icons/", $file, ".svg")),
        };)*
    };
}

glyphs! {
    APP_WINDOW = "app-window",
    ARROW_RIGHT = "arrow-right",
    AUDIO_LINES = "audio-lines",
    BOOKMARK = "bookmark",
    CAMERA = "camera",
    CHEVRON_LEFT = "chevron-left",
    CHEVRON_RIGHT = "chevron-right",
    CHEVRONS_LEFT = "chevrons-left",
    CHEVRONS_RIGHT = "chevrons-right",
    CIRCLE = "circle",
    CIRCLE_STOP = "circle-stop",
    CIRCLE_X = "circle-x",
    CLAPPERBOARD = "clapperboard",
    EYE = "eye",
    FILE = "file",
    FILM = "film",
    FOLDER = "folder",
    GLOBE = "globe",
    HOUSE = "house",
    ID_CARD = "id-card",
    KEYBOARD = "keyboard",
    LIBRARY = "library",
    MESSAGE_SQUARE = "message-square",
    MONITOR = "monitor",
    MUSIC = "music",
    PAUSE = "pause",
    PLAY = "play",
    RADIO = "radio",
    REPEAT = "repeat",
    SAVE = "save",
    SHUFFLE = "shuffle",
    SKIP_BACK = "skip-back",
    SKIP_FORWARD = "skip-forward",
    SLIDERS_HORIZONTAL = "sliders-horizontal",
    SUN = "sun",
    SUN_DIM = "sun-dim",
    TIMER_RESET = "timer-reset",
    TYPE = "type",
    USER_ROUND = "user-round",
    VIDEO = "video",
    VOLUME_1 = "volume-1",
    VOLUME_2 = "volume-2",
    VOLUME_X = "volume-x",
    WAND = "wand",
    WEBHOOK = "webhook",
    ZAP = "zap",
}

/// The arrow of the back key every new page comes with.
pub static BACK: Glyph = Glyph {
    icon: None,
    svg: crate::config::BACK_ICON,
};
