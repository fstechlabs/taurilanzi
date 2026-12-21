//! What plugins ask of the desktop, done with Tauri: messages for the UI, their own windows, file
//! dialogs, the hidden pages that run plugins made of HTML and the window of their inspectors.

use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::window::Color;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use tauri_specta::Event;

use crate::ipc::PluginToast;
use crate::plugins::Desktop;

pub struct TauriDesktop {
    app: AppHandle,
}

impl TauriDesktop {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

/// Window labels only take letters, digits and a few signs.
fn label(prefix: &str, id: &str) -> String {
    let clean: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("{prefix}-{clean}")
}

fn parse(url: &str) -> Option<tauri::Url> {
    url.parse().ok()
}

/// Pages of plugins open windows of their own with `window.open`, as property inspectors do to
/// pick from long lists, and answer through `window.opener`: those open as the Stream Deck opens
/// them. Any other address goes to the browser.
pub fn new_window_handler(
    app: AppHandle,
) -> impl Fn(tauri::Url, NewWindowFeatures) -> NewWindowResponse<tauri::Wry> + Send + 'static {
    move |url, features| {
        if !plugin_page(&url) {
            if url.scheme() == "https"
                && let Err(err) = crate::actions::open_web(url.as_str())
            {
                log::warn!("could not open a link of a plugin's page in the browser: {err}");
            }
            return NewWindowResponse::Deny;
        }
        let label = label("plugin-popup", &uuid::Uuid::new_v4().simple().to_string());
        let built = WebviewWindowBuilder::new(
            &app,
            label,
            WebviewUrl::External("about:blank".parse().expect("a valid address")),
        )
        .title("")
        .inner_size(520.0, 640.0)
        .center()
        .window_features(features)
        .on_document_title_changed(|window, title| {
            let _ = window.set_title(&title);
        })
        .build();
        match built {
            Ok(window) => {
                // Over the inspector that floats, which would cover it otherwise.
                #[cfg(all(target_os = "macos", not(feature = "e2e")))]
                if app.get_webview_window(INSPECTOR).is_some() {
                    crate::window::float_over_app(&window);
                }
                NewWindowResponse::Create { window }
            }
            Err(err) => {
                log::warn!("could not open the window of a plugin: {err}");
                NewWindowResponse::Deny
            }
        }
    }
}

/// What the plugin host serves: `http://127.0.0.1:<port>/plugins/…`.
pub fn plugin_page(url: &tauri::Url) -> bool {
    url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1" | "localhost"))
        && url.path().starts_with("/plugins/")
}

/// A page the plugin host listening on `port` serves, which is all the inspector window opens.
pub fn inspector_page(url: &str, port: u16) -> Option<tauri::Url> {
    parse(url).filter(|page| plugin_page(page) && page.port() == Some(port))
}

/// The window of the property inspector being shown, one at a time as in Ulanzi Studio.
pub const INSPECTOR: &str = "inspector";
/// The card of the app's dialogs, which the theme of Ulanzi's pages leaves showing through.
const CARD: Color = Color(0x17, 0x17, 0x17, 0xff);
/// Stream Dock shows these pages as they are, over its own grey, in a column this wide.
const STREAM_DOCK_GREY: Color = Color(0x2d, 0x2d, 0x2d, 0xff);
const STREAM_DOCK_WIDTH: f64 = 430.0;
const WIDTH: f64 = 600.0;
const HEIGHT: f64 = 640.0;

/// Shows the property inspector of an action, or moves the one open to it. It is the top page of
/// its window, as the plugin's own main page is of its hidden one: browsers keep apart what a page
/// stores (IndexedDB, localStorage) when it is framed by another site, and plugins share those
/// between their main page and their inspectors.
pub fn open_inspector(
    app: &AppHandle,
    url: tauri::Url,
    title: &str,
    stream_deck: bool,
) -> tauri::Result<()> {
    let background = if stream_deck { STREAM_DOCK_GREY } else { CARD };
    if let Some(window) = app.get_webview_window(INSPECTOR) {
        window.set_background_color(Some(background))?;
        window.set_title(title)?;
        window.navigate(url)?;
        let _ = window.unminimize();
        window.show()?;
        // Test windows never take the focus from whatever the user is working on.
        if cfg!(feature = "e2e") {
            return Ok(());
        }
        return window.set_focus();
    }
    let width = if stream_deck {
        STREAM_DOCK_WIDTH
    } else {
        WIDTH
    };
    let builder = WebviewWindowBuilder::new(app, INSPECTOR, WebviewUrl::External(url))
        .title(title)
        .inner_size(width, HEIGHT)
        .min_inner_size(320.0, 240.0)
        .background_color(background)
        .on_new_window(new_window_handler(app.clone()));
    // Like the main window of the tests: behind the user's windows, without the focus.
    #[cfg(feature = "e2e")]
    let builder = builder
        .background_throttling(BackgroundThrottlingPolicy::Disabled)
        .focused(false)
        .always_on_bottom(true);
    let mut builder = builder;
    match app.get_webview_window(crate::window::MAIN) {
        Some(main) => {
            if let Some((x, y)) = centered_over(&main, width, HEIGHT) {
                builder = builder.position(x, y);
            }
            #[cfg(not(target_os = "macos"))]
            {
                builder = builder.parent(&main)?;
            }
        }
        None => builder = builder.center(),
    }
    let _window = builder.build()?;
    #[cfg(all(target_os = "macos", not(feature = "e2e")))]
    crate::window::float_over_app(&_window);
    #[cfg(all(target_os = "macos", feature = "e2e"))]
    crate::window::keep_drawing_when_covered(&_window);
    Ok(())
}

