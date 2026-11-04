use base64::Engine;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Mutex, OnceLock},
    time::Duration,
};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::{
    Foundation::{CloseHandle, HWND},
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub fn external_foreground() -> Option<(isize, u32)> {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if hwnd.0.is_null() || pid == 0 || pid == std::process::id() {
            None
        } else {
            Some((hwnd.0 as isize, pid))
        }
    }
}
pub fn clipboard_source() -> Value {
    unsafe {
        let owner = windows::Win32::System::DataExchange::GetClipboardOwner().unwrap_or_default();

        source_info(owner)
    }
}
pub fn target_info(target: isize, expected_pid: u32) -> Value {
    unsafe {
        let source = source_info(HWND(target as *mut _));
        json!({"name":source["source_app"],"title":source["source_title"],"icon":source["source_icon"],"available":validate_target(target,expected_pid).is_ok()})
    }
}
unsafe fn process_path(hwnd: HWND) -> Option<String> {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut name = vec![0u16; 32768];
    let mut size = name.len() as u32;
    let result = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_FORMAT(0),
        PWSTR(name.as_mut_ptr()),
        &mut size,
    );
    let _ = CloseHandle(process);
    result.ok()?;
    Some(String::from_utf16_lossy(&name[..size as usize]))
}
unsafe fn description(path: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    GetFileVersionInfoW(PCWSTR(wide.as_ptr()), 0, size, buffer.as_mut_ptr().cast()).ok()?;
    let translation: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
    let mut ptr = std::ptr::null_mut();
    let mut length = 0;
    if !VerQueryValueW(
        buffer.as_ptr().cast(),
        PCWSTR(translation.as_ptr()),
        &mut ptr,
        &mut length,
    )
    .as_bool()
        || length < 4
        || ptr.is_null()
    {
        return None;
    }
    let start = ptr as usize;
    let base = buffer.as_ptr() as usize;
    if start < base || start.checked_add(4)? > base + buffer.len() {
        return None;
    }
    let translation = std::slice::from_raw_parts(ptr.cast::<u16>(), 2);
    let key: Vec<u16> = format!(
        "\\StringFileInfo\\{:04x}{:04x}\\FileDescription\0",
        translation[0], translation[1]
    )
    .encode_utf16()
    .collect();
    if !VerQueryValueW(
        buffer.as_ptr().cast(),
        PCWSTR(key.as_ptr()),
        &mut ptr,
        &mut length,
    )
    .as_bool()
        || length == 0
        || length > 32768
        || ptr.is_null()
    {
        return None;
    }
    // Version resources are bounded by the owned data block, including pointers returned by VerQueryValue.
    let start = ptr as usize;
    let base = buffer.as_ptr() as usize;
    if start < base || start.checked_add(length as usize * 2)? > base + buffer.len() {
        return None;
    }
    let units = std::slice::from_raw_parts(ptr.cast::<u16>(), length as usize);
    Some(String::from_utf16_lossy(
        units.split(|v| *v == 0).next().unwrap_or(&[]),
    ))
}
unsafe fn icon(path: &str) -> Option<String> {
    use windows::Win32::{
        Graphics::Gdi::*, Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES, UI::Shell::*,
    };
    let path: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut info = SHFILEINFOW::default();
    if SHGetFileInfoW(
        PCWSTR(path.as_ptr()),
        FILE_FLAGS_AND_ATTRIBUTES(0),
        Some(&mut info),
        std::mem::size_of::<SHFILEINFOW>() as u32,
        SHGFI_ICON | SHGFI_SMALLICON,
    ) == 0
    {
        return None;
    }
    let icon = info.hIcon;
    let mut bitmaps = ICONINFO::default();
    let result = (|| {
        GetIconInfo(icon, &mut bitmaps).ok()?;
        if bitmaps.hbmColor.0.is_null() {
            return None;
        }
        let mut bitmap = BITMAP::default();
        if GetObjectW(
            bitmaps.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            Some((&mut bitmap as *mut BITMAP).cast()),
        ) == 0
        {
            return None;
        }
        if bitmap.bmWidth <= 0
            || bitmap.bmWidth > 256
            || bitmap.bmHeight <= 0
            || bitmap.bmHeight > 256
        {
            return None;
        }
        let width = bitmap.bmWidth as u32;
        let height = bitmap.bmHeight as u32;
        let mut data = vec![0u8; (width * height * 4) as usize];
        let mut dib = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = GetDC(None);
        if dc.0.is_null() {
            return None;
        }
        let rows = GetDIBits(
            dc,
            bitmaps.hbmColor,
            0,
            height,
            Some(data.as_mut_ptr().cast()),
            &mut dib,
            DIB_RGB_COLORS,
        );
        let _ = ReleaseDC(None, dc);
        if rows != height as i32 {
            return None;
        }
        let has_alpha = data.as_chunks::<4>().0.iter().any(|v| v[3] != 0);
        for pixel in data.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            if !has_alpha {
                pixel[3] = 255;
            }
        }
        let image = image::RgbaImage::from_raw(width, height, data)?;
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut png, image::ImageFormat::Png)
            .ok()?;
        Some(format!(
            "data:image/png;base64,{}",
            base64::prelude::BASE64_STANDARD.encode(png.into_inner())
        ))
    })();
    if !bitmaps.hbmColor.0.is_null() {
        let _ = DeleteObject(bitmaps.hbmColor);
    }
    if !bitmaps.hbmMask.0.is_null() {
        let _ = DeleteObject(bitmaps.hbmMask);
    }
    let _ = DestroyIcon(icon);
    result
}
pub unsafe fn source_info(hwnd: HWND) -> Value {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let mut title = [0u16; 2048];
    let size = GetWindowTextW(hwnd, &mut title).max(0) as usize;
    if size == 0 {
        let foreground = GetForegroundWindow();
        let mut foreground_pid = 0;
        GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
        if foreground_pid == pid {
            GetWindowTextW(foreground, &mut title);
        }
    }
    let size = title.iter().position(|v| *v == 0).unwrap_or(title.len());
    let path = process_path(hwnd);
    type IconCache = Mutex<HashMap<String, (String, Option<String>)>>;
    static CACHE: OnceLock<IconCache> = OnceLock::new();
    let executable = path
        .as_ref()
        .and_then(|p| Path::new(p).file_name())
        .map(|v| v.to_string_lossy().into_owned());
    let (name, icon) = if let Some(path) = path {
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(value) = cache.get(&path) {
            value.clone()
        } else {
            let name = description(&path)
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| {
                    Path::new(&path)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                });
            let result = (name, icon(&path));
            if cache.len() >= 128 {
                cache.clear();
            }
            cache.insert(path, result.clone());
            result
        }
    } else {
        ("Unknown application".into(), None)
    };
    json!({"source_app":name,"source_executable":executable,"source_icon":icon,"source_title":String::from_utf16_lossy(&title[..size]),"own":pid==std::process::id()})
}
pub fn validate_target(target: isize, expected_pid: u32) -> Result<(), String> {
    unsafe {
        let hwnd = HWND(target as *mut _);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if target == 0
            || !IsWindow(hwnd).as_bool()
            || pid == std::process::id()
            || pid == 0
            || pid != expected_pid
        {
            return Err("No external paste target is available. Focus an application, then open Quick paste".into());
        }
        Ok(())
    }
}
pub fn focus(target: isize, expected_pid: u32) -> Result<(), String> {
    unsafe {
        validate_target(target, expected_pid)?;
        let hwnd = HWND(target as *mut _);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        if GetForegroundWindow() != hwnd {
            let _ = SetForegroundWindow(hwnd);
        }
        for _ in 0..20 {
            if GetForegroundWindow() == hwnd {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err("Windows refused to focus the previous application; no paste shortcut was sent".into())
    }
}
unsafe fn send(keys: &[(VIRTUAL_KEY, bool)]) -> Result<(), String> {
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|&(key, up)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    },
                    ..Default::default()
                },
            },
        })
        .collect();
    if SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) != inputs.len() as u32 {
        let release = [INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_CONTROL,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        }];
        let _ = SendInput(&release, std::mem::size_of::<INPUT>() as i32);
        return Err(
            "Windows did not accept every input event. Elevated applications may block paste"
                .into(),
        );
    }
    Ok(())
}
pub fn wait_for_modifiers(expected_sequence: Option<u32>) -> Result<(), String> {
    let origin = unsafe { GetForegroundWindow() };
    if origin.0.is_null() {
        return Err("Paste cancelled because no active window is available".into());
    }
    let started = std::time::Instant::now();
    super::readiness::wait_for_release(
        || unsafe {
            if GetForegroundWindow() != origin {
                return Err("Paste cancelled because the active window changed".into());
            }
            if GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 {
                return Err("Paste cancelled with Escape".into());
            }
            if expected_sequence
                .is_some_and(|expected| crate::clipboard::native::sequence() != expected)
            {
                return Err(
                    "Clipboard changed while waiting for key release; no paste shortcut was sent"
                        .into(),
                );
            }
            Ok([VK_MENU, VK_CONTROL, VK_SHIFT, VK_LWIN, VK_RWIN]
                .iter()
                .all(|key| GetAsyncKeyState(key.0 as i32) >= 0))
        },
        || started.elapsed(),
        || std::thread::sleep(Duration::from_millis(10)),
    )
}

