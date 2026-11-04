use crate::{paste, settings, state::RuntimeState, windows};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_updater::UpdaterExt;

#[tauri::command]
pub async fn execute_command(
    app: AppHandle,
    state: State<'_, RuntimeState>,
    op: String,
    payload: Option<Value>,
) -> Result<Value, String> {
    let payload = payload.unwrap_or_else(|| json!({}));
    match op.as_str() {
        "get_state" => {
            let mut data = state.db.execute(&op, payload)?;
            data["target_app"] = paste::target_info(&app);
            data["queue"] = json!(*state.queue.lock().map_err(|_| "Queue lock poisoned")?);
            data["direct_shortcuts"] = json!(*state
                .direct_shortcuts
                .lock()
                .map_err(|_| "Shortcut lock poisoned")?);
            data["capture_paused"] = json!(state.paused.load(std::sync::atomic::Ordering::Acquire));
            data["native_error"] = json!(*state
                .capture_error
                .lock()
                .map_err(|_| "Runtime lock poisoned")?);
            data["settings"]["auto_start"] =
                json!(app.autolaunch().is_enabled().map_err(|e| e.to_string())?);
            Ok(data)
        }
        "get_queue" => Ok(json!({"ids":*state.queue.lock().map_err(|_|"Queue lock poisoned")?})),
        "set_queue" => {
            let _lock = state.paste_lock.lock().map_err(|_| "Paste lock poisoned")?;
            let ids = payload
                .get("ids")
                .and_then(Value::as_array)
                .ok_or("Queue ids must be an array")?;
            if ids.len() > 10000 {
                return Err("Queue exceeds 10000 clips".into());
            }
            let ids = ids
                .iter()
                .map(|value| {
                    value
                        .as_i64()
                        .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
                        .ok_or_else(|| "Invalid queue clip id".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            for id in &ids {
                state.db.get_clip(*id)?;
            }
            *state.queue.lock().map_err(|_| "Queue lock poisoned")? = ids.clone();
            app.emit("queue-changed", json!({"ids":ids}))
                .map_err(|e| e.to_string())?;
            Ok(json!({"ids":ids}))
        }
        "get_target" => Ok(paste::target_info(&app)),
        "open_library" => {
            windows::open_library(&app)?;
            Ok(Value::Null)
        }
        "show_quickpaste" => {
            windows::show_quickpaste(&app)?;
            Ok(Value::Null)
        }
        "hide_quickpaste" => {
            windows::hide_quickpaste(&app)?;
            Ok(Value::Null)
        }
        "pause_capture" => settings::pause(
            &app,
            payload
                .get("paused")
                .and_then(Value::as_bool)
                .ok_or("Expected paused boolean")?,
        ),
        "save_settings" => settings::save(&app, payload),
        "copy_clip" | "paste_clip" => {
            let clip = state.db.execute("get_clip", payload.clone())?;
            let mode = if op == "copy_clip" {
                "original"
            } else {
                payload
                    .get("mode")
                    .and_then(Value::as_str)
                    .unwrap_or("original")
            };
            if !["original", "plain", "enter"].contains(&mode) {
                return Err("Unknown paste mode".into());
            }
            let expected_queue_head = payload
                .get("expected_queue_head")
                .map(|value| {
                    value
                        .as_i64()
                        .filter(|id| *id > 0)
                        .ok_or("Expected queue head must be a positive numeric clip id")
                })
                .transpose()?;
            paste::copy_or_paste(
                &app,
                &clip,
                payload.get("text").and_then(Value::as_str),
                mode,
                op == "paste_clip",
                expected_queue_head,
            )?;
            Ok(
                json!({"message":if op=="copy_clip" {"Copied to clipboard"}else{"Paste shortcut sent to target application"}}),
            )
        }
        "open_link" => {
            let url = settings::validated_url(
                payload
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or("URL required")?,
            )?;
            paste::open_external(url.as_str())?;
            Ok(Value::Null)
        }
        "open_folder" => {
            let path = payload
                .get("path")
                .and_then(Value::as_str)
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| state.base.clone());
            let path = path
                .canonicalize()
                .map_err(|e| format!("Folder unavailable: {e}"))?;
            if !path.is_dir() {
                return Err("Expected a folder".into());
            }
            paste::open_external(&path.to_string_lossy())?;
            Ok(Value::Null)
        }
        "save_image" => {
            let clip = state.db.execute("get_clip", payload)?;
            let source = clip
                .get("image_path")
                .and_then(Value::as_str)
                .ok_or("This clip has no image")?;
            let Some(path) = rfd::FileDialog::new()
                .set_directory(state.base.join("backups"))
                .add_filter("PNG image", &["png"])
                .set_file_name("clipflow-image.png")
                .save_file()
            else {
                return Ok(json!({"cancelled":true}));
            };
            let image = image::open(source).map_err(|e| e.to_string())?;
            image
                .save_with_format(&path, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            Ok(json!({"message":"Image saved","path":path}))
        }
        "export_data" => {
            let Some(path) = rfd::FileDialog::new()
                .set_directory(state.base.join("backups"))
                .add_filter("ClipFlow archive", &["zip"])
                .add_filter("ClipFlow JSON backup", &["json"])
                .set_file_name(format!(
                    "ClipFlow-{}.zip",
                    chrono::Local::now().format("%Y-%m-%d_%H-%M-%S")
                ))
                .save_file()
            else {
                return Ok(json!({"cancelled":true}));
            };
            crate::transfer::export_archive(&state.db, &path)
        }
        "import_data" => {
            let Some(path) = rfd::FileDialog::new()
                .set_directory(state.base.join("backups"))
                .add_filter("ClipFlow archive or JSON", &["zip", "json"])
                .pick_file()
            else {
                return Ok(json!({"cancelled":true}));
            };
            let result = crate::transfer::import_archive(&state.db, &path)?;
            app.emit("data-changed", ()).map_err(|e| e.to_string())?;
            Ok(result)
        }
        "export_readable_history" => {
            let db = state.db.clone();
            let result = tokio::task::spawn_blocking(move || crate::history::export(&db))
                .await
                .map_err(|error| error.to_string())??;
            if payload.get("open").and_then(Value::as_bool) == Some(true) {
                paste::open_external(result["path"].as_str().ok_or("History path missing")?)?;
            }
            Ok(result)
        }
        "open_uninstall_settings" => {
            #[cfg(windows)]
            {
                paste::open_external("ms-settings:appsfeatures")?;
                Ok(Value::Null)
            }
            #[cfg(not(windows))]
            {
                Err("Use your system's application manager to uninstall ClipFlow".into())
            }
        }
        "fetch_link_metadata" => {
            let id = payload
                .get("id")
                .and_then(Value::as_i64)
                .ok_or("Clip id is required")?;
            let db = state.db.clone();
            let app_copy = app.clone();
            tokio::task::spawn_blocking(move || {
                let result = crate::clipboard::metadata::fetch(&db, id)?;
                app_copy
                    .emit("data-changed", ())
                    .map_err(|e| e.to_string())?;
                Ok(result)
            })
            .await
            .map_err(|e| e.to_string())?
        }
        "check_update" | "install_update" => {
            let endpoint = state
                .db
                .get_setting("updater_endpoint")
                .as_str()
                .unwrap_or("")
                .to_owned();
            let key = state
                .db
                .get_setting("updater_pubkey")
                .as_str()
                .unwrap_or("")
                .to_owned();
            if endpoint.is_empty() || key.is_empty() {
                return Err("Updates are not configured. A release endpoint and signing public key are required".into());
            }
            let url = settings::validated_url(&endpoint)?;
            if url.scheme() != "https" {
                return Err("The update endpoint must use HTTPS".into());
            }
            let updater = app
                .updater_builder()
                .endpoints(vec![url])
                .map_err(|e| e.to_string())?
                .pubkey(key)
                .build()
                .map_err(|e| e.to_string())?;
            let update = updater.check().await.map_err(|e| e.to_string())?;
            if op == "install_update" {
                let update = update.ok_or("No newer update is available")?;
                update
                    .download_and_install(|_, _| {}, || {})
                    .await
                    .map_err(|e| e.to_string())?;
                app.restart();
            }
            Ok(match update {
                Some(update) => {
                    json!({"available":true,"version":update.version,"body":update.body,"message":"An update is available"})
                }
                None => json!({"available":false,"message":"You are up to date"}),
            })
        }
        "set_encryption" => {
            let result = state.db.execute("set_encryption", payload)?;
            app.emit("data-changed", ()).map_err(|e| e.to_string())?;
            Ok(result)
        }
        _ => {
            let result = state.db.execute(&op, payload)?;
            if !["list_clips", "get_clip", "storage_info"].contains(&op.as_str()) {
                app.emit("data-changed", ()).map_err(|e| e.to_string())?;
            }
            Ok(result)
        }
    }
}
