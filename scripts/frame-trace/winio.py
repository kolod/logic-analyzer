"""Windows helpers of the frame trace: find and place the window, move the mouse, press keys.

Only the standard library (ctypes) is used. Everything is for Windows 10/11.
"""

import ctypes
import ctypes.wintypes as wt
import time

user32 = ctypes.windll.user32
winmm = ctypes.windll.winmm

VK_CONTROL = 0x11
VK_HOME = 0x24
VK_ADD = 0x6B  # the + of the numeric pad: it makes the character "+"
MOUSEEVENTF_LEFTDOWN = 0x0002
MOUSEEVENTF_LEFTUP = 0x0004
KEYEVENTF_KEYUP = 0x0002
SW_RESTORE = 9


def setup() -> None:
    """Physical pixels everywhere and a timer of 1 ms."""
    try:
        user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    except (AttributeError, OSError):
        user32.SetProcessDPIAware()
    winmm.timeBeginPeriod(1)


def find_window(pid: int, title_part: str, timeout: float = 30.0) -> int:
    """The handle of the visible top-level window of a process whose title has `title_part`."""
    found = []

    @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def visit(hwnd, _):
        owner = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            buffer = ctypes.create_unicode_buffer(256)
            user32.GetWindowTextW(hwnd, buffer, 256)
            if title_part.lower() in buffer.value.lower():
                found.append(hwnd)
        return True

    deadline = time.time() + timeout
    while time.time() < deadline:
        found.clear()
        user32.EnumWindows(visit, 0)
        if found:
            return found[0]
        time.sleep(0.2)
    raise RuntimeError("the window of the application did not appear")


def place(hwnd: int, x: int, y: int, width: int, height: int) -> None:
    """Restores the window, puts it at a place with a size (outer, physical pixels) and brings it up."""
    user32.ShowWindow(hwnd, SW_RESTORE)
    user32.MoveWindow(hwnd, x, y, width, height, True)
    user32.SetForegroundWindow(hwnd)
    time.sleep(0.5)


def client_rect(hwnd: int) -> tuple[int, int, int, int]:
    """The client area on the screen: x, y, width, height."""
    rect = wt.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(rect))
    origin = wt.POINT(0, 0)
    user32.ClientToScreen(hwnd, ctypes.byref(origin))
    return origin.x, origin.y, rect.right - rect.left, rect.bottom - rect.top


def move_to(x: int, y: int) -> None:
    user32.SetCursorPos(int(x), int(y))


def button(down: bool) -> None:
    user32.mouse_event(MOUSEEVENTF_LEFTDOWN if down else MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)


def key(code: int, control: bool = False) -> None:
    if control:
        user32.keybd_event(VK_CONTROL, 0, 0, 0)
    user32.keybd_event(code, 0, 0, 0)
    time.sleep(0.02)
    user32.keybd_event(code, 0, KEYEVENTF_KEYUP, 0)
    if control:
        user32.keybd_event(VK_CONTROL, 0, KEYEVENTF_KEYUP, 0)


def close(hwnd: int) -> None:
    """Asks the window to close (WM_CLOSE)."""
    user32.PostMessageW(hwnd, 0x0010, 0, 0)


# The pointer of the recording: the system draws the real pointer into the video, whatever its shape. While the
# trace runs the shapes the application uses are replaced by a thin lime bar, so a program can find the pointer in
# every frame; they are put back when the trace ends (or by `python run.py --restore-cursors`).
OCR_NORMAL = 32512
OCR_IBEAM = 32513
OCR_CROSS = 32515
OCR_SIZENWSE = 32642
OCR_SIZENESW = 32643
OCR_SIZEWE = 32644
OCR_SIZENS = 32645
OCR_SIZEALL = 32646
OCR_HAND = 32649
POINTER_SHAPES = (OCR_NORMAL, OCR_IBEAM, OCR_CROSS, OCR_SIZENWSE, OCR_SIZENESW, OCR_SIZEWE, OCR_SIZENS, OCR_SIZEALL, OCR_HAND)
SPI_SETCURSORS = 0x0057
POINTER_SIZE = 32
POINTER_BAR = 4


def _pointer_file(path: str) -> None:
    """A cursor file: 32 x 32, a vertical lime bar in the middle, the hot spot in the middle of the bar."""
    import struct

    size = POINTER_SIZE
    pixels = bytearray()
    for _y in range(size):  # bottom up
        for x in range(size):
            on = size // 2 - POINTER_BAR // 2 <= x < size // 2 + POINTER_BAR // 2
            pixels += bytes((0, 255, 0, 255)) if on else bytes((0, 0, 0, 0))
    mask = bytes(size * (size // 8))  # all zero: the colour decides
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, len(pixels) + len(mask), 0, 0, 0, 0)
    image = header + bytes(pixels) + mask
    entry = struct.pack("<BBBBHHII", size, size, 0, 0, size // 2, size // 2, len(image), 22)
    with open(path, "wb") as f:
        f.write(struct.pack("<HHH", 0, 2, 1) + entry + image)


def use_marker_pointer(folder: str) -> None:
    """Replaces the pointer shapes by the lime bar (see above)."""
    import os

    path = os.path.join(folder, "pointer.cur")
    _pointer_file(path)
    user32.LoadImageW.restype = ctypes.c_void_p
    user32.LoadImageW.argtypes = [ctypes.c_void_p, wt.LPCWSTR, wt.UINT, ctypes.c_int, ctypes.c_int, wt.UINT]
    user32.SetSystemCursor.argtypes = [ctypes.c_void_p, wt.DWORD]
    for shape in POINTER_SHAPES:
        handle = user32.LoadImageW(None, path, 2, 0, 0, 0x10)  # IMAGE_CURSOR, LR_LOADFROMFILE
        if not handle:
            raise OSError(f"the pointer file was not loaded: error {ctypes.get_last_error() or ctypes.GetLastError()}")
        if not user32.SetSystemCursor(handle, shape):
            raise OSError("a pointer shape was not replaced")


def restore_pointer() -> None:
    """Puts the system's pointer shapes back."""
    user32.SystemParametersInfoW(SPI_SETCURSORS, 0, None, 0)
