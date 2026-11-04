"""Real Win32 clipboard fixtures and native editor, exclusively for isolated QA."""
import base64
import ctypes as c
from ctypes import wintypes as w
import hashlib
import io
import json
from pathlib import Path
import struct
import sys
import time
import tkinter as tk
from PIL import Image

base = Path(sys.argv[1]).resolve()
base.mkdir(parents=True, exist_ok=True)
root = tk.Tk()
root.title('ClipFlow formats QA target')
root.geometry('580x240+120+120')
editor = tk.Text(root)
editor.pack(fill='both', expand=True)
u, k = c.windll.user32, c.windll.kernel32
for name, args, result in [
    ('OpenClipboard', [w.HWND], w.BOOL), ('CloseClipboard', [], w.BOOL),
    ('EmptyClipboard', [], w.BOOL), ('SetClipboardData', [w.UINT, w.HANDLE], w.HANDLE),
    ('GetClipboardData', [w.UINT], w.HANDLE), ('RegisterClipboardFormatW', [w.LPCWSTR], w.UINT),
    ('IsClipboardFormatAvailable', [w.UINT], w.BOOL),
    ('GetClipboardSequenceNumber', [], w.DWORD),
    ('GetAncestor', [w.HWND, w.UINT], w.HWND), ('GetForegroundWindow', [], w.HWND),
    ('SetForegroundWindow', [w.HWND], w.BOOL), ('BringWindowToTop', [w.HWND], w.BOOL),
    ('GetWindowThreadProcessId', [w.HWND, c.POINTER(w.DWORD)], w.DWORD),
    ('AttachThreadInput', [w.DWORD, w.DWORD, w.BOOL], w.BOOL),
    ('FindWindowW', [w.LPCWSTR, w.LPCWSTR], w.HWND), ('IsWindowVisible', [w.HWND], w.BOOL),
]:
    fn = getattr(u, name)
    fn.argtypes, fn.restype = args, result
for name, args, result in [
    ('GlobalAlloc', [w.UINT, c.c_size_t], w.HGLOBAL),
    ('GlobalLock', [w.HGLOBAL], c.c_void_p), ('GlobalUnlock', [w.HGLOBAL], w.BOOL),
    ('GlobalSize', [w.HGLOBAL], c.c_size_t), ('GlobalFree', [w.HGLOBAL], w.HGLOBAL),
    ('GetCurrentThreadId', [], w.DWORD),
]:
    fn = getattr(k, name)
    fn.argtypes, fn.restype = args, result
formats = {name: u.RegisterClipboardFormatW(name) for name in ['HTML Format', 'Rich Text Format', 'PNG']}

class KI(c.Structure):
    _fields_ = [('vk', w.WORD), ('scan', w.WORD), ('flags', w.DWORD), ('time', w.DWORD), ('extra', c.c_size_t)]
class MI(c.Structure):
    _fields_ = [('x', w.LONG), ('y', w.LONG), ('data', w.DWORD), ('flags', w.DWORD), ('time', w.DWORD), ('extra', c.c_size_t)]
class U(c.Union):
    _fields_ = [('ki', KI), ('mi', MI)]
class Input(c.Structure):
    _fields_ = [('type', w.DWORD), ('value', U)]
u.SendInput.argtypes = [w.UINT, c.POINTER(Input), c.c_int]

def open_clip():
    for _ in range(100):
        if u.OpenClipboard(root.winfo_id()):
            return
        time.sleep(.01)
    raise OSError('OpenClipboard timed out')

def publish(values):
    open_clip()
    try:
        if not u.EmptyClipboard():
            raise OSError('EmptyClipboard failed')
        for fmt, data in values:
            h = k.GlobalAlloc(0x42, len(data))
            ptr = k.GlobalLock(h)
            if not ptr:
                raise OSError('GlobalLock failed')
            c.memmove(ptr, data, len(data))
            k.GlobalUnlock(h)
            if not u.SetClipboardData(fmt, h):
                k.GlobalFree(h)
                raise OSError('SetClipboardData failed')
    finally:
        u.CloseClipboard()