pub fn close_inspector(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(INSPECTOR) {
        let _ = window.destroy();
    }
}

fn centered_over(main: &tauri::WebviewWindow, width: f64, height: f64) -> Option<(f64, f64)> {
    let scale = main.scale_factor().ok()?;
    let at = main.outer_position().ok()?.to_logical::<f64>(scale);
    let size = main.outer_size().ok()?.to_logical::<f64>(scale);
    Some((
        at.x + (size.width - width) / 2.0,
        at.y + (size.height - height) / 2.0,
    ))
}

impl Desktop for TauriDesktop {
    fn toast(&self, plugin: &str, message: &str) {
        let toast = PluginToast {
            plugin: plugin.to_owned(),
            message: message.to_owned(),
        };
        if let Err(err) = toast.emit(&self.app) {
            log::warn!("could not show a message of {plugin}: {err}");
        }
    }

    fn open_view(&self, url: &str, width: f64, height: f64) {
        let Some(parsed) = parse(url) else {
            return;
        };
        let label = label("plugin-view", &uuid::Uuid::new_v4().simple().to_string());
        let built = WebviewWindowBuilder::new(&self.app, label, WebviewUrl::External(parsed))
            .title("")
            .inner_size(width.max(120.0), height.max(80.0))
            .center()
            .resizable(true)
            .build();
        if let Err(err) = built {
            log::warn!("could not open the window of a plugin: {err}");
        }
    }

    fn select(&self, kind: &str, filter: &str) -> Option<String> {
        let mut dialog = self.app.dialog().file();
        if kind == "folder" {
            return dialog.blocking_pick_folder().map(|p| p.to_string());
        }
        if let Some((name, extensions)) = qt_filter(filter) {
            let extensions: Vec<&str> = extensions.iter().map(String::as_str).collect();
            dialog = dialog.add_filter(name, &extensions);
        }
        dialog.blocking_pick_file().map(|p| p.to_string())
    }

    fn run_page(&self, plugin: &str, url: &str) {
        let Some(parsed) = parse(url) else {
            return;
        };
        self.stop_page(plugin);
        let built = WebviewWindowBuilder::new(
            &self.app,
            label("plugin", plugin),
            WebviewUrl::External(parsed),
        )
        .title(plugin)
        .visible(false)
        .focused(false)
        .skip_taskbar(true)
        .inner_size(400.0, 300.0)
        .background_throttling(BackgroundThrottlingPolicy::Disabled)
        .on_new_window(new_window_handler(self.app.clone()))
        .build();
        match built {
            #[cfg(target_os = "macos")]
            Ok(window) => crate::window::keep_drawing_when_covered(&window),
            #[cfg(not(target_os = "macos"))]
            Ok(_) => {}
            Err(err) => log::warn!("could not run plugin {plugin}: {err}"),
        }
    }

    fn stop_page(&self, plugin: &str) {
        if let Some(window) = self.app.get_webview_window(&label("plugin", plugin)) {
            let _ = window.destroy();
        }
    }
}

/// A Qt style filter, `image(*.png *.jpg)`, as a name and its extensions.
fn qt_filter(filter: &str) -> Option<(String, Vec<String>)> {
    let (name, rest) = filter.split_once('(')?;
    let extensions: Vec<String> = rest
        .trim_end_matches(')')
        .split_whitespace()
        .filter_map(|p| p.strip_prefix("*."))
        .map(str::to_owned)
        .collect();
    (!extensions.is_empty()).then(|| (name.trim().to_owned(), extensions))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_of_the_plugin_host_open_in_a_window_of_their_own() {
        let page = |url: &str| plugin_page(&url.parse().unwrap());
        assert!(page(
            "http://127.0.0.1:3906/plugins/com.a.sdPlugin/picker.html"
        ));
        assert!(page(
            "http://localhost:3906/plugins/com.a.sdPlugin/picker.html?x=1"
        ));
        assert!(!page("http://127.0.0.1:3906/__taurilanzi/log"));
        assert!(!page("https://127.0.0.1:3906/plugins/a.html"));
        assert!(!page("http://evil.example/plugins/a.html"));
        assert!(!page("https://github.com/a/b"));
    }

    #[test]
    fn the_inspector_window_opens_pages_of_this_host_alone() {
        let page = "http://127.0.0.1:3906/plugins/com.a.ulanziPlugin/inspector.html?uuid=a";
        assert_eq!(
            inspector_page(page, 3906).map(String::from),
            Some(page.to_owned())
        );
        assert!(inspector_page(page, 3907).is_none());
        assert!(
            inspector_page("http://127.0.0.1/plugins/com.a.ulanziPlugin/a.html", 3906).is_none()
        );
        assert!(inspector_page("http://127.0.0.1:3906/__taurilanzi/log", 3906).is_none());
        assert!(inspector_page("https://example.com:3906/plugins/a.html", 3906).is_none());
        assert!(inspector_page("not an address", 3906).is_none());
    }
}
