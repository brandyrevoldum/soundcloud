mod links;
mod session;

use serde::{Deserialize, Serialize};
use session::{Bounds, SessionStore};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize,
    Url, WebviewUrl, WindowEvent, Wry,
};
use tauri_plugin_window_state::StateFlags;

const HOME_URL: &str = "https://soundcloud.com/";
const MAIN_WINDOW: &str = "main";

const MENU_MINI: &str = "mini-player";
const MENU_DARK: &str = "dark-theme";
const BACKGROUND: &str = "background";
const OVERLAY: &str = "overlay";
const OVERLAY_IDLE_SIZE: f64 = 1.0;
const MINI_WIDTH: f64 = 380.0;
const MINI_HEIGHT: f64 = 96.0;
const MENU_SHOW: &str = "show-window";
const MENU_QUIT: &str = "quit-app";
const MENU_PLAY: &str = "play-pause";
const MENU_NEXT: &str = "next-track";
const MENU_PREVIOUS: &str = "previous-track";
const MENU_SHUFFLE: &str = "shuffle";
const MENU_REPEAT: &str = "repeat";
const MENU_AUTO_THEME: &str = "auto-theme";
const MENU_LAUNCH_MINI: &str = "launch-mini";
const MENU_NOTIFICATIONS: &str = "notifications";
const MENU_ACCENT_ORANGE: &str = "accent-orange";
const MENU_ACCENT_PURPLE: &str = "accent-purple";
const MENU_ACCENT_BLUE: &str = "accent-blue";
const MENU_ALWAYS_ON_TOP: &str = "always-on-top";

/// What the SoundCloud page reports about the current track (see inject/page.js).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct QueueItem {
    title: String,
    artist: String,
}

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
    volume: f64,
    shuffle: bool,
    repeat: bool,
    queue: Vec<QueueItem>,
}

#[derive(Default)]
struct AppState {
    player: Mutex<PlayerState>,
    page_ready: Mutex<bool>,
    /// `Some(normal window bounds)` while the mini player is open.
    mini: Mutex<Option<Bounds>>,
    /// Serializes native window transitions. Menu events and overlay commands
    /// can arrive close together, and changing decorations/size is not atomic.
    mini_transition: Mutex<()>,
}

