"""Small native Windows tray shell for the YouTube Music presence service."""

import ctypes
import logging
from pathlib import Path
from ctypes import wintypes

from presence import PresenceService, logger

if hasattr(logging, "NullHandler"):
    logger.addHandler(logging.NullHandler())
logger.propagate = False

user32 = ctypes.WinDLL("user32", use_last_error=True)
shell32 = ctypes.WinDLL("shell32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)

WM_DESTROY = 0x0002
WM_NULL = 0x0000
WM_APP = 0x8000
WM_TRAY = WM_APP + 1
WM_LBUTTONUP = 0x0202
WM_LBUTTONDBLCLK = 0x0203
WM_RBUTTONUP = 0x0205
WM_CONTEXTMENU = 0x007B
WM_COMMAND = 0x0111
WM_QUIT = 0x0012

NIM_ADD = 0x00000000
NIM_MODIFY = 0x00000001
NIM_DELETE = 0x00000002
NIF_MESSAGE = 0x00000001
NIF_ICON = 0x00000002
NIF_TIP = 0x00000004
NIF_INFO = 0x00000010
NIIF_INFO = 0x00000001
NIIF_WARNING = 0x00000002

MF_STRING = 0x00000000
MF_SEPARATOR = 0x00000800
MF_CHECKED = 0x00000008
TPM_RIGHTBUTTON = 0x0002
TPM_RETURNCMD = 0x0100
IDI_APPLICATION = 32512
IMAGE_ICON = 1
LR_LOADFROMFILE = 0x0010
LR_DEFAULTSIZE = 0x0040

ID_TOGGLE = 1001
ID_EXIT = 1002
WINDOW_CLASS = "YTMDiscordPresenceTrayWindow"

LRESULT = ctypes.c_ssize_t
WPARAM = ctypes.c_size_t
LPARAM = ctypes.c_ssize_t
WNDPROC = ctypes.WINFUNCTYPE(LRESULT, wintypes.HWND, wintypes.UINT, WPARAM, LPARAM)


class POINT(ctypes.Structure):
    _fields_ = [("x", wintypes.LONG), ("y", wintypes.LONG)]


class MSG(ctypes.Structure):
    _fields_ = [
        ("hwnd", wintypes.HWND),
        ("message", wintypes.UINT),
        ("wParam", WPARAM),
        ("lParam", LPARAM),
        ("time", wintypes.DWORD),
        ("pt", POINT),
        ("lPrivate", wintypes.DWORD),
    ]


class GUID(ctypes.Structure):
    _fields_ = [
        ("Data1", wintypes.DWORD),
        ("Data2", wintypes.WORD),
        ("Data3", wintypes.WORD),
        ("Data4", ctypes.c_ubyte * 8),
    ]


class NOTIFYICONDATAW(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.DWORD),
        ("hWnd", wintypes.HWND),
        ("uID", wintypes.UINT),
        ("uFlags", wintypes.UINT),
        ("uCallbackMessage", wintypes.UINT),
        ("hIcon", wintypes.HICON),
        ("szTip", wintypes.WCHAR * 128),
        ("dwState", wintypes.DWORD),
        ("dwStateMask", wintypes.DWORD),
        ("szInfo", wintypes.WCHAR * 256),
        ("uTimeoutOrVersion", wintypes.UINT),
        ("szInfoTitle", wintypes.WCHAR * 64),
        ("dwInfoFlags", wintypes.DWORD),
        ("guidItem", GUID),
        ("hBalloonIcon", wintypes.HICON),
    ]


class WNDCLASSW(ctypes.Structure):
    _fields_ = [
        ("style", wintypes.UINT),
        ("lpfnWndProc", WNDPROC),
        ("cbClsExtra", ctypes.c_int),
        ("cbWndExtra", ctypes.c_int),
        ("hInstance", wintypes.HINSTANCE),
        ("hIcon", wintypes.HICON),
        ("hCursor", wintypes.HANDLE),
        ("hbrBackground", wintypes.HBRUSH),
        ("lpszMenuName", wintypes.LPCWSTR),
        ("lpszClassName", wintypes.LPCWSTR),
    ]