def read_clip():
    result = {}
    open_clip()
    try:
        for name, fmt in {'text': 13, 'files_raw': 15, **formats}.items():
            if not u.IsClipboardFormatAvailable(fmt):
                continue
            h = u.GetClipboardData(fmt)
            if h:
                ptr = k.GlobalLock(h)
                try:
                    data = c.string_at(ptr, k.GlobalSize(h))
                finally:
                    k.GlobalUnlock(h)
                result[name] = base64.b64encode(data).decode()
                if name == 'PNG':
                    im = Image.open(io.BytesIO(data)).convert('RGBA')
                    result['image'] = {'width': im.width, 'height': im.height, 'rgba_sha256': hashlib.sha256(im.tobytes()).hexdigest()}
    finally:
        u.CloseClipboard()
    result['sequence'] = u.GetClipboardSequenceNumber()
    return result

def focus():
    root.deiconify()
    root.lift()
    editor.focus_force()
    root.update()
    window = u.GetAncestor(root.winfo_id(), 2)
    current = k.GetCurrentThreadId()
    foreground = u.GetWindowThreadProcessId(u.GetForegroundWindow(), None)
    attached = current != foreground and u.AttachThreadInput(current, foreground, True)
    try:
        u.BringWindowToTop(window)
        u.SetForegroundWindow(window)
    finally:
        if attached:
            u.AttachThreadInput(current, foreground, False)
    editor.focus_force()
    root.update()

last = None
details = {}
def tick():
    global last, details
    try:
        source = base / 'command.json'
        cmd = json.loads(source.read_text(encoding='utf-8')) if source.exists() else {}
        if cmd.get('token') != last:
            last = cmd.get('token')
            details = {}
            action = cmd.get('action')
            if action == 'publish':
                publish([(int(fmt), base64.b64decode(value)) for fmt, value in cmd['values']])
            elif action == 'read':
                details = read_clip()
            elif action == 'focus':
                focus()
            elif action == 'clear':
                editor.delete('1.0', 'end')
            elif action == 'hotkey':
                values = [Input(1, U(ki=KI(vk=vk, flags=flag))) for vk, flag in [(0x12, 0), (0x56, 0), (0x56, 2), (0x12, 2)]]
                if u.SendInput(4, (Input * 4)(*values), c.sizeof(Input)) != 4:
                    raise OSError('SendInput hotkey failed')
                started = time.perf_counter()
                while time.perf_counter() - started < 3:
                    window = u.FindWindowW(None, 'ClipFlow Quick paste')
                    if window and u.IsWindowVisible(window):
                        break
                    time.sleep(.002)
            elif action == 'fixture_image':
                im = Image.new('RGBA', (13, 9))
                seed = int(cmd.get('seed', 0))
                im.putdata([((x * 17 + seed) % 256, (y * 31 + seed // 256) % 256, ((x + y) * 19 + seed // 65536) % 256, 255) for y in range(9) for x in range(13)])
                out = io.BytesIO()
                im.save(out, 'PNG')
                (base / 'fixture.png').write_bytes(out.getvalue())
                details = {'image': {'width': 13, 'height': 9, 'rgba_sha256': hashlib.sha256(im.tobytes()).hexdigest()}}
                publish([(formats['PNG'], out.getvalue())])
            elif action == 'quit':
                root.destroy()
                return
    except Exception as error:
        details = {'error': str(error)}
    state = {'token': last, 'editor_text': editor.get('1.0', 'end-1c'), 'formats': formats,
             'foreground_matches': u.GetForegroundWindow() == u.GetAncestor(root.winfo_id(), 2), **details}
    try:
        (base / 'state.json').write_text(json.dumps(state), encoding='utf-8')
    except OSError:
        pass
    root.after(50, tick)
root.after(0, tick)
root.mainloop()
