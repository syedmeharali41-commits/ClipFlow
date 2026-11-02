pub mod formats;
#[cfg(any(windows, test))]
mod io;
pub mod metadata;
#[cfg(windows)]
pub mod native;
pub mod snapshot;
use crate::state::RuntimeState;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};

pub fn start(app: AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        native::start(app)
    }
    #[cfg(not(windows))]
    {
        let state = app.state::<RuntimeState>();
        *state
            .capture_error
            .lock()
            .map_err(|_| "Runtime lock poisoned")? =
            Some("Native clipboard capture is currently supported on Windows only".into());
        Ok(())
    }
}
pub fn capture(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<RuntimeState>();
    if state.paused.load(Ordering::Acquire) {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let limit = state
            .db
            .get_setting("max_item_mb")
            .as_u64()
            .unwrap_or(20)
            .clamp(1, 256) as usize
            * 1024
            * 1024;
        let Some(captured) = native::read(limit)? else {
            return Ok(());
        };
        let ignored = state
            .db
            .get_setting("ignored_apps")
            .as_array()
            .map(|apps| {
                apps.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if !snapshot::capture_allowed(
            &captured,
            &ignored,
            state.paused.load(Ordering::Acquire),
            state.own_sequence.load(Ordering::Acquire),
        ) {
            return Ok(());
        }
        let source = captured.source;
        let mut value = captured.content;
        // Apply text exclusions before any managed image/file is persisted.
        if let Some(text) = value.get("content_text").and_then(Value::as_str) {
            if state
                .db
                .get_setting("ignore_patterns")
                .as_array()
                .is_some_and(|patterns| {
                    patterns
                        .iter()
                        .filter_map(Value::as_str)
                        .filter_map(|p| regex::Regex::new(p).ok())
                        .any(|p| p.is_match(text))
                })
            {
                return Ok(());
            }
        }
        value["source_app"] = json!(source.app);
        value["source_icon"] = json!(source.icon);
        value["source_title"] = json!(source.title);
        if state.paused.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut created = None;
        if let Some(encoded) = value.get("_png").and_then(Value::as_str) {
            use base64::Engine;
            use sha2::{Digest, Sha256};
            let bytes = base64::prelude::BASE64_STANDARD
                .decode(encoded)
                .map_err(|e| e.to_string())?;
            let digest = Sha256::digest(&bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            let name = format!("{digest}.png");
            let dir = state.base.join("images");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let path = dir.join(name);
            if !path.exists() {
                std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
                created = Some(path.clone());
            }
            value["image_path"] = json!(path);
            value.as_object_mut().unwrap().remove("_png");
        }
        let result = state.db.capture(value);
        match result {
            Ok(Some(clip)) => {
                app.emit("data-changed", ()).map_err(|e| e.to_string())?;
                if clip.kind == "link"
                    && state.db.get_setting("link_metadata").as_bool() == Some(true)
                {
                    let db = state.db.clone();
                    let handle = app.clone();
                    std::thread::spawn(move || match metadata::fetch(&db, clip.id) {
                        Ok(_) => {
                            let _ = handle.emit("data-changed", ());
                        }
                        Err(error) => tracing::debug!(%error,"Optional link metadata unavailable"),
                    });
                }
            }
            Ok(None) => {
                if let Some(path) = created {
                    let _ = std::fs::remove_file(path);
                }
            }
            Err(error) => {
                if let Some(path) = created {
                    let _ = std::fs::remove_file(path);
                }
                return Err(error);
            }
        }
    }
    Ok(())
}