user32.DefWindowProcW.argtypes = [wintypes.HWND, wintypes.UINT, WPARAM, LPARAM]
user32.DefWindowProcW.restype = LRESULT
user32.CreateWindowExW.restype = wintypes.HWND
user32.CreateWindowExW.argtypes = [
    wintypes.DWORD, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.DWORD,
    ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
    wintypes.HWND, wintypes.HMENU, wintypes.HINSTANCE, wintypes.LPVOID,
]
user32.RegisterClassW.argtypes = [ctypes.POINTER(WNDCLASSW)]
user32.RegisterClassW.restype = wintypes.ATOM
user32.GetMessageW.argtypes = [ctypes.POINTER(MSG), wintypes.HWND, wintypes.UINT, wintypes.UINT]
user32.GetMessageW.restype = ctypes.c_int
user32.TranslateMessage.argtypes = [ctypes.POINTER(MSG)]
user32.DispatchMessageW.argtypes = [ctypes.POINTER(MSG)]
user32.PostQuitMessage.argtypes = [ctypes.c_int]
user32.DestroyWindow.argtypes = [wintypes.HWND]
user32.LoadIconW.argtypes = [wintypes.HINSTANCE, wintypes.LPCWSTR]
user32.LoadIconW.restype = wintypes.HICON
user32.LoadImageW.argtypes = [wintypes.HINSTANCE, wintypes.LPCWSTR, wintypes.UINT,
                              ctypes.c_int, ctypes.c_int, wintypes.UINT]
user32.LoadImageW.restype = wintypes.HANDLE
user32.DestroyIcon.argtypes = [wintypes.HICON]
user32.CreatePopupMenu.restype = wintypes.HMENU
user32.AppendMenuW.argtypes = [wintypes.HMENU, wintypes.UINT, WPARAM, wintypes.LPCWSTR]
user32.TrackPopupMenu.argtypes = [
    wintypes.HMENU, wintypes.UINT, ctypes.c_int, ctypes.c_int, ctypes.c_int,
    wintypes.HWND, wintypes.LPVOID,
]
user32.TrackPopupMenu.restype = wintypes.UINT
user32.DestroyMenu.argtypes = [wintypes.HMENU]
user32.GetCursorPos.argtypes = [ctypes.POINTER(POINT)]
user32.SetForegroundWindow.argtypes = [wintypes.HWND]
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, WPARAM, LPARAM]
shell32.Shell_NotifyIconW.argtypes = [wintypes.DWORD, ctypes.POINTER(NOTIFYICONDATAW)]
shell32.Shell_NotifyIconW.restype = wintypes.BOOL


