#![allow(dead_code)]

use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, HANDLE, HGLOBAL, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    OpenClipboard, RegisterClipboardFormatW, RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GlobalSize, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, SetFocus, KEYBD_EVENT_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow,
    GetMessageW, GetWindowThreadProcessId, PostQuitMessage, RegisterClassW,
    SetForegroundWindow, TranslateMessage, MSG, WNDCLASSW,
    WS_OVERLAPPED, CW_USEDEFAULT,
};

// Tracks the last active window before ClipFlow was summoned
pub static LAST_ACTIVE_HWND: AtomicIsize = AtomicIsize::new(0);

/// Retries opening the clipboard up to 10 times to prevent access conflicts
pub unsafe fn open_clipboard_with_retry() -> bool {
    for _ in 0..10 {
        if OpenClipboard(None).is_ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    false
}

pub unsafe fn get_active_app_name() -> Option<String> {
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        PROCESS_NAME_FORMAT,
    };
    use windows::Win32::Foundation::CloseHandle;

    let hwnd = GetForegroundWindow();
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    let name_opt = if QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_FORMAT(0),
        windows::core::PWSTR(buffer.as_mut_ptr()),
        &mut size,
    ).is_ok() {
        let path_str = String::from_utf16_lossy(&buffer[..size as usize]);
        let filename = std::path::Path::new(&path_str)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("App")
            .to_string();
        Some(filename)
    } else {
        None
    };
    let _ = CloseHandle(process);
    name_opt
}

pub unsafe fn read_clipboard_text() -> Option<String> {
    if !open_clipboard_with_retry() {
        return None;
    }
    let mut text_opt = None;
    if let Ok(handle) = GetClipboardData(13) /* CF_UNICODETEXT */ {
        if !handle.0.is_null() {
            let ptr = GlobalLock(HGLOBAL(handle.0));
            if !ptr.is_null() {
                let u16_slice = std::slice::from_raw_parts(ptr as *const u16, 2_000_000);
                let len = u16_slice.iter().position(|&c| c == 0).unwrap_or(0);
                text_opt = Some(String::from_utf16_lossy(&u16_slice[..len]));
                let _ = GlobalUnlock(HGLOBAL(handle.0));
            }
        }
    }
    let _ = CloseClipboard();
    text_opt
}

