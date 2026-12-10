fn main() {
    // Declaring the app's own commands makes Tauri generate a permission for
    // each one, so capabilities can grant them per webview (the SoundCloud page
    // only gets `report_player_state`; the overlay gets the rest).
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "set_overlay_bounds",
            "report_player_state",
            "get_player_state",
            "player_control",
            "player_seek",
            "player_volume",
            "get_accent",
            "report_page_ready",
            "get_page_ready",
            "show_page_error",
            "reload_soundcloud",
            "toggle_mini_player",
            "get_mini_mode",
        ]),
    ))
    .expect("failed to run tauri-build");
}
