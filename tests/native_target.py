"""Isolated native paste target for smoke QA; never part of the application."""
import ctypes
import json
from pathlib import Path
import sys
import tkinter as tk
import time
from ctypes import wintypes

directory = Path(sys.argv[1]).resolve()
directory.mkdir(parents=True, exist_ok=True)
root = tk.Tk()
root.title('ClipFlow QA paste target')
root.geometry('540x220+80+80')
editor = tk.Text(root, font=('Segoe UI', 14))
editor.pack(fill='both', expand=True)
last = None
last_hotkey_ms = None
last_hold_sequence_before = None
last_hold_sequence_during = None
user32 = ctypes.windll.user32
user32.GetAncestor.argtypes = [wintypes.HWND, wintypes.UINT]
user32.GetAncestor.restype = wintypes.HWND
user32.SetForegroundWindow.argtypes = [wintypes.HWND]
user32.FindWindowW.argtypes = [wintypes.LPCWSTR, wintypes.LPCWSTR]
user32.FindWindowW.restype = wintypes.HWND
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.GetForegroundWindow.restype = wintypes.HWND
user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
user32.AttachThreadInput.argtypes = [wintypes.DWORD, wintypes.DWORD, wintypes.BOOL]
user32.BringWindowToTop.argtypes = [wintypes.HWND]

class KeyboardInput(ctypes.Structure):
    _fields_ = [('vk', wintypes.WORD), ('scan', wintypes.WORD), ('flags', wintypes.DWORD), ('time', wintypes.DWORD), ('extra', ctypes.c_size_t)]

class MouseInput(ctypes.Structure):
    _fields_ = [('x', wintypes.LONG), ('y', wintypes.LONG), ('data', wintypes.DWORD), ('flags', wintypes.DWORD), ('time', wintypes.DWORD), ('extra', ctypes.c_size_t)]

class InputUnion(ctypes.Union):
    _fields_ = [('keyboard', KeyboardInput), ('mouse', MouseInput)]

class Input(ctypes.Structure):
    _fields_ = [('type', wintypes.DWORD), ('value', InputUnion)]

user32.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(Input), ctypes.c_int]

def alt_v():
    global last_hotkey_ms
    values = [Input(1, InputUnion(keyboard=KeyboardInput(vk=vk, flags=flag))) for vk, flag in [(0x12, 0), (0x56, 0), (0x56, 2), (0x12, 2)]]
    started = time.perf_counter()
    if user32.SendInput(4, (Input * 4)(*values), ctypes.sizeof(Input)) != 4:
        raise OSError('SendInput did not accept the QA hotkey')
    last_hotkey_ms = None
    while time.perf_counter() - started < 3:
        window = user32.FindWindowW(None, 'ClipFlow Quick paste')
        if window and user32.IsWindowVisible(window):
            last_hotkey_ms = (time.perf_counter() - started) * 1000
            break
        time.sleep(.002)

def alt_number(number, hold_alt_ms=0):
    global last_hold_sequence_before, last_hold_sequence_during
    if not isinstance(number, int) or not 1 <= number <= 9:
        raise ValueError('Expected a direct paste number from 1 to 9')
    if not isinstance(hold_alt_ms, int) or not 0 <= hold_alt_ms <= 10000:
        raise ValueError('Invalid modifier hold duration')
    key = 0x30 + number
    last_hold_sequence_before = user32.GetClipboardSequenceNumber()
    last_hold_sequence_during = None
    values = [Input(1, InputUnion(keyboard=KeyboardInput(vk=vk, flags=flag))) for vk, flag in [(0x12, 0), (key, 0), (key, 2), (0x12, 2)]]
    if hold_alt_ms:
        try:
            if user32.SendInput(3, (Input * 3)(*values[:3]), ctypes.sizeof(Input)) != 3:
                raise OSError('SendInput did not accept the numbered hotkey')
            time.sleep(hold_alt_ms / 1000)
        finally:
            last_hold_sequence_during = user32.GetClipboardSequenceNumber()
            user32.SendInput(1, (Input * 1)(values[3]), ctypes.sizeof(Input))
    elif user32.SendInput(4, (Input * 4)(*values), ctypes.sizeof(Input)) != 4:
        raise OSError('SendInput did not accept the numbered hotkey')

def tick():
    global last
    try:
        source = directory / 'target-command.json'
        command = json.loads(source.read_text()) if source.exists() else {}
        if command.get('token') != last:
            last = command.get('token')
            action = command.get('action')
            if action == 'clipboard':
                root.clipboard_clear()
                root.clipboard_append(command['text'])
                root.update()
            elif action == 'focus':
                root.deiconify()
                root.lift()
                editor.focus_force()
                root.update()
                window = user32.GetAncestor(root.winfo_id(), 2)
                current = ctypes.windll.kernel32.GetCurrentThreadId()
                foreground = user32.GetWindowThreadProcessId(user32.GetForegroundWindow(), None)
                attached = current != foreground and user32.AttachThreadInput(current, foreground, True)
                try:
                    user32.BringWindowToTop(window)
                    user32.SetForegroundWindow(window)
                    editor.focus_force()
                    root.update()
                finally:
                    if attached:
                        user32.AttachThreadInput(current, foreground, False)
            elif action == 'hotkey':
                alt_v()
            elif action == 'direct_hotkey':
                alt_number(command['number'], command.get('hold_alt_ms', 0))
            elif action == 'clear':
                editor.delete('1.0', 'end')
            elif action == 'quit':
                root.destroy()
                return
        window = user32.GetAncestor(root.winfo_id(), 2)
        quick = user32.FindWindowW(None, 'ClipFlow Quick paste')
        (directory / 'target-state.json').write_text(json.dumps({'token': last, 'text': editor.get('1.0', 'end-1c'), 'hotkey_open_ms': last_hotkey_ms, 'foreground_matches': user32.GetForegroundWindow() == window, 'quickpaste_visible': bool(quick and user32.IsWindowVisible(quick)), 'clipboard_sequence': user32.GetClipboardSequenceNumber(), 'held_sequence_before': last_hold_sequence_before, 'held_sequence_during': last_hold_sequence_during}))
    except (OSError, ValueError, tk.TclError):
        pass
    root.after(100, tick)

root.after(0, tick)
root.mainloop()