pub unsafe fn read_clipboard_image() -> Option<(Vec<u8>, Vec<u8>, u32, u32)> {
    if !open_clipboard_with_retry() {
        return None;
    }

    let mut decoded_img: Option<image::DynamicImage> = None;

    // 1. Try registered PNG format (popular in modern browsers and screenshot tools)
    let png_wide: Vec<u16> = "PNG\0".encode_utf16().collect();
    let png_format = RegisterClipboardFormatW(PCWSTR(png_wide.as_ptr()));
    if png_format != 0 {
        if let Ok(handle) = GetClipboardData(png_format) {
            if !handle.0.is_null() {
                let ptr = GlobalLock(HGLOBAL(handle.0));
                let size = GlobalSize(HGLOBAL(handle.0));
                if !ptr.is_null() && size > 8 {
                    let slice = std::slice::from_raw_parts(ptr as *const u8, size);
                    if let Ok(img) = image::load_from_memory(slice) {
                        decoded_img = Some(img);
                    }
                    let _ = GlobalUnlock(HGLOBAL(handle.0));
                }
            }
        }
    }

    // 2. Try CF_DIB (8) or CF_DIBV5 (17) if PNG was not found
    if decoded_img.is_none() {
        let dib_handle = GetClipboardData(8).or_else(|_| GetClipboardData(17));
        if let Ok(handle) = dib_handle {
            if !handle.0.is_null() {
                let ptr = GlobalLock(HGLOBAL(handle.0));
                let size = GlobalSize(HGLOBAL(handle.0));
                if !ptr.is_null() && size > 40 {
                    let dib_slice = std::slice::from_raw_parts(ptr as *const u8, size);
                    
                    let header_size = u32::from_le_bytes([dib_slice[0], dib_slice[1], dib_slice[2], dib_slice[3]]);
                    let width = i32::from_le_bytes([dib_slice[4], dib_slice[5], dib_slice[6], dib_slice[7]]);
                    let height = i32::from_le_bytes([dib_slice[8], dib_slice[9], dib_slice[10], dib_slice[11]]);
                    let bit_count = u16::from_le_bytes([dib_slice[14], dib_slice[15]]);
                    let compression = u32::from_le_bytes([dib_slice[16], dib_slice[17], dib_slice[18], dib_slice[19]]);
                    let clr_used = u32::from_le_bytes([dib_slice[32], dib_slice[33], dib_slice[34], dib_slice[35]]);

                    // Method A: Construct BMP header and let image crate decode
                    let mut bmp_data = Vec::with_capacity(14 + size);
                    bmp_data.extend_from_slice(b"BM");
                    let file_size = (14 + size) as u32;
                    bmp_data.extend_from_slice(&file_size.to_le_bytes());
                    bmp_data.extend_from_slice(&[0, 0, 0, 0]);

                    let palette_size = if clr_used > 0 {
                        clr_used * 4
                    } else if bit_count <= 8 {
                        (1u32 << bit_count) * 4
                    } else if compression == 3 /* BI_BITFIELDS */ && header_size == 40 {
                        12
                    } else {
                        0
                    };

                    let off_bits = 14 + header_size + palette_size;
                    bmp_data.extend_from_slice(&off_bits.to_le_bytes());
                    bmp_data.extend_from_slice(dib_slice);

                    if let Ok(img) = image::load_from_memory(&bmp_data) {
                        decoded_img = Some(img);
                    } else if bit_count == 32 && width > 0 && height != 0 {
                        // Method B: Raw 32-bit BGRA fallback
                        let w = width.abs() as u32;
                        let h = height.abs() as u32;
                        let pixel_offset = (header_size + palette_size) as usize;
                        if dib_slice.len() >= pixel_offset + (w * h * 4) as usize {
                            let mut rgba = image::RgbaImage::new(w, h);
                            let pixel_data = &dib_slice[pixel_offset..];
                            for y in 0..h {
                                let src_y = if height > 0 { h - 1 - y } else { y };
                                let row_start = (src_y * w * 4) as usize;
                                for x in 0..w {
                                    let px = row_start + (x * 4) as usize;
                                    if px + 3 < pixel_data.len() {
                                        let b = pixel_data[px];
                                        let g = pixel_data[px + 1];
                                        let r = pixel_data[px + 2];
                                        let a = pixel_data[px + 3];
                                        let alpha = if a == 0 { 255 } else { a };
                                        rgba.put_pixel(x, y, image::Rgba([r, g, b, alpha]));
                                    }
                                }
                            }
                            decoded_img = Some(image::DynamicImage::ImageRgba8(rgba));
                        }
                    }
                    let _ = GlobalUnlock(HGLOBAL(handle.0));
                } else {
                    let _ = GlobalUnlock(HGLOBAL(handle.0));
                }
            }
        }
    }

    let _ = CloseClipboard();

    if let Some(img) = decoded_img {
        let (w, h) = (img.width(), img.height());
        let mut png_bytes = Vec::new();
        let _ = img.write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png);

        // High quality preview thumbnail (crystal-clear 100% sharpness on all displays)
        let thumb_bytes = if w <= 960 && h <= 960 {
            png_bytes.clone()
        } else {
            let thumb = img.thumbnail(960, 720);
            let mut bytes = Vec::new();
            let _ = thumb.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png);
            bytes
        };

        if !png_bytes.is_empty() {
            return Some((png_bytes, thumb_bytes, w, h));
        }
    }

    None
}

pub unsafe fn set_clipboard_text(text: &str) -> Result<(), Box<dyn std::error::Error>> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes_len = wide.len() * 2;
    let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes_len)?;
    let ptr = GlobalLock(h_mem);
    if ptr.is_null() {
        return Err("Failed to lock global memory".into());
    }
    std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, ptr as *mut u8, bytes_len);
    let _ = GlobalUnlock(h_mem);

    if !open_clipboard_with_retry() {
        return Err("Cannot open clipboard".into());
    }
    EmptyClipboard()?;
    SetClipboardData(13, HANDLE(h_mem.0))?;
    CloseClipboard()?;
    Ok(())
}

pub unsafe fn set_clipboard_image_from_file(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let img = image::open(path)?;
    set_clipboard_dynamic_image(&img)
}

pub unsafe fn set_clipboard_image_bytes(png_bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let img = image::load_from_memory(png_bytes)?;
    set_clipboard_dynamic_image(&img)
}

