mod db;
mod clipboard;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use base64::prelude::BASE64_STANDARD;
use base64::Engine;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use db::{ClipCounts, ClipboardItem, DatabaseManager, StorageInfo};
use clipboard::LAST_ACTIVE_HWND;

#[tauri::command]
fn get_clips(
    db: State<Arc<DatabaseManager>>,
    query: Option<String>,
    filter_type: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ClipboardItem>, String> {
    let q = query.unwrap_or_default();
    let f = filter_type.unwrap_or_else(|| "all".to_string());
    let l = limit.unwrap_or(100);
    let o = offset.unwrap_or(0);

    db.get_clips(&q, &f, l, o).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_clip_counts(
    db: State<Arc<DatabaseManager>>,
) -> Result<ClipCounts, String> {
    db.get_counts().map_err(|e| e.to_string())
}

#[tauri::command]
fn paste_clip(
    app: AppHandle,
    db: State<Arc<DatabaseManager>>,
    id: i64,
) -> Result<(), String> {
    let conn = db.get_connection().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT full_text, file_path, clip_type FROM clips WHERE id = ?")
        .map_err(|e| e.to_string())?;
    let (text, file_path, clip_type): (Option<String>, Option<String>, String) = stmt
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(|e| e.to_string())?;

    if clip_type == "image" {
        if let Some(path) = file_path {
            unsafe {
                let _ = clipboard::set_clipboard_image_from_file(&path);
            }
        }
    } else if let Some(t) = text {
        unsafe {
            let _ = clipboard::set_clipboard_text(&t);
        }
    }

    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }

    unsafe {
        clipboard::simulate_ctrl_v();
    }

    Ok(())
}

#[tauri::command]
fn copy_clip(
    db: State<Arc<DatabaseManager>>,
    id: i64,
) -> Result<(), String> {
    let conn = db.get_connection().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT full_text, file_path, clip_type FROM clips WHERE id = ?")
        .map_err(|e| e.to_string())?;
    let (text, file_path, clip_type): (Option<String>, Option<String>, String) = stmt
        .query_row([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(|e| e.to_string())?;

    if clip_type == "image" {
        if let Some(path) = file_path {
            unsafe {
                clipboard::set_clipboard_image_from_file(&path).map_err(|e| e.to_string())?;
            }
        }
    } else if let Some(t) = text {
        unsafe {
            clipboard::set_clipboard_text(&t).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
fn toggle_pin_clip(
    db: State<Arc<DatabaseManager>>,
    id: i64,
) -> Result<bool, String> {
    db.toggle_pin(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_clip(
    db: State<Arc<DatabaseManager>>,
    id: i64,
) -> Result<(), String> {
    db.delete_clip(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_all_clips(
    db: State<Arc<DatabaseManager>>,
) -> Result<(), String> {
    db.clear_unpinned().map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(
    db: State<Arc<DatabaseManager>>,
    path: Option<String>,
) -> Result<(), String> {
    let target = path.unwrap_or_else(|| db.base_dir.to_string_lossy().to_string());
    std::process::Command::new("explorer")
        .arg(target)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_storage_info(
    db: State<Arc<DatabaseManager>>,
) -> Result<StorageInfo, String> {
    db.get_storage_info().map_err(|e| e.to_string())
}

#[tauri::command]
fn hide_window(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    Ok(())
}

fn toggle_window(window: &WebviewWindow) {
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        unsafe {
            let fg = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
            LAST_ACTIVE_HWND.store(fg.0 as isize, Ordering::SeqCst);
        }
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit("window-show", ());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db_manager = Arc::new(DatabaseManager::init().expect("Failed to initialize database"));
    let db_clone = Arc::clone(&db_manager);

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(db_manager)
        .invoke_handler(tauri::generate_handler![
            get_clips,
            get_clip_counts,
            paste_clip,
            copy_clip,
            toggle_pin_clip,
            delete_clip,
            clear_all_clips,
            open_folder,
            get_storage_info,
            hide_window
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Set up auto-hide on blur (clicking anywhere outside the window)
            if let Some(win) = handle.get_webview_window("main") {
                let win_clone = win.clone();
                win.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        let _ = win_clone.hide();
                    }
                });
            }

            // Set up Global Hotkey: Alt+V
            let shortcut: Shortcut = "Alt+V".parse().unwrap();
            let app_handle_for_hotkey = handle.clone();
            
            let _ = app.global_shortcut().on_shortcut(shortcut, move |_app, _sc, event| {
                if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                    if let Some(win) = app_handle_for_hotkey.get_webview_window("main") {
                        toggle_window(&win);
                    }
                }
            });

            // Start native Windows clipboard listener thread
            let app_handle_for_listener = handle.clone();
            let db_for_listener = Arc::clone(&db_clone);

            clipboard::start_clipboard_listener(move || {
                unsafe {
                    let source_app = clipboard::get_active_app_name();

                    // 1. Check if an image was copied
                    if let Some((png_bytes, thumb_bytes, w, h)) = clipboard::read_clipboard_image() {
                        let thumb_b64 = format!("data:image/png;base64,{}", BASE64_STANDARD.encode(&thumb_bytes));
                        if let Ok(Some(item)) = db_for_listener.add_image_clip(&png_bytes, &thumb_b64, w, h, source_app.clone()) {
                            let _ = app_handle_for_listener.emit("clipboard-changed", item);
                            if let Ok(counts) = db_for_listener.get_counts() {
                                let _ = app_handle_for_listener.emit("counts-changed", counts);
                            }
                            return;
                        }
                    }

                    // 2. Otherwise check for text
                    if let Some(text) = clipboard::read_clipboard_text() {
                        if let Ok(Some(item)) = db_for_listener.add_text_clip(&text, source_app) {
                            let _ = app_handle_for_listener.emit("clipboard-changed", item);
                            if let Ok(counts) = db_for_listener.get_counts() {
                                let _ = app_handle_for_listener.emit("counts-changed", counts);
                            }
                        }
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