class TrayApplication:
    def __init__(self):
        self.service = PresenceService()
        self.hwnd = None
        self.icon_added = False
        icon_path = Path(__file__).with_name("mikuicon_1024x1024.ico")
        self.icon_handle = (
            user32.LoadImageW(None, str(icon_path), IMAGE_ICON, 0, 0,
                              LR_LOADFROMFILE | LR_DEFAULTSIZE)
            if icon_path.exists() else None
        )
        if not self.icon_handle:
            self.icon_handle = user32.LoadIconW(
                None, ctypes.cast(ctypes.c_void_p(IDI_APPLICATION), wintypes.LPCWSTR)
            )
        self.callback = WNDPROC(self.window_proc)

    def _notify_data(self, flags):
        data = NOTIFYICONDATAW()
        data.cbSize = ctypes.sizeof(NOTIFYICONDATAW)
        data.hWnd = self.hwnd
        data.uID = 1
        data.uFlags = flags
        data.uCallbackMessage = WM_TRAY
        data.hIcon = self.icon_handle
        data.szTip = ("YouTube Music → Discord: ВКЛЮЧЕНО" if self.service.active
                      else "YouTube Music → Discord: ВЫКЛЮЧЕНО")
        return data

    def update_icon(self):
        flags = NIF_MESSAGE | NIF_ICON | NIF_TIP
        command = NIM_MODIFY if self.icon_added else NIM_ADD
        data = self._notify_data(flags)
        ok = shell32.Shell_NotifyIconW(command, ctypes.byref(data))
        self.icon_added = bool(ok) or self.icon_added

    def show_balloon(self, message, warning=False):
        data = self._notify_data(NIF_INFO | NIF_TIP)
        data.szInfo = str(message)[:255]
        data.szInfoTitle = "YouTube Music → Discord"
        data.dwInfoFlags = NIIF_WARNING if warning else NIIF_INFO
        shell32.Shell_NotifyIconW(NIM_MODIFY, ctypes.byref(data))

    def toggle(self):
        if self.service.active:
            self.service.stop()
            self.show_balloon("Работа отключена")
        elif self.service.start():
            self.show_balloon("Работа включена")
        else:
            self.show_balloon(self.service.last_error or "Не удалось запустить сервис", True)
        self.update_icon()

    def show_menu(self):
        menu = user32.CreatePopupMenu()
        if not menu:
            return
        if self.service.active:
            label = "Отключить отображение музыки"
            flags = MF_STRING | MF_CHECKED
        else:
            label = "Включить отображение музыки"
            flags = MF_STRING
        user32.AppendMenuW(menu, flags, ID_TOGGLE, label)
        user32.AppendMenuW(menu, MF_SEPARATOR, 0, None)
        user32.AppendMenuW(menu, MF_STRING, ID_EXIT, "Выход")

        point = POINT()
        user32.GetCursorPos(ctypes.byref(point))
        user32.SetForegroundWindow(self.hwnd)
        command = user32.TrackPopupMenu(
            menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, point.x, point.y, 0, self.hwnd, None
        )
        user32.PostMessageW(self.hwnd, WM_NULL, 0, 0)
        user32.DestroyMenu(menu)

        if command == ID_TOGGLE:
            self.toggle()
        elif command == ID_EXIT:
            user32.DestroyWindow(self.hwnd)

    def window_proc(self, hwnd, message, wparam, lparam):
        if message == WM_TRAY:
            event = lparam & 0xFFFF
            if event in (WM_LBUTTONUP, WM_LBUTTONDBLCLK):
                self.toggle()
                return 0
            if event in (WM_RBUTTONUP, WM_CONTEXTMENU):
                self.show_menu()
                return 0
        if message == WM_DESTROY:
            if self.icon_added:
                shell32.Shell_NotifyIconW(NIM_DELETE, ctypes.byref(self._notify_data(0)))
                self.icon_added = False
            if self.icon_handle:
                user32.DestroyIcon(self.icon_handle)
                self.icon_handle = None
            self.service.stop()
            user32.PostQuitMessage(0)
            return 0
        if message == WM_COMMAND:
            command = wparam & 0xFFFF
            if command == ID_TOGGLE:
                self.toggle()
            elif command == ID_EXIT:
                user32.DestroyWindow(hwnd)
            return 0
        return user32.DefWindowProcW(hwnd, message, wparam, lparam)

    def run(self):
        instance = kernel32.GetModuleHandleW(None)
        window_class = WNDCLASSW()
        window_class.lpfnWndProc = self.callback
        window_class.hInstance = instance
        window_class.lpszClassName = WINDOW_CLASS
        atom = user32.RegisterClassW(ctypes.byref(window_class))
        if not atom and ctypes.get_last_error() != 1410:  # already registered
            raise ctypes.WinError(ctypes.get_last_error())

        # HWND_MESSAGE creates a message-only, invisible window for tray callbacks.
        message_parent = ctypes.cast(ctypes.c_void_p(-3), wintypes.HWND)
        self.hwnd = user32.CreateWindowExW(
            0, WINDOW_CLASS, WINDOW_CLASS, 0,
            0, 0, 0, 0, message_parent, None, instance, None,
        )
        if not self.hwnd:
            raise ctypes.WinError(ctypes.get_last_error())

        self.update_icon()
        if not self.icon_added:
            raise ctypes.WinError(ctypes.get_last_error())

        if self.service.start():
            self.update_icon()
        else:
            self.update_icon()
            self.show_balloon(self.service.last_error or "Не удалось подключиться к Discord", True)

        message = MSG()
        while True:
            result = user32.GetMessageW(ctypes.byref(message), None, 0, 0)
            if result <= 0:
                break
            user32.TranslateMessage(ctypes.byref(message))
            user32.DispatchMessageW(ctypes.byref(message))


def main():
    TrayApplication().run()


if __name__ == "__main__":
    main()
