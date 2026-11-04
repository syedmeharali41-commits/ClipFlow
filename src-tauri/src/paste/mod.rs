#[cfg(windows)]
pub mod native;
pub mod queue;
pub mod readiness;
pub mod sequence;
use crate::state::RuntimeState;
#[cfg(not(windows))]
use serde_json::json;
use serde_json::Value;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};

pub fn remember_target(app: &AppHandle) {
    let _ = capture_target(app);
}
pub fn capture_target(app: &AppHandle) -> Option<(isize, u32)> {
    #[cfg(windows)]
    {
        if let Some((hwnd, pid)) = native::external_foreground() {
            let state = app.state::<RuntimeState>();
            state.target.store(hwnd, Ordering::Release);
            state.target_pid.store(pid, Ordering::Release);
            return Some((hwnd, pid));
        }
    }
    #[cfg(not(windows))]
    let _ = app;
    None
}
pub fn target_info(app: &AppHandle) -> Value {
    #[cfg(windows)]
    {
        native::target_info(
            app.state::<RuntimeState>().target.load(Ordering::Acquire),
            app.state::<RuntimeState>()
                .target_pid
                .load(Ordering::Acquire),
        )
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        json!({"name":"Target unavailable","supported":false})
    }
}
pub fn copy_or_paste(
    app: &AppHandle,
    clip: &Value,
    text: Option<&str>,
    mode: &str,
    paste: bool,
    expected_queue_head: Option<i64>,
) -> Result<(), String> {
    copy_or_paste_to(app, clip, text, mode, paste, expected_queue_head, None)
}
pub fn copy_or_paste_to(
    app: &AppHandle,
    clip: &Value,
    text: Option<&str>,
    mode: &str,
    paste: bool,
    expected_queue_head: Option<i64>,
    target_override: Option<(isize, u32)>,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        let state = app.state::<RuntimeState>();
        let _lock = state.paste_lock.lock().map_err(|_| "Paste lock poisoned")?;
        {
            let queue = state.queue.lock().map_err(|_| "Queue lock poisoned")?;
            queue::validate_expected(
                &queue,
                clip.get("id").and_then(Value::as_i64).unwrap_or(0),
                expected_queue_head,
            )?;
        }
        if let Some(id) = clip.get("id").and_then(Value::as_i64) {
            state.db.get_clip(id)?;
        }
        let (target, pid) = target_override.unwrap_or_else(|| {
            (
                state.target.load(Ordering::Acquire),
                state.target_pid.load(Ordering::Acquire),
            )
        });
        // Verify that a valid external window exists before changing the clipboard.
        if paste {
            native::validate_target(target, pid)?;
            native::wait_for_modifiers(None)?;
        }
        let write = || crate::clipboard::native::write(app, clip, text, mode == "plain");
        if paste {
            sequence::perform_paste(
                write,
                || {
                    for label in ["main", "quickpaste"] {
                        if let Some(window) = app.get_webview_window(label) {
                            window.hide().map_err(|e| e.to_string())?;
                        }
                    }
                    native::focus(target, pid)
                },
                |expected| native::inject(target, pid, mode == "enter", expected),
            )?;
        } else {
            write()?;
        }
        if let Some(id) = clip.get("id").and_then(Value::as_i64) {
            if let Err(error) = state.db.mark_used(id) {
                tracing::warn!(%error,"Clipboard action completed but usage could not be recorded");
            }
            if paste {
                let changed = {
                    let mut queue = state.queue.lock().map_err(|_| "Queue lock poisoned")?;
                    queue::complete(&mut queue, id, expected_queue_head)
                };
                if changed {
                    let _ = tauri::Emitter::emit(
                        app,
                        "queue-changed",
                        serde_json::json!({"ids":*state.queue.lock().map_err(|_|"Queue lock poisoned")?}),
                    );
                }
            }
            let _ = tauri::Emitter::emit(app, "data-changed", ());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (
            app,
            clip,
            text,
            mode,
            paste,
            expected_queue_head,
            target_override,
        );
        Err("Native copy and paste are currently supported on Windows only".into())
    }
}
pub fn open_external(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        native::open_external(target)
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        let program = "open";
        #[cfg(not(target_os = "macos"))]
        let program = "xdg-open";
        std::process::Command::new(program)
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
