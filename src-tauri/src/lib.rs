mod links;
mod session;

use serde::{Deserialize, Serialize};
use session::{Bounds, SessionStore};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, Submenu};
use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize,
    Url, WebviewUrl, WindowEvent, Wry,
};
use tauri_plugin_window_state::StateFlags;

const HOME_URL: &str = "https://soundcloud.com/";
const MAIN_WINDOW: &str = "main";
const BACKGROUND: &str = "background";
const OVERLAY: &str = "overlay";
const OVERLAY_IDLE_SIZE: f64 = 1.0;
const MINI_WIDTH: f64 = 380.0;
const MINI_HEIGHT: f64 = 96.0;

const MENU_MINI: &str = "mini-player";
const MENU_DARK: &str = "dark-theme";

/// What the SoundCloud page reports about the current track (see inject/page.js).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct PlayerState {
    url: String,
    title: String,
    artist: String,
    artwork: Option<String>,
    playing: bool,
    liked: bool,
    has_track: bool,
    progress: Option<f64>,
}

#[derive(Default)]
struct AppState {
    player: Mutex<PlayerState>,
    /// `Some(normal window bounds)` while the mini player is open.
    mini: Mutex<Option<Bounds>>,
    /// Serializes native window transitions. Menu events and overlay commands
    /// can arrive close together, and changing decorations/size is not atomic.
    mini_transition: Mutex<()>,
}

