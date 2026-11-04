use tauri_plugin_global_shortcut::Shortcut;
#[cfg(any(windows, test))]
use {
    crate::db::Database,
    serde_json::{json, Value},
};
#[cfg(windows)]
use {
    crate::{paste, state::RuntimeState, windows},
    std::sync::mpsc,
    tauri::{AppHandle, Emitter, Manager},
    tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState},
};

pub(super) fn numbered_index(shortcut: &Shortcut) -> Option<usize> {
    (1..=9).find(|number| {
        format!("Alt+{number}")
            .parse::<Shortcut>()
            .is_ok_and(|key| key == *shortcut)
    })
}

#[cfg(any(windows, test))]
fn recent_clip(db: &Database, number: usize) -> Result<Value, String> {
    if !(1..=9).contains(&number) {
        return Err("Direct paste number must be 1 through 9".into());
    }
    let result = db.execute(
        "list_clips",
        json!({"sort":"newest","offset":number - 1,"limit":1}),
    )?;
    result["items"]
        .as_array()
        .and_then(|items| items.first())
        .cloned()
        .ok_or_else(|| {
            format!("No clipboard item at position {number}. Open Quick paste to choose a clip")
        })
}

#[cfg(windows)]
fn requires_fields(clip: &Value) -> bool {
    static FIELDS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    clip["is_snippet"].as_bool() == Some(true)
        && FIELDS
            .get_or_init(|| {
                regex::Regex::new(r"\{\{\s*[A-Za-z0-9_ .-]+?\s*\}\}")
                    .expect("valid field expression")
            })
            .is_match(clip["content_text"].as_str().unwrap_or(""))
}

#[cfg(windows)]
fn paste_number(app: &AppHandle, number: usize, target: (isize, u32)) -> Result<(), String> {
    // Do not act on a later foreground application while a request was waiting.
    if paste::native::external_foreground() != Some(target) {
        return Err("Direct paste cancelled because the active application changed".into());
    }
    let clip = recent_clip(&app.state::<RuntimeState>().db, number)?;
    if requires_fields(&clip) {
        windows::show_quickpaste(app)?;
        app.emit("numbered-template", json!({"id":clip["id"]}))
            .map_err(|e| e.to_string())
    } else {
        paste::copy_or_paste_to(app, &clip, None, "original", true, None, Some(target))
    }
}

#[cfg(windows)]
pub fn register_numbered_hotkeys(app: &AppHandle) -> Result<(), String> {
    let (sender, receiver) = mpsc::channel::<(usize, (isize, u32))>();
    let worker_app = app.clone();
    std::thread::Builder::new()
        .name("direct-paste".into())
        .spawn(move || {
            // One worker preserves key-press order and keeps Alt-release waits off the UI thread.
            for (number, target) in receiver {
                if let Err(error) = paste_number(&worker_app, number, target) {
                    tracing::warn!(%error, number, "Direct paste failed");
                    if !error.starts_with("Paste cancelled")
                        && paste::native::external_foreground() == Some(target)
                    {
                        let _ = windows::show_quickpaste(&worker_app);
                    }
                    let _ = worker_app.emit("native-error", error);
                }
            }
        })
        .map_err(|e| format!("Cannot start direct paste worker: {e}"))?;
    let mut failures = Vec::new();
    for number in 1..=9 {
        let value = format!("Alt+{number}");
        let sender = sender.clone();
        match app
            .global_shortcut()
            .on_shortcut(value.as_str(), move |app, _, event| {
                if event.state() != ShortcutState::Pressed {
                    return;
                }
                if app
                    .get_webview_window("quickpaste")
                    .and_then(|window| window.is_visible().ok())
                    .unwrap_or(false)
                {
                    let _ = app.emit("numbered-paste", json!({"number":number}));
                    return;
                }
                if let Some(target) = paste::capture_target(app) {
                    if sender.send((number, target)).is_err() {
                        let _ = app.emit("native-error", "Direct paste worker is unavailable");
                    }
                } else {
                    let _ = app.emit(
                        "native-error",
                        "Focus an application before using direct paste",
                    );
                }
            }) {
            Ok(()) => app
                .state::<RuntimeState>()
                .direct_shortcuts
                .lock()
                .map_err(|_| "Shortcut lock poisoned")?
                .push(number),
            Err(error) => failures.push(format!(
                "{value} is unavailable; another app may be using it: {error}"
            )),
        }
    }
    let _ = app.emit("data-changed", ());
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

#[cfg(not(windows))]
pub fn register_numbered_hotkeys(_app: &tauri::AppHandle) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unmodified_alt_numbers_are_direct_shortcuts() {
        assert_eq!(numbered_index(&"Alt+1".parse().unwrap()), Some(1));
        assert_eq!(numbered_index(&"Alt+9".parse().unwrap()), Some(9));
        for key in ["Alt+0", "Alt+V", "Ctrl+1", "Alt+Shift+1"] {
            assert_eq!(numbered_index(&key.parse().unwrap()), None);
        }
    }

    #[test]
    fn numbered_slots_follow_live_recent_history_and_never_fall_back() {
        let temp = tempfile::tempdir().unwrap();
        let db = Database::open(temp.path().to_path_buf()).unwrap();
        let a = db
            .execute(
                "create_clip",
                json!({"title":"A","content_text":"First item"}),
            )
            .unwrap();
        let b = db
            .execute(
                "create_clip",
                json!({"title":"B","content_text":"Second item"}),
            )
            .unwrap();
        assert_eq!(recent_clip(&db, 1).unwrap()["id"], b["id"]);
        assert_eq!(recent_clip(&db, 2).unwrap()["id"], a["id"]);
        assert!(recent_clip(&db, 0).is_err());
        assert!(recent_clip(&db, 10).is_err());
        assert!(recent_clip(&db, 3).is_err());
        db.execute("delete_clips", json!({"ids":[b["id"]]}))
            .unwrap();
        assert_eq!(recent_clip(&db, 1).unwrap()["id"], a["id"]);
        assert!(recent_clip(&db, 2).is_err());
    }
}
