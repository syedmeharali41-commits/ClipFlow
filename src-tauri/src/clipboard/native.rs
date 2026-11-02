use super::formats;
use crate::state::RuntimeState;
use base64::Engine;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicIsize, Ordering},
        OnceLock,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use windows::core::PCWSTR;
use windows::Win32::{
    Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM},
    System::{DataExchange::*, Memory::*},
    UI::WindowsAndMessaging::*,
};
static APP: OnceLock<AppHandle> = OnceLock::new();
static LISTENER: AtomicIsize = AtomicIsize::new(0);
static IO: super::io::IoGate = super::io::IoGate::new();
static CAPTURE_RETRY_PENDING: AtomicBool = AtomicBool::new(false);
const CAPTURE_RETRY_TIMER: usize = 0x434c4950;
// Clipboard ownership and CloseClipboard belong to the thread that opened it.
struct Clipboard(std::marker::PhantomData<std::rc::Rc<()>>);
impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
fn open() -> Result<Clipboard, String> {
    for _ in 0..10 {
        if unsafe { OpenClipboard(HWND(LISTENER.load(Ordering::Acquire) as *mut _)) }.is_ok() {
            return Ok(Clipboard(std::marker::PhantomData));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err("Clipboard is busy; try again".into())
}
pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
unsafe fn registered(name: &str) -> u32 {
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    RegisterClipboardFormatW(PCWSTR(name.as_ptr()))
}
unsafe fn bytes(format: u32, max: usize) -> Result<Option<Vec<u8>>, String> {
    if !IsClipboardFormatAvailable(format).is_ok() {
        return Ok(None);
    }
    let handle = GetClipboardData(format).map_err(|e| e.to_string())?;
    let handle = HGLOBAL(handle.0);
    let size = GlobalSize(handle);
    if size == 0 || size > max {
        return Err(
            "Clipboard item exceeds configured size limit or has invalid allocation".into(),
        );
    }
    let pointer = GlobalLock(handle);
    if pointer.is_null() {
        return Err("Could not lock clipboard data".into());
    }
    let result = std::slice::from_raw_parts(pointer.cast::<u8>(), size).to_vec();
    let _ = GlobalUnlock(handle);
    Ok(Some(result))
}
fn decode_image(bytes: &[u8], limit: usize) -> Result<image::DynamicImage, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(limit as u64);
    limits.max_image_width = Some(32768);
    limits.max_image_height = Some(32768);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?;
    if image.width() as u64 * image.height() as u64 * 4 > limit as u64 {
        return Err("Decoded image exceeds configured size limit".into());
    }
    Ok(image)
}
fn own_sequence() -> u32 {
    APP.get()
        .map(|app| {
            app.state::<RuntimeState>()
                .own_sequence
                .load(Ordering::Acquire)
        })
        .unwrap_or(0)
}
pub fn read(limit: usize) -> Result<Option<super::snapshot::Snapshot<Value>>, String> {
    // A self-generated update must not open the clipboard while the target handles Ctrl+V.
    super::snapshot::read_if_external(sequence(), own_sequence(), || read_external(limit))
}
fn read_external(limit: usize) -> Result<Option<super::snapshot::Snapshot<Value>>, String> {
    let Some(_io) = IO.try_capture()? else {
        unsafe {
            let hwnd = HWND(LISTENER.load(Ordering::Acquire) as *mut _);
            CAPTURE_RETRY_PENDING.store(true, Ordering::Release);
            if SetTimer(hwnd, CAPTURE_RETRY_TIMER, 10, None) == 0 {
                CAPTURE_RETRY_PENDING.store(false, Ordering::Release);
                return Err(format!(
                    "Could not defer busy clipboard capture: {}",
                    windows::core::Error::from_win32()
                ));
            }
        }
        return Ok(None);
    };
    // A writer may have completed between the first sequence check and taking this gate.
    super::snapshot::read_if_external(sequence(), own_sequence(), || read_snapshot(limit))
}
fn read_snapshot(limit: usize) -> Result<Option<super::snapshot::Snapshot<Value>>, String> {
    let _guard = open()?;
    // Owner/process identity and bytes are sampled under the same clipboard lock.
    let metadata = crate::paste::native::clipboard_source();
    if metadata["own"].as_bool() == Some(true) {
        return Ok(None);
    }
    let content = read_open(limit)?;
    let source = super::snapshot::Source {
        sequence: sequence(),
        app: metadata["source_app"]
            .as_str()
            .unwrap_or("Unknown application")
            .to_owned(),
        executable: metadata["source_executable"]
            .as_str()
            .unwrap_or("")
            .to_owned(),
        own: metadata["own"].as_bool().unwrap_or(false),
        icon: metadata["source_icon"].as_str().map(str::to_owned),
        title: metadata["source_title"].as_str().map(str::to_owned),
    };
    Ok(content.map(|content| super::snapshot::Snapshot { source, content }))
}
fn read_open(limit: usize) -> Result<Option<Value>, String> {
    unsafe {
        if let Some(files) = bytes(15, limit)? {
            let paths = match formats::decode_dropfiles(&files) {
                Ok(paths) => paths,
                Err(error) if files.len() >= 20 && files[16..20] == [0, 0, 0, 0] => {
                    let offset = u32::from_le_bytes(files[0..4].try_into().unwrap()) as usize;
                    if offset < 20
                        || offset >= files.len()
                        || !files[offset..].windows(2).any(|v| v == [0, 0])
                    {
                        return Err("Malformed legacy ANSI file list".into());
                    }
                    let handle = GetClipboardData(15).map_err(|e| e.to_string())?;
                    let drop = windows::Win32::UI::Shell::HDROP(handle.0);
                    let count = windows::Win32::UI::Shell::DragQueryFileW(drop, u32::MAX, None);
                    if count > 10000 {
                        return Err("Too many clipboard files".into());
                    }
                    let mut paths = Vec::new();
                    for index in 0..count {
                        let length =
                            windows::Win32::UI::Shell::DragQueryFileW(drop, index, None) as usize;
                        if length > 32768 {
                            return Err(error);
                        }
                        let mut path = vec![0u16; length + 1];
                        let size =
                            windows::Win32::UI::Shell::DragQueryFileW(drop, index, Some(&mut path));
                        paths.push(String::from_utf16_lossy(&path[..size as usize]));
                    }
                    paths
                }
                Err(e) => return Err(e),
            };
            if !paths.is_empty() {
                return Ok(Some(
                    json!({"kind":"files","title":format!("{} files",paths.len()),"content_text":paths.join("\n"),"files":paths,"size_bytes":files.len()}),
                ));
            }
        }
        let png = bytes(registered("PNG"), limit)?;
        let image = if let Some(data) = png {
            Some(decode_image(&data, limit)?)
        } else if let Some(dib) = match bytes(17, limit)? {
            Some(data) => Some(data),
            None => bytes(8, limit)?,
        } {
            Some(decode_image(&formats::dib_to_bmp(&dib, limit)?, limit)?)
        } else {
            None
        };
        if let Some(image) = image {
            let mut png = std::io::Cursor::new(Vec::new());
            image
                .write_to(&mut png, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            let png = png.into_inner();
            if png.len() > limit {
                return Err("Encoded image exceeds configured size limit".into());
            }
            let mut thumb = std::io::Cursor::new(Vec::new());
            image
                .thumbnail(256, 256)
                .write_to(&mut thumb, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            return Ok(Some(
                json!({"kind":"image","title":format!("Image {} × {}",image.width(),image.height()),"width":image.width(),"height":image.height(),"size_bytes":png.len(),"_png":base64::prelude::BASE64_STANDARD.encode(&png),"thumbnail":format!("data:image/png;base64,{}",base64::prelude::BASE64_STANDARD.encode(thumb.into_inner()))}),
            ));
        }
        let text = bytes(13, limit)?
            .map(|data| formats::decode_unicode(&data))
            .transpose()?;
        let html = bytes(registered("HTML Format"), limit)?
            .map(|data| formats::html_document(&data))
            .transpose()?;
        let rtf = bytes(registered("Rich Text Format"), limit)?.map(|data| {
            data.into_iter()
                .take_while(|v| *v != 0)
                .map(char::from)
                .collect::<String>()
        });
        if text.is_none() && html.is_none() && rtf.is_none() {
            return Ok(None);
        }
        let size = text.as_ref().map_or(0, String::len)
            + html.as_ref().map_or(0, String::len)
            + rtf.as_ref().map_or(0, String::len);
        if size > limit {
            return Err("Combined clipboard formats exceed configured size limit".into());
        }
        Ok(Some(
            json!({"content_text":text,"content_html":html,"content_rtf":rtf,"size_bytes":size}),
        ))
    }
}
unsafe fn put(format: u32, bytes: &[u8]) -> Result<(), String> {
    let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|e| e.to_string())?;
    let pointer = GlobalLock(memory);
    if pointer.is_null() {
        let _ = windows::Win32::Foundation::GlobalFree(memory);
        return Err("Could not allocate clipboard memory".into());
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.cast::<u8>(), bytes.len());
    let _ = GlobalUnlock(memory);
    if let Err(e) = SetClipboardData(format, HANDLE(memory.0)) {
        let _ = windows::Win32::Foundation::GlobalFree(memory);
        return Err(e.to_string());
    }
    Ok(())
}
unsafe fn written_format_matches(format: u32, expected: &[u8]) -> Result<bool, String> {
    let handle = GetClipboardData(format).map_err(|e| e.to_string())?;
    let memory = HGLOBAL(handle.0);
    if GlobalSize(memory) < expected.len() {
        return Ok(false);
    }
    let pointer = GlobalLock(memory);
    if pointer.is_null() {
        return Err("Could not verify written clipboard format".into());
    }
    // Compare only bytes we wrote, excluding GlobalAlloc's allocation padding.
    let matches = std::slice::from_raw_parts(pointer.cast::<u8>(), expected.len()) == expected;
    let _ = GlobalUnlock(memory);
    Ok(matches)
}
pub fn write(
    app: &AppHandle,
    clip: &Value,
    expanded: Option<&str>,
    plain: bool,
) -> Result<u32, String> {
    unsafe {
        // Prepare every format before emptying the user's clipboard.
        let mut formats_to_write = Vec::new();
        let kind = clip.get("kind").and_then(Value::as_str).unwrap_or("text");
        if kind == "image" && !plain && expanded.is_none() {
            let path = clip
                .get("image_path")
                .and_then(Value::as_str)
                .ok_or("Image file is unavailable")?;
            let png = std::fs::read(path).map_err(|e| e.to_string())?;
            let image = decode_image(&png, 256 * 1024 * 1024)?;
            let mut bmp = std::io::Cursor::new(Vec::new());
            image
                .write_to(&mut bmp, image::ImageFormat::Bmp)
                .map_err(|e| e.to_string())?;
            formats_to_write.push((registered("PNG"), png));
            formats_to_write.push((8, bmp.into_inner()[14..].to_vec()));
        } else {
            let files: Vec<String> = clip
                .get("files")
                .and_then(Value::as_array)
                .map(|paths| {
                    paths
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let prepared = formats::copy_formats(
                formats::CopyContent {
                    text: clip.get("content_text").and_then(Value::as_str),
                    html: clip.get("content_html").and_then(Value::as_str),
                    rtf: clip.get("content_rtf").and_then(Value::as_str),
                    files: &files,
                },
                expanded,
                plain,
            )?;
            for (kind, data) in prepared {
                let id = match kind {
                    formats::CopyFormat::Unicode => 13,
                    formats::CopyFormat::Html => registered("HTML Format"),
                    formats::CopyFormat::Rtf => registered("Rich Text Format"),
                    formats::CopyFormat::Files => 15,
                };
                formats_to_write.push((id, data));
            }
        }
        // Serialize the full write/close/reopen verification against every listener read.
        let _io = IO.write()?;
        let guard = open()?;
        EmptyClipboard().map_err(|e| e.to_string())?;
        let result = formats_to_write
            .iter()
            .try_for_each(|(format, data)| put(*format, data));
        let expected = sequence();
        app.state::<RuntimeState>()
            .own_sequence
            .store(expected, Ordering::Release);
        drop(guard);
        result?;
        // CloseClipboard may synthesize standard formats and advance the sequence.
        // Reopen before accepting that final sequence, rather than blessing an external write.
        let verification_guard = open()?;
        let owner = GetClipboardOwner().map_err(|e| e.to_string())?;
        let owner_is_ours = owner == HWND(LISTENER.load(Ordering::Acquire) as *mut _);
        let mut formats_match = owner_is_ours;
        if owner_is_ours {
            for (format, data) in &formats_to_write {
                if !written_format_matches(*format, data)? {
                    formats_match = false;
                    break;
                }
            }
        }
        let finalized = crate::paste::sequence::finalize_write_sequence(
            expected,
            sequence(),
            owner_is_ours,
            formats_match,
        )?;
        app.state::<RuntimeState>()
            .own_sequence
            .store(finalized, Ordering::Release);
        drop(verification_guard);
        Ok(finalized)
    }
}
unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_CLIPBOARDUPDATE {
        CAPTURE_RETRY_PENDING.store(false, Ordering::Release);
        let _ = KillTimer(hwnd, CAPTURE_RETRY_TIMER);
        if let Some(app) = APP.get() {
            if let Err(error) = super::capture(app) {
                tracing::warn!(%error,"Clipboard capture skipped");
                let _ = app.emit("capture-error", error);
            }
        }
        LRESULT(0)
    } else if message == WM_TIMER && wparam.0 == CAPTURE_RETRY_TIMER {
        let _ = KillTimer(hwnd, CAPTURE_RETRY_TIMER);
        if CAPTURE_RETRY_PENDING.swap(false, Ordering::AcqRel) {
            if let Some(app) = APP.get() {
                if let Err(error) = super::capture(app) {
                    tracing::warn!(%error,"Deferred clipboard capture skipped");
                    let _ = app.emit("capture-error", error);
                }
            }
        }
        LRESULT(0)
    } else if message == WM_DESTROY {
        CAPTURE_RETRY_PENDING.store(false, Ordering::Release);
        let _ = KillTimer(hwnd, CAPTURE_RETRY_TIMER);
        let _ = RemoveClipboardFormatListener(hwnd);
        PostQuitMessage(0);
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, message, wparam, lparam)
    }
}
pub fn start(app: AppHandle) -> Result<(), String> {
    APP.set(app)
        .map_err(|_| "Clipboard listener is already running")?;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("clipboard-listener".into())
        .spawn(move || unsafe {
            let class: Vec<u16> = "ClipFlowClipboardListener\0".encode_utf16().collect();
            let instance =
                windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                lpszClassName: PCWSTR(class.as_ptr()),
                hInstance: instance.into(),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                let _ = tx.send(Err(format!(
                    "Cannot register clipboard listener: {}",
                    windows::core::Error::from_win32()
                )));
                return;
            }
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                PCWSTR(class.as_ptr()),
                PCWSTR(class.as_ptr()),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                instance,
                None,
            );
            let window = match window {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx.send(Err(e.to_string()));
                    return;
                }
            };
            if let Err(error) = AddClipboardFormatListener(window) {
                let _ = tx.send(Err(error.to_string()));
                let _ = DestroyWindow(window);
                return;
            }
            LISTENER.store(window.0 as isize, Ordering::Release);
            let _ = tx.send(Ok(()));
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(5))
        .map_err(|e| format!("Clipboard listener did not start: {e}"))?
}
