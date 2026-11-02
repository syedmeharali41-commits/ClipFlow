mod classifier;
mod clipboard;
mod commands;
mod db;
mod model;
mod paste;
mod settings;
mod state;
mod transfer;
mod windows;

use state::RuntimeState;
use std::sync::Arc;
use tauri::{Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "clipflow_lib=info,warn".into()),
        )
        .try_init();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Err(error) = windows::open_library(app) { tracing::error!(%error, "Could not open existing instance"); }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--autostart"])))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_window_state::Builder::default()
            .with_state_flags(tauri_plugin_window_state::StateFlags::all() & !tauri_plugin_window_state::StateFlags::VISIBLE)
            .build())
        .invoke_handler(tauri::generate_handler![commands::execute_command])
        .setup(|app| {
            // Keep the established location so the known legacy database is found.
            let base = if cfg!(windows) {
                std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or(app.path().app_local_data_dir()?).join("ClipFlow")
            } else { app.path().app_local_data_dir()? };
            #[cfg(debug_assertions)]
            let base = std::env::var_os("CLIPFLOW_DATA_DIR").map(std::path::PathBuf::from).unwrap_or(base);
            let db = Arc::new(db::Database::open(base.clone()).map_err(std::io::Error::other)?);
            app.asset_protocol_scope().allow_directory(&base, true)?;
            let paused = db.get_setting("paused").as_bool().unwrap_or(false);
            app.manage(RuntimeState::new(db, base, paused));
            windows::setup(app.handle()).map_err(std::io::Error::other)?;
            let state = app.state::<RuntimeState>();
            let hotkey = state.db.get_setting("hotkey").as_str().unwrap_or("Alt+V").to_owned();
            if let Err(error) = settings::register_hotkey(app.handle(), &hotkey) {
                *state.capture_error.lock().map_err(|_| std::io::Error::other("runtime lock poisoned"))? = Some(error.clone());
                tracing::error!(%error, "Global shortcut unavailable; use the tray to open ClipFlow");
                let _ = app.emit("native-error", error);
            }
            clipboard::start(app.handle().clone()).map_err(std::io::Error::other)?;
            if std::env::args().any(|arg| arg == "--show") || (!state.db.get_setting("start_minimized").as_bool().unwrap_or(true) && !std::env::args().any(|arg| arg == "--autostart")) {
                windows::open_library(app.handle()).map_err(std::io::Error::other)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("ClipFlow could not initialize");
}

#[cfg(test)]
mod configuration_tests {
    #[test]
    fn bundled_updater_configuration_can_initialize_without_a_release_server() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let updater: tauri_plugin_updater::Config =
            serde_json::from_value(config["plugins"]["updater"].clone()).unwrap();
        assert!(updater.endpoints.is_empty());
        assert!(updater.pubkey.is_empty());
        assert!(updater.require_signed_version);
    }
}