unsafe fn set_clipboard_dynamic_image(img: &image::DynamicImage) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Encode as BMP to get exact CF_DIB structure (offset 14 onwards)
    let mut bmp_bytes = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut bmp_bytes), image::ImageFormat::Bmp)?;
    if bmp_bytes.len() <= 14 {
        return Err("Failed to generate BMP for clipboard".into());
    }
    let dib_bytes = &bmp_bytes[14..];

    let h_dib = GlobalAlloc(GMEM_MOVEABLE, dib_bytes.len())?;
    let ptr_dib = GlobalLock(h_dib);
    if ptr_dib.is_null() {
        return Err("Failed to lock global memory for DIB".into());
    }
    std::ptr::copy_nonoverlapping(dib_bytes.as_ptr(), ptr_dib as *mut u8, dib_bytes.len());
    let _ = GlobalUnlock(h_dib);

    // 2. Also prepare PNG data for applications that prefer native PNG
    let mut png_bytes = Vec::new();
    let _ = img.write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png);
    let h_png = if !png_bytes.is_empty() {
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, png_bytes.len()) {
            let ptr_png = GlobalLock(h);
            if !ptr_png.is_null() {
                std::ptr::copy_nonoverlapping(png_bytes.as_ptr(), ptr_png as *mut u8, png_bytes.len());
                let _ = GlobalUnlock(h);
                Some(h)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    if !open_clipboard_with_retry() {
        return Err("Cannot open clipboard".into());
    }
    EmptyClipboard()?;
    SetClipboardData(8 /* CF_DIB */, HANDLE(h_dib.0))?;

    let png_wide: Vec<u16> = "PNG\0".encode_utf16().collect();
    let png_format = RegisterClipboardFormatW(PCWSTR(png_wide.as_ptr()));
    if png_format != 0 {
        if let Some(h) = h_png {
            let _ = SetClipboardData(png_format, HANDLE(h.0));
        }
    }

    CloseClipboard()?;
    Ok(())
}

pub unsafe fn simulate_ctrl_v() {
    let hwnd_val = LAST_ACTIVE_HWND.load(Ordering::SeqCst);
    if hwnd_val != 0 {
        let hwnd = HWND(hwnd_val as _);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(hwnd);
        std::thread::sleep(std::time::Duration::from_millis(60));
    }

    // Ctrl + V simulation
    keybd_event(0x11 /* VK_CONTROL */, 0, KEYBD_EVENT_FLAGS(0), 0);
    std::thread::sleep(std::time::Duration::from_millis(15));
    keybd_event(0x56 /* VK_V */, 0, KEYBD_EVENT_FLAGS(0), 0);
    std::thread::sleep(std::time::Duration::from_millis(20));
    keybd_event(0x56 /* VK_V */, 0, KEYBD_EVENT_FLAGS(2) /* KEYEVENTF_KEYUP */, 0);
    keybd_event(0x11 /* VK_CONTROL */, 0, KEYBD_EVENT_FLAGS(2) /* KEYEVENTF_KEYUP */, 0);
}

// Window procedure for listening to WM_CLIPBOARDUPDATE
static mut LISTENER_CALLBACK: Option<Box<dyn Fn() + Send + 'static>> = None;

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    const WM_CLIPBOARDUPDATE: u32 = 0x031D;
    const WM_DESTROY: u32 = 0x0002;

    if msg == WM_CLIPBOARDUPDATE {
        if let Some(cb) = unsafe { &*std::ptr::addr_of!(LISTENER_CALLBACK) } {
            cb();
        }
        return LRESULT(0);
    } else if msg == WM_DESTROY {
        let _ = RemoveClipboardFormatListener(hwnd);
        PostQuitMessage(0);
        return LRESULT(0);
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn start_clipboard_listener<F>(callback: F)
where
    F: Fn() + Send + 'static,
{
    std::thread::spawn(move || unsafe {
        LISTENER_CALLBACK = Some(Box::new(callback));

        let class_name: Vec<u16> = "ClipFlowListenerClass\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR("ClipFlowWatcher\0".encode_utf16().collect::<Vec<u16>>().as_ptr()),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            None,
            None,
        );

        if let Ok(h) = hwnd {
            let _ = AddClipboardFormatListener(h);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    });
}