struct MenuItems {
    mini: CheckMenuItem<Wry>,
    dark: CheckMenuItem<Wry>,
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn set_overlay_bounds(
    app: AppHandle,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    set_overlay_rect(&app, x, y, width, height).map_err(|error| error.to_string())
}

/// Called every time the track, play state or page changes (SoundCloud page only).
#[tauri::command]
fn report_player_state(
    app: AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, AppState>,
    player: PlayerState,
) -> Result<(), String> {
    if webview.label() != BACKGROUND {
        return Err("not allowed".into());
    }

    // Remember the page so the next launch opens it again.
    if let Ok(url) = Url::parse(&player.url) {
        if url.scheme() == "https" && url.host_str() == Some("soundcloud.com") {
            app.state::<SessionStore>()
                .update(|s| s.last_url = Some(url.to_string()));
        }
    }

    let mut current = state.player.lock().unwrap();
    if *current != player {
        *current = player.clone();
        drop(current);
        let _ = app.emit_to(OVERLAY, "player-state", player);
    }
    Ok(())
}

#[tauri::command]
fn get_player_state(state: tauri::State<'_, AppState>) -> PlayerState {
    state.player.lock().unwrap().clone()
}

#[tauri::command]
fn player_control(app: AppHandle, action: String) -> Result<(), String> {
    if !matches!(action.as_str(), "toggle" | "next" | "previous" | "like") {
        return Err(format!("unknown action: {action}"));
    }
    let background = app
        .get_webview(BACKGROUND)
        .ok_or("SoundCloud webview not found")?;
    background
        .eval(format!("window.__scx && window.__scx.control({action:?})"))
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn toggle_mini_player(app: AppHandle) -> Result<(), String> {
    toggle_mini(&app).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_mini_mode(state: tauri::State<'_, AppState>) -> bool {
    state.mini.lock().unwrap().is_some()
}

// ---------------------------------------------------------------------------
// Overlay / mini player
// ---------------------------------------------------------------------------

fn set_overlay_rect(app: &AppHandle, x: f64, y: f64, width: f64, height: f64) -> tauri::Result<()> {
    let Some(overlay) = app.get_webview(OVERLAY) else {
        return Ok(());
    };
    overlay.set_bounds(tauri::Rect {
        position: LogicalPosition::new(
            if x.is_finite() { x } else { 0.0 },
            if y.is_finite() { y } else { 0.0 },
        )
        .into(),
        size: LogicalSize::new(
            if width.is_finite() {
                width.max(OVERLAY_IDLE_SIZE)
            } else {
                OVERLAY_IDLE_SIZE
            },
            if height.is_finite() {
                height.max(OVERLAY_IDLE_SIZE)
            } else {
                OVERLAY_IDLE_SIZE
            },
        )
        .into(),
    })
}

fn main_window(app: &AppHandle) -> tauri::Result<tauri::Window> {
    app.get_window(MAIN_WINDOW)
        .ok_or_else(|| tauri::Error::WindowNotFound)
}

fn set_menu_checked(app: &AppHandle, mini: Option<bool>, dark: Option<bool>) {
    if let Some(items) = app.try_state::<MenuItems>() {
        if let Some(value) = mini {
            let _ = items.mini.set_checked(value);
        }
        if let Some(value) = dark {
            let _ = items.dark.set_checked(value);
        }
    }
}

fn toggle_mini(app: &AppHandle) -> tauri::Result<()> {
    let app_state = app.state::<AppState>();
    let _transition = app_state.mini_transition.lock().unwrap();
    let is_mini = app_state.mini.lock().unwrap().is_some();
    if is_mini {
        exit_mini(app)
    } else {
        let window = main_window(app)?;
        if window.is_fullscreen()? {
            // Leave fullscreen first; macOS animates this, so mini mode is a second press.
            window.set_fullscreen(false)?;
            set_menu_checked(app, Some(false), None);
            return Ok(());
        }
        if window.is_maximized()? {
            window.unmaximize()?;
        }
        let position = window.outer_position()?;
        let size = window.inner_size()?;
        enter_mini(
            app,
            Bounds {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            },
        )
    }
}

/// `normal` is where the window goes back to when the mini player closes.
fn enter_mini(app: &AppHandle, normal: Bounds) -> tauri::Result<()> {
    let window = main_window(app)?;

    window.set_decorations(false)?;
    // Mini mode starts compact, but remains user-resizable. The overlay is
    // resized with the native window in the event handler installed at setup.
    window.set_resizable(true)?;
    window.set_always_on_top(true)?;
    window.set_size(LogicalSize::new(MINI_WIDTH, MINI_HEIGHT))?;

    set_overlay_rect(app, 0.0, 0.0, MINI_WIDTH, MINI_HEIGHT)?;
    if let Some(overlay) = app.get_webview(OVERLAY) {
        // Focus is a convenience; it should not make startup or a mode
        // switch fail when the OS refuses focus-stealing.
        let _ = overlay.set_focus();
    }

    // Commit the logical state only after the native window and overlay have
    // reached mini mode. This prevents a failed platform operation from
    // persisting a mode the user never actually entered.
    *app.state::<AppState>().mini.lock().unwrap() = Some(normal);
    app.state::<SessionStore>()
        .update(|s| s.mini_restore = Some(normal));
    let _ = app.emit_to(OVERLAY, "mini-mode", true);
    set_menu_checked(app, Some(true), None);
    Ok(())
}

fn exit_mini(app: &AppHandle) -> tauri::Result<()> {
    let window = main_window(app)?;
    let normal = *app.state::<AppState>().mini.lock().unwrap();

    window.set_always_on_top(false)?;
    window.set_decorations(true)?;
    window.set_resizable(true)?;
    if let Some(bounds) = normal {
        window.set_size(PhysicalSize::new(bounds.width, bounds.height))?;
        window.set_position(PhysicalPosition::new(bounds.x, bounds.y))?;
    }

    set_overlay_rect(app, 0.0, 0.0, OVERLAY_IDLE_SIZE, OVERLAY_IDLE_SIZE)?;
    if let Some(background) = app.get_webview(BACKGROUND) {
        let _ = background.set_focus();
    }

    *app.state::<AppState>().mini.lock().unwrap() = None;
    app.state::<SessionStore>().update(|s| s.mini_restore = None);
    let _ = app.emit_to(OVERLAY, "mini-mode", false);
    set_menu_checked(app, Some(false), None);
    Ok(())
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

fn page_script(dark: bool) -> String {
    let css = serde_json::to_string(include_str!("inject/dark.css")).expect("css to json");
    include_str!("inject/page.js")
        .replace("__SCX_DARK__", if dark { "true" } else { "false" })
        .replace("__SCX_CSS__", &css)
}

fn toggle_dark(app: &AppHandle) {
    let store = app.state::<SessionStore>();
    store.update(|s| s.dark_theme = !s.dark_theme);
    let dark = store.get().dark_theme;
    if let Some(background) = app.get_webview(BACKGROUND) {
        let _ = background.eval(format!("window.__scx && window.__scx.setDark({dark})"));
    }
    set_menu_checked(app, None, Some(dark));
}

// ---------------------------------------------------------------------------
// Startup
// ---------------------------------------------------------------------------

/// The last SoundCloud page, or the home page.
fn start_url(last_url: Option<&str>) -> Url {
    last_url
        .and_then(|url| Url::parse(url).ok())
        .filter(|url| url.scheme() == "https" && url.host_str() == Some("soundcloud.com"))
        .unwrap_or_else(|| HOME_URL.parse().unwrap())
}

#[cfg(desktop)]
fn build_menu(app: &tauri::App, dark: bool) -> tauri::Result<()> {
    let menu = Menu::default(app.handle())?;
    let mini = CheckMenuItem::with_id(
        app,
        MENU_MINI,
        "Mini Player",
        true,
        false,
        Some("CmdOrCtrl+Shift+M"),
    )?;
    let dark = CheckMenuItem::with_id(
        app,
        MENU_DARK,
        "Dark Theme",
        true,
        dark,
        Some("CmdOrCtrl+Shift+D"),
    )?;
    let player = Submenu::with_items(app, "Player", true, &[&mini, &dark])?;
    menu.append(&player)?;
    app.set_menu(menu)?;
    app.manage(MenuItems { mini, dark });

    app.on_menu_event(|app, event| match event.id().as_ref() {
        MENU_MINI => {
            if let Err(error) = toggle_mini(app) {
                log::warn!("mini player: {error}");
            }
        }
        MENU_DARK => toggle_dark(app),
        _ => {}
    });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(
            // Size, position, maximized and fullscreen. Decorations and visibility
            // are left out because mini mode changes them on purpose.
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    StateFlags::SIZE
                        | StateFlags::POSITION
                        | StateFlags::MAXIMIZED
                        | StateFlags::FULLSCREEN,
                )
                .build(),
        )
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            let session = SessionStore::load(app.handle());
            let saved = session.get();
            app.manage(session);
            app.manage(AppState::default());

            #[cfg(desktop)]
            {
                let window_config = app
                    .config()
                    .app
                    .windows
                    .first()
                    .expect("missing main window config")
                    .clone();
                // The window-state plugin restores size and position as this is built.
                let window =
                    tauri::window::WindowBuilder::from_config(app, &window_config)?.build()?;
                // Keep this explicit because the window is created manually
                // (`create: false`) and must remain resizable after any saved
                // state or mini-mode transition has been applied.
                window.set_resizable(true)?;
                let window_size = window.inner_size()?;
                let origin = LogicalPosition::new(0, 0);

                let nav_app = app.handle().clone();
                let popup_app = app.handle().clone();
                let background = WebviewBuilder::new(
                    BACKGROUND,
                    WebviewUrl::External(start_url(saved.last_url.as_deref())),
                )
                .auto_resize()
                .initialization_script(page_script(saved.dark_theme))
                .on_navigation(move |url| links::allow_navigation(&nav_app, url))
                .on_new_window(move |url, _features| {
                    if links::allow_new_window(&popup_app, &url) {
                        NewWindowResponse::Allow
                    } else {
                        NewWindowResponse::Deny
                    }
                });
                let background = window.add_child(background, origin, window_size)?;

                let overlay = WebviewBuilder::new(OVERLAY, WebviewUrl::App("index.html".into()))
                    .transparent(true);
                window.add_child(
                    overlay,
                    origin,
                    LogicalSize::new(OVERLAY_IDLE_SIZE, OVERLAY_IDLE_SIZE),
                )?;

                let resize_app = app.handle().clone();
                let resize_window = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::Resized(_) = event {
                        let in_mini = resize_app
                            .state::<AppState>()
                            .mini
                            .lock()
                            .map(|state| state.is_some())
                            .unwrap_or(false);
                        if in_mini {
                            if let (Ok(size), Ok(scale)) =
                                (resize_window.inner_size(), resize_window.scale_factor())
                            {
                                let logical = size.to_logical::<f64>(scale);
                                let _ = set_overlay_rect(
                                    &resize_app,
                                    0.0,
                                    0.0,
                                    logical.width,
                                    logical.height,
                                );
                            }
                        }
                    }
                });

                build_menu(app, saved.dark_theme)?;

                // Quit while in mini mode -> reopen in mini mode, with the normal
                // bounds still remembered for when it's closed.
                if let Some(normal) = saved.mini_restore {
                    enter_mini(app.handle(), normal)?;
                } else {
                    background.set_focus()?;
                }
                window.show()?;
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_overlay_bounds,
            report_player_state,
            get_player_state,
            player_control,
            toggle_mini_player,
            get_mini_mode,
        ])
        .run(tauri::generate_context!())
        .expect("error while running");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_url_only_reopens_soundcloud_pages() {
        assert_eq!(
            start_url(Some("https://soundcloud.com/discover")).as_str(),
            "https://soundcloud.com/discover"
        );
        assert_eq!(start_url(Some("https://evil.example/")).as_str(), HOME_URL);
        assert_eq!(start_url(Some("https://secure.soundcloud.com/x")).as_str(), HOME_URL);
        assert_eq!(start_url(None).as_str(), HOME_URL);
    }

    #[test]
    fn page_script_is_filled_in() {
        let script = page_script(true);
        assert!(!script.contains("__SCX_"));
        assert!(script.contains("let dark = true;"));
    }
}
