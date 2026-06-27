use tauri::Manager;

const BACKGROUND_URL: &str = "https://soundcloud.com/";
const OVERLAY_IDLE_SIZE: f64 = 1.0;

#[tauri::command]
fn set_overlay_bounds(
    app: tauri::AppHandle,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let overlay = app
        .get_webview("overlay")
        .ok_or_else(|| "overlay webview not found".to_string())?;

    overlay
        .set_bounds(tauri::Rect {
            position: tauri::LogicalPosition::new(x, y).into(),
            size: tauri::LogicalSize::new(
                width.max(OVERLAY_IDLE_SIZE),
                height.max(OVERLAY_IDLE_SIZE),
            )
            .into(),
        })
        .map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            #[cfg(desktop)]
            {
                let window_config = app
                    .config()
                    .app
                    .windows
                    .first()
                    .expect("missing main window config")
                    .clone();
                let window =
                    tauri::window::WindowBuilder::from_config(app, &window_config)?.build()?;
                let window_size = window.inner_size()?;
                let origin = tauri::LogicalPosition::new(0, 0);

                let background = tauri::webview::WebviewBuilder::new(
                    "background",
                    tauri::WebviewUrl::External(BACKGROUND_URL.parse().unwrap()),
                )
                .auto_resize();
                let background = window.add_child(background, origin, window_size)?;

                let overlay = tauri::webview::WebviewBuilder::new(
                    "overlay",
                    tauri::WebviewUrl::App("index.html".into()),
                )
                .transparent(true);
                window.add_child(
                    overlay,
                    origin,
                    tauri::LogicalSize::new(OVERLAY_IDLE_SIZE, OVERLAY_IDLE_SIZE),
                )?;

                background.set_focus()?;
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![set_overlay_bounds,])
        .run(tauri::generate_context!())
        .expect("error while running");
}
