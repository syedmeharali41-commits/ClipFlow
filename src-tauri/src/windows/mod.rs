use crate::{paste, state::RuntimeState};
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

pub fn open_library(app: &AppHandle) -> Result<(), String> {
    paste::remember_target(app);
    let window = app
        .get_webview_window("main")
        .ok_or("Library window is missing")?;
    window.show().map_err(|e| e.to_string())?;
    window.unminimize().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())
}
pub fn show_quickpaste(app: &AppHandle) -> Result<(), String> {
    paste::remember_target(app);
    let window = app
        .get_webview_window("quickpaste")
        .ok_or("Quick paste window is missing")?;
    // Center within the current display's work area; Tauri handles per-monitor DPI.
    window.center().map_err(|e| e.to_string())?;
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    window
        .emit(
            "quickpaste-opened",
            serde_json::json!({"target_app":paste::target_info(app)}),
        )
        .map_err(|e| e.to_string())
}
pub fn hide_quickpaste(app: &AppHandle) -> Result<(), String> {
    app.get_webview_window("quickpaste")
        .ok_or("Quick paste window is missing")?
        .hide()
        .map_err(|e| e.to_string())
}
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let paused = app.state::<RuntimeState>().paused.load(Ordering::Acquire);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "library", "Open library", true, None::<&str>)?,
            &MenuItem::with_id(app, "quickpaste", "Quick paste", true, None::<&str>)?,
            &MenuItem::with_id(
                app,
                "capture",
                if paused {
                    "Resume capture"
                } else {
                    "Pause capture"
                },
                true,
                None::<&str>,
            )?,
            &MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Quit ClipFlow", true, None::<&str>)?,
        ],
    )
}
pub fn refresh_tray(app: &AppHandle) -> Result<(), String> {
    if let Some(tray) = app.tray_by_id("clipflow") {
        tray.set_menu(Some(tray_menu(app).map_err(|e| e.to_string())?))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub fn setup(app: &AppHandle) -> Result<(), String> {
    let mut pixels = vec![0u8; 32 * 32 * 4];
    for y in 5..28 {
        for x in 8..25 {
            if !(11..=21).contains(&x) || !(8..=24).contains(&y) {
                let i = (y * 32 + x) * 4;
                pixels[i..i + 4].copy_from_slice(&[142, 227, 188, 255]);
            }
        }
    }
    for y in 3..10 {
        for x in 13..20 {
            let i = (y * 32 + x) * 4;
            pixels[i..i + 4].copy_from_slice(&[142, 227, 188, 255]);
        }
    }
    TrayIconBuilder::with_id("clipflow")
        .icon(tauri::image::Image::new_owned(pixels, 32, 32))
        .tooltip("ClipFlow — clipboard library")
        .menu(&tray_menu(app).map_err(|e| e.to_string())?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let result = match event.id.as_ref() {
                "library" => open_library(app),
                "quickpaste" => show_quickpaste(app),
                "capture" => {
                    let paused = !app.state::<RuntimeState>().paused.load(Ordering::Acquire);
                    crate::settings::pause(app, paused).map(|_| ())
                }
                "settings" => open_library(app)
                    .and_then(|_| app.emit("settings-open", ()).map_err(|e| e.to_string())),
                "quit" => {
                    app.exit(0);
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(error) = result {
                tracing::error!(%error,"Tray action failed");
                let _ = app.emit("native-error", error);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                if let Err(error) = open_library(tray.app_handle()) {
                    let _ = tray.app_handle().emit("native-error", error);
                }
            }
        })
        .build(app)
        .map_err(|e| e.to_string())?;
    if let Some(window) = app.get_webview_window("main") {
        let handle = app.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if handle
                    .state::<RuntimeState>()
                    .db
                    .get_setting("close_to_tray")
                    .as_bool()
                    .unwrap_or(true)
                {
                    api.prevent_close();
                    if let Some(window) = handle.get_webview_window("main") {
                        let _ = window.hide();
                    }
                } else {
                    handle.exit(0);
                }
            }
        });
    }
    if let Some(window) = app.get_webview_window("quickpaste") {
        let window_copy = window.clone();
        window.on_window_event(move |event| match event {
            WindowEvent::Focused(false) => {
                let _ = window_copy.hide();
            }
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window_copy.hide();
            }
            _ => {}
        });
    }
    Ok(())
}