pub fn inject(
    target: isize,
    expected_pid: u32,
    enter: bool,
    expected_sequence: u32,
) -> Result<(), String> {
    unsafe {
        validate_target(target, expected_pid)?;
        // Recheck immediately before input in case a new modifier was pressed during focus handoff.
        wait_for_modifiers(Some(expected_sequence))?;
        if GetForegroundWindow() != HWND(target as *mut _) {
            return Err("Paste target lost focus; no paste shortcut was sent".into());
        }
        super::sequence::guard_sequence(
            expected_sequence,
            crate::clipboard::native::sequence(),
            || {
                send(&[
                    (VK_CONTROL, false),
                    (VIRTUAL_KEY(0x56), false),
                    (VIRTUAL_KEY(0x56), true),
                    (VK_CONTROL, true),
                ])
            },
        )?;
        if enter {
            std::thread::sleep(Duration::from_millis(80));
            if GetForegroundWindow() != HWND(target as *mut _) {
                return Err("Paste shortcut sent, but target lost focus before Enter".into());
            }
            if crate::clipboard::native::sequence() != expected_sequence {
                return Err("Paste shortcut sent, but clipboard changed before Enter".into());
            }
            send(&[(VK_RETURN, false), (VK_RETURN, true)])?;
        }
        Ok(())
    }
}
pub fn open_external(target: &str) -> Result<(), String> {
    unsafe {
        if target.contains('\0') {
            return Err("Target contains a null character".into());
        }
        let target: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let result = windows::Win32::UI::Shell::ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(target.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
        if result.0 as isize <= 32 {
            return Err(format!(
                "Windows could not open the selected target (code {})",
                result.0 as isize
            ));
        }
        Ok(())
    }
}
