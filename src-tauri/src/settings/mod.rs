mod numbered;
mod validation;
use crate::state::RuntimeState;
pub use numbered::register_numbered_hotkeys;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
pub use validation::validated_url;

pub fn register_hotkey(app: &AppHandle, value: &str) -> Result<(), String> {
    let shortcut: Shortcut = value
        .parse()
        .map_err(|e| format!("Invalid shortcut: {e}"))?;
    if cfg!(windows) && numbered::numbered_index(&shortcut).is_some() {
        return Err(format!(
            "{value} is reserved for direct paste. Choose a different popup shortcut"
        ));
    }
    let state = app.state::<RuntimeState>();
    let mut old = state.hotkey.lock().map_err(|_| "Shortcut lock poisoned")?;
    if let Ok(previous) = old.parse::<Shortcut>() {
        if previous == shortcut {
            return Ok(());
        }
    }
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _, event| {
            if event.state() == ShortcutState::Pressed {
                let visible = app
                    .get_webview_window("quickpaste")
                    .and_then(|w| w.is_visible().ok())
                    .unwrap_or(false);
                let result = if visible {
                    crate::windows::hide_quickpaste(app)
                } else {
                    crate::windows::show_quickpaste(app)
                };
                if let Err(error) = result {
                    let _ = app.emit("native-error", error);
                }
            }
        })
        .map_err(|e| {
            format!("Cannot register {value}; another application may be using it: {e}")
        })?;
    if !old.is_empty() {
        if let Err(error) = app.global_shortcut().unregister(old.as_str()) {
            let _ = app.global_shortcut().unregister(shortcut);
            return Err(format!("Could not replace the previous shortcut: {error}"));
        }
    }
    *old = value.to_owned();
    if let Ok(mut error) = state.capture_error.lock() {
        *error = None;
    }
    Ok(())
}
pub fn pause(app: &AppHandle, paused: bool) -> Result<Value, String> {
    let state = app.state::<RuntimeState>();
    let _guard = state
        .settings_lock
        .lock()
        .map_err(|_| "Settings lock poisoned")?;
    state
        .db
        .execute("save_settings", json!({"settings":{"paused":paused}}))?;
    state.paused.store(paused, Ordering::Release);
    if let Err(error) = crate::windows::refresh_tray(app) {
        tracing::error!(%error,"Tray state refresh failed");
        let _ = app.emit("native-error", error);
    }
    let _ = app.emit("capture-state", json!({"paused":paused}));
    Ok(json!({"paused":paused}))
}
pub fn save(app: &AppHandle, payload: Value) -> Result<Value, String> {
    let state = app.state::<RuntimeState>();
    let _guard = state
        .settings_lock
        .lock()
        .map_err(|_| "Settings lock poisoned")?;
    let input = payload
        .get("settings")
        .and_then(Value::as_object)
        .ok_or("Expected settings object")?;
    if input.get("encryption_enabled").and_then(Value::as_bool) == Some(true) {
        return Err(
            "Database encryption is unavailable in this build; SQLite is not encrypted".into(),
        );
    }
    if let Some(patterns) = input.get("ignore_patterns") {
        for pattern in patterns
            .as_array()
            .ok_or("Ignore patterns must be an array")?
        {
            regex::Regex::new(pattern.as_str().ok_or("Ignore patterns must be strings")?)
                .map_err(|e| format!("Invalid ignore pattern: {e}"))?;
        }
    }
    let old_hotkey = state
        .hotkey
        .lock()
        .map_err(|_| "Shortcut lock poisoned")?
        .clone();
    let old_auto = app
        .autolaunch()
        .is_enabled()
        .map_err(|e| format!("Cannot read startup registration: {e}"))?;
    let new_hotkey = input
        .get("hotkey")
        .map(|v| v.as_str().ok_or("Shortcut must be text"))
        .transpose()?;
    let new_auto = input
        .get("auto_start")
        .map(|v| v.as_bool().ok_or("Autostart must be a boolean"))
        .transpose()?;
    if let Some(hotkey) = new_hotkey {
        register_hotkey(app, hotkey)?;
    }
    let persist = (|| {
        if let Some(enabled) = new_auto {
            if enabled != old_auto {
                if enabled {
                    app.autolaunch().enable()
                } else {
                    app.autolaunch().disable()
                }
                .map_err(|e| format!("Startup registration failed: {e}"))?;
            }
        }
        state.db.execute("save_settings", payload.clone())
    })();
    if let Err(error) = persist {
        let mut failures = vec![error];
        if new_hotkey.is_some() && !old_hotkey.is_empty() {
            if let Err(e) = register_hotkey(app, &old_hotkey) {
                failures.push(format!("Shortcut rollback failed: {e}"));
            }
        }
        if new_hotkey.is_some() && old_hotkey.is_empty() {
            let current = state
                .hotkey
                .lock()
                .map_err(|_| "Shortcut lock poisoned")?
                .clone();
            match app.global_shortcut().unregister(current.as_str()) {
                Ok(()) => {
                    *state.hotkey.lock().map_err(|_| "Shortcut lock poisoned")? = String::new();
                }
                Err(error) => failures.push(format!("Shortcut rollback failed: {error}")),
            }
        }
        if new_auto.is_some() {
            let result = if old_auto {
                app.autolaunch().enable()
            } else {
                app.autolaunch().disable()
            };
            if let Err(e) = result {
                failures.push(format!("Autostart rollback failed: {e}"));
            }
        }
        return Err(failures.join("; "));
    }
    let paused = state.db.get_setting("paused").as_bool().unwrap_or(false);
    state.paused.store(paused, Ordering::Release);
    if let Err(error) = crate::windows::refresh_tray(app) {
        tracing::error!(%error,"Tray state refresh failed");
        let _ = app.emit("native-error", error);
    }
    let _ = app.emit("capture-state", json!({"paused":paused}));
    let _ = app.emit("data-changed", ());
    Ok(json!({"message":"Settings saved"}))
}