struct MenuItems {
    dark: CheckMenuItem<Wry>,
    auto_theme: CheckMenuItem<Wry>,
    launch_mini: CheckMenuItem<Wry>,
    always_on_top: CheckMenuItem<Wry>,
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
fn report_page_ready(app: AppHandle, webview: tauri::Webview, state: tauri::State<'_, AppState>, ready: bool) -> Result<(), String> {
    if webview.label() != BACKGROUND { return Err("not allowed".into()); }
    *state.page_ready.lock().unwrap() = ready;
    let _ = app.emit_to(OVERLAY, "page-ready", ready);
    if ready { hide_page_overlay(&app); }
    Ok(())
}

#[tauri::command]
fn get_page_ready(state: tauri::State<'_, AppState>) -> bool {
    *state.page_ready.lock().unwrap()
}

#[tauri::command]
fn show_page_error(app: AppHandle) -> Result<(), String> {
    if app.state::<AppState>().mini.lock().unwrap().is_some() { return Ok(()); }
    let window = main_window(&app).map_err(|error| error.to_string())?;
    let size = window.inner_size().map_err(|error| error.to_string())?;
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let logical = size.to_logical::<f64>(scale);
    set_overlay_rect(&app, 0.0, 0.0, logical.width, logical.height).map_err(|error| error.to_string())?;
    let _ = app.emit_to(OVERLAY, "page-error", true);
    Ok(())
}

#[tauri::command]
fn reload_soundcloud(app: AppHandle) -> Result<(), String> {
    *app.state::<AppState>().page_ready.lock().unwrap() = false;
    if let Some(background) = app.get_webview(BACKGROUND) {
        background.reload().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn player_control(app: AppHandle, action: String) -> Result<(), String> {
    if !matches!(action.as_str(), "toggle" | "next" | "previous" | "like" | "shuffle" | "repeat") {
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
fn player_seek(app: AppHandle, progress: f64) -> Result<(), String> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err("seek position must be between 0 and 1".into());
    }
    let background = app.get_webview(BACKGROUND).ok_or("SoundCloud webview not found")?;
    background
        .eval(format!("window.__scx && window.__scx.seek({progress})"))
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn player_volume(app: AppHandle, volume: f64) -> Result<(), String> {
    if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
        return Err("volume must be between 0 and 1".into());
    }
    let background = app.get_webview(BACKGROUND).ok_or("SoundCloud webview not found")?;
    background
        .eval(format!("window.__scx && window.__scx.setVolume({volume})"))
        .map_err(|error| error.to_string())
}

fn menu_player_control(app: &AppHandle, action: &str) {
    if let Err(error) = player_control(app.clone(), action.to_string()) {
        log::warn!("player control {action}: {error}");
    }
}

#[tauri::command]
fn toggle_mini_player(app: AppHandle) -> Result<(), String> {
    toggle_mini(&app).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_mini_mode(state: tauri::State<'_, AppState>) -> bool {
    state.mini.lock().unwrap().is_some()
}

#[tauri::command]
fn get_accent(state: tauri::State<'_, SessionStore>) -> String {
    state.get().accent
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

fn hide_page_overlay(app: &AppHandle) {
    if app.state::<AppState>().mini.lock().unwrap().is_none() {
        let _ = set_overlay_rect(app, 0.0, 0.0, OVERLAY_IDLE_SIZE, OVERLAY_IDLE_SIZE);
        let _ = app.emit_to(OVERLAY, "page-error", false);
    }
}

fn main_window(app: &AppHandle) -> tauri::Result<tauri::Window> {
    // The window is created manually from the config because the child
    // webviews must be attached to it. Prefer the configured label, then the
    // conventional `main` label, and finally the only remaining native window
    // as a defensive fallback. This keeps menu/tray actions working even when
    // a Tauri config migration changes the generated label.
    let configured = app.config().app.windows.first().map(|window| window.label.as_str());
    let window = configured
        .and_then(|label| app.get_window(label))
        .or_else(|| app.get_window(MAIN_WINDOW))
        .or_else(|| app.windows().into_iter().next().map(|(_, window)| window));

    if window.is_none() {
        let labels = app.windows().into_keys().collect::<Vec<_>>().join(", ");
        log::error!("main window not found; available native windows: {labels}");
    }
    window.ok_or(tauri::Error::WindowNotFound)
}

fn set_menu_checked(app: &AppHandle, dark: Option<bool>, auto_theme: Option<bool>, launch_mini: Option<bool>) {
    if let Some(items) = app.try_state::<MenuItems>() {
        if let Some(value) = dark {
            let _ = items.dark.set_checked(value);
        }
        if let Some(value) = auto_theme {
            let _ = items.auto_theme.set_checked(value);
        }
        if let Some(value) = launch_mini {
            let _ = items.launch_mini.set_checked(value);
        }
    }
}

fn toggle_mini(app: &AppHandle) -> tauri::Result<()> {
    let app_state = app.state::<AppState>();
    let _transition = app_state.mini_transition.lock().unwrap();
    let is_mini = app_state.mini.lock().unwrap().is_some();
    log::info!("mini toggle requested (currently_mini={is_mini})");
    if is_mini {
        exit_mini(app)
    } else {
        let window = main_window(app)?;
        if window.is_fullscreen()? {
            // Leave fullscreen first; macOS animates this, so mini mode is a second press.
            window.set_fullscreen(false)?;
            set_menu_checked(app, None, None, None);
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

fn handle_menu_event(app: &AppHandle, id: &str) {
    log::info!("menu event: {id}");
    match id {
        MENU_MINI => {
            if let Err(error) = toggle_mini(app) {
                log::error!("mini player toggle failed: {error}");
            }
        }
        MENU_DARK => toggle_dark(app),
        MENU_AUTO_THEME => toggle_auto_theme(app),
        MENU_LAUNCH_MINI => toggle_launch_mini(app),
        MENU_ALWAYS_ON_TOP => toggle_always_on_top(app),
        MENU_NOTIFICATIONS => toggle_notifications(app),
        MENU_ACCENT_ORANGE => set_accent(app, "#ff5500"),
        MENU_ACCENT_PURPLE => set_accent(app, "#a970ff"),
        MENU_ACCENT_BLUE => set_accent(app, "#4da6ff"),
        MENU_PLAY => menu_player_control(app, "toggle"),
        MENU_PREVIOUS => menu_player_control(app, "previous"),
        MENU_NEXT => menu_player_control(app, "next"),
        MENU_SHUFFLE => menu_player_control(app, "shuffle"),
        MENU_REPEAT => menu_player_control(app, "repeat"),
        _ => {}
    }
}

/// `normal` is where the window goes back to when the mini player closes.
fn enter_mini(app: &AppHandle, normal: Bounds) -> tauri::Result<()> {
    let window = main_window(app)?;

    // These operations are platform-dependent. A failure in one optional
    // window hint must not prevent the overlay/state transition itself.
    if let Err(error) = window.set_decorations(false) { log::warn!("mini decorations: {error}"); }
    // Mini mode starts compact, but remains user-resizable. The overlay is
    // resized with the native window in the event handler installed at setup.
    if let Err(error) = window.set_resizable(true) { log::warn!("mini resizable: {error}"); }
    if let Err(error) = window.set_always_on_top(true) { log::warn!("mini always-on-top: {error}"); }
    if let Err(error) = window.set_size(LogicalSize::new(MINI_WIDTH, MINI_HEIGHT)) { log::warn!("mini size: {error}"); }
    let _ = window.show();
    let _ = window.set_focus();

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
    set_menu_checked(app, None, None, None);
    Ok(())
}

fn exit_mini(app: &AppHandle) -> tauri::Result<()> {
    let window = main_window(app)?;
    let normal = *app.state::<AppState>().mini.lock().unwrap();

    let always_on_top = app.state::<SessionStore>().get().always_on_top;
    if let Err(error) = window.set_always_on_top(always_on_top) { log::warn!("restore always-on-top: {error}"); }
    if let Err(error) = window.set_decorations(true) { log::warn!("restore decorations: {error}"); }
    if let Err(error) = window.set_resizable(true) { log::warn!("restore resizable: {error}"); }
    if let Some(bounds) = normal {
        if let Err(error) = window.set_size(PhysicalSize::new(bounds.width, bounds.height)) { log::warn!("restore size: {error}"); }
        if let Err(error) = window.set_position(PhysicalPosition::new(bounds.x, bounds.y)) { log::warn!("restore position: {error}"); }
    }
    let _ = window.show();

    set_overlay_rect(app, 0.0, 0.0, OVERLAY_IDLE_SIZE, OVERLAY_IDLE_SIZE)?;
    if let Some(background) = app.get_webview(BACKGROUND) {
        let _ = background.set_focus();
    }

    *app.state::<AppState>().mini.lock().unwrap() = None;
    app.state::<SessionStore>().update(|s| s.mini_restore = None);
    let _ = app.emit_to(OVERLAY, "mini-mode", false);
    set_menu_checked(app, None, None, None);
    Ok(())
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

fn page_script(dark: bool, auto_theme: bool, notifications: bool, accent: &str) -> String {
    let css = serde_json::to_string(include_str!("inject/dark.css")).expect("css to json");
    include_str!("inject/page.js")
        .replace("__SCX_DARK__", if dark { "true" } else { "false" })
        .replace("__SCX_AUTO_THEME__", if auto_theme { "true" } else { "false" })
        .replace("__SCX_NOTIFICATIONS__", if notifications { "true" } else { "false" })
        .replace("__SCX_ACCENT__", &serde_json::to_string(accent).expect("accent to json"))
        .replace("__SCX_CSS__", &css)
}

fn toggle_dark(app: &AppHandle) {
    let store = app.state::<SessionStore>();
    store.update(|s| s.dark_theme = !s.dark_theme);
    let dark = store.get().dark_theme;
    if let Some(background) = app.get_webview(BACKGROUND) {
        let _ = background.eval(format!("window.__scx && window.__scx.setDark({dark})"));
    }
    set_menu_checked(app, Some(dark), Some(false), None);
}

fn toggle_auto_theme(app: &AppHandle) {
    let store = app.state::<SessionStore>();
    store.update(|s| s.auto_theme = !s.auto_theme);
    let auto_theme = store.get().auto_theme;
    if let Some(background) = app.get_webview(BACKGROUND) {
        let _ = background.eval(format!("window.__scx && window.__scx.setAutoTheme({auto_theme})"));
    }
    set_menu_checked(app, None, Some(auto_theme), None);
}

fn toggle_launch_mini(app: &AppHandle) {
    let store = app.state::<SessionStore>();
    store.update(|s| s.launch_mini = !s.launch_mini);
    set_menu_checked(app, None, None, Some(store.get().launch_mini));
}

fn toggle_always_on_top(app: &AppHandle) {
    let store = app.state::<SessionStore>();
    store.update(|s| s.always_on_top = !s.always_on_top);
    let enabled = store.get().always_on_top;
    if let Ok(window) = main_window(app) {
        let _ = window.set_always_on_top(enabled);
    }
    if let Some(items) = app.try_state::<MenuItems>() {
        let _ = items.always_on_top.set_checked(enabled);
    }
}

fn toggle_notifications(app: &AppHandle) {
    let store = app.state::<SessionStore>();
    store.update(|s| s.notifications = !s.notifications);
    let enabled = store.get().notifications;
    if let Some(background) = app.get_webview(BACKGROUND) {
        let _ = background.eval(format!("window.__scx && window.__scx.setNotifications({enabled})"));
        if enabled {
            let _ = background.eval("window.__scx && window.__scx.requestNotifications()".to_string());
        }
    }
}

fn set_accent(app: &AppHandle, accent: &str) {
    let store = app.state::<SessionStore>();
    store.update(|s| s.accent = accent.into());
    if let Some(background) = app.get_webview(BACKGROUND) {
        let value = serde_json::to_string(accent).expect("accent to json");
        let _ = background.eval(format!("window.__scx && window.__scx.setAccent({value})"));
    }
    let _ = app.emit_to(OVERLAY, "accent-changed", accent.to_string());
}

fn tray_icon() -> tauri::image::Image<'static> {
    let size = 32u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let dx = x as i32 - 16;
            let dy = y as i32 - 16;
            if dx * dx + dy * dy > 14 * 14 { continue; }
            let i = ((y * size + x) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[255, 85, 0, 255]);
            // A small white SoundCloud-like waveform remains visible at tray size.
            if (y == 13 && (x == 8 || x == 9 || x == 22 || x == 23))
                || (y == 14 && (8..=23).contains(&x))
                || (y == 15 && (10..=21).contains(&x))
                || (y == 16 && (11..=20).contains(&x))
                || (y == 17 && (12..=19).contains(&x))
            {
                rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }
    tauri::image::Image::new_owned(rgba, size, size)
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
fn build_menu(app: &tauri::App, dark: bool, auto_theme: bool, launch_mini: bool, notifications: bool) -> tauri::Result<()> {
    let menu = Menu::default(app.handle())?;
    let mini = MenuItem::with_id(app, MENU_MINI, "Toggle Mini Player", true, Some("CmdOrCtrl+Shift+M"))?;
    let dark = CheckMenuItem::with_id(
        app,
        MENU_DARK,
        "Dark Theme",
        true,
        dark,
        Some("CmdOrCtrl+Shift+D"),
    )?;
    let auto = CheckMenuItem::with_id(app, MENU_AUTO_THEME, "Use System Theme", true, auto_theme, None::<&str>)?;
    let launch = CheckMenuItem::with_id(app, MENU_LAUNCH_MINI, "Start in Mini Player", true, launch_mini, None::<&str>)?;
    let notifications_item = CheckMenuItem::with_id(app, MENU_NOTIFICATIONS, "Track Notifications", true, notifications, None::<&str>)?;
    let always_on_top = CheckMenuItem::with_id(app, MENU_ALWAYS_ON_TOP, "Always on Top", true, false, None::<&str>)?;
    let accent_orange = MenuItem::with_id(app, MENU_ACCENT_ORANGE, "Orange Accent", true, None::<&str>)?;
    let accent_purple = MenuItem::with_id(app, MENU_ACCENT_PURPLE, "Purple Accent", true, None::<&str>)?;
    let accent_blue = MenuItem::with_id(app, MENU_ACCENT_BLUE, "Blue Accent", true, None::<&str>)?;
    let play = MenuItem::with_id(app, MENU_PLAY, "Play / Pause", true, Some("Space"))?;
    let previous = MenuItem::with_id(app, MENU_PREVIOUS, "Previous Track", true, Some("CmdOrCtrl+Left"))?;
    let next = MenuItem::with_id(app, MENU_NEXT, "Next Track", true, Some("CmdOrCtrl+Right"))?;
    let shuffle = MenuItem::with_id(app, MENU_SHUFFLE, "Toggle Shuffle", true, Some("CmdOrCtrl+S"))?;
    let repeat = MenuItem::with_id(app, MENU_REPEAT, "Toggle Repeat", true, Some("CmdOrCtrl+R"))?;
    let player = Submenu::with_items(app, "Player", true, &[&mini, &dark, &auto, &launch, &notifications_item, &always_on_top, &accent_orange, &accent_purple, &accent_blue, &play, &previous, &next, &shuffle, &repeat])?;
    menu.append(&player)?;
    app.set_menu(menu)?;
    app.manage(MenuItems { dark, auto_theme: auto, launch_mini: launch, always_on_top });

    app.on_menu_event(|app, event| handle_menu_event(app, event.id().as_ref()));
    Ok(())
}

#[cfg(desktop)]
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, MENU_SHOW, "Show SoundCloud", true, None::<&str>)?;
    let mini = MenuItem::with_id(app, MENU_MINI, "Toggle Mini Player", true, None::<&str>)?;
    let dark = MenuItem::with_id(app, MENU_DARK, "Toggle Dark Theme", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?;
    let play = MenuItem::with_id(app, MENU_PLAY, "Play / Pause", true, None::<&str>)?;
    let next = MenuItem::with_id(app, MENU_NEXT, "Next Track", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &mini, &play, &next, &dark, &quit])?;
    TrayIconBuilder::with_id("soundcloud-tray")
        .icon(tray_icon())
        .tooltip("SoundCloud")
        .menu(&menu)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            log::info!("tray menu event: {id}");
            match id {
                MENU_SHOW => {
                    if let Ok(window) = main_window(app) {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                MENU_QUIT => app.exit(0),
                // Tauri also forwards tray menu selections to the global
                // application menu listener. Shared actions must therefore be
                // handled there only, otherwise one click toggles twice.
                _ => {}
            }
        })
        .build(app)?;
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
                .initialization_script(page_script(saved.dark_theme, saved.auto_theme, saved.notifications, &saved.accent))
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

                build_menu(app, saved.dark_theme, saved.auto_theme, saved.launch_mini, saved.notifications)?;
                window.set_always_on_top(saved.always_on_top)?;
                if let Some(items) = app.try_state::<MenuItems>() {
                    let _ = items.always_on_top.set_checked(saved.always_on_top);
                }
                build_tray(app)?;

                // Quit while in mini mode -> reopen in mini mode, with the normal
                // bounds still remembered for when it's closed.
                if let Some(normal) = saved.mini_restore.or_else(|| {
                    if saved.launch_mini {
                        let position = window.outer_position().ok()?;
                        let size = window.inner_size().ok()?;
                        Some(Bounds { x: position.x, y: position.y, width: size.width, height: size.height })
                    } else {
                        None
                    }
                }) {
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
            player_seek,
            player_volume,
            get_accent,
            report_page_ready,
            get_page_ready,
            show_page_error,
            reload_soundcloud,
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
        let script = page_script(true, false, true, "#ff5500");
        assert!(!script.contains("__SCX_"));
        assert!(script.contains("let dark = true;"));
    }
}
