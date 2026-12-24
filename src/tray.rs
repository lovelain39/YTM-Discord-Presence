use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

static ONLINE: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
const CALLBACK: u32 = WM_APP + 1;

pub fn connected(value: bool) {
    ONLINE.store(value, Ordering::Relaxed);
}

pub fn error(message: &str) {
    let text: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(null_mut(), text.as_ptr(), w!("Music"), MB_ICONERROR);
    }
}

unsafe extern "system" fn window(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            id if id != 0 && id == TASKBAR_CREATED.load(Ordering::Relaxed) => {
                PostMessageW(hwnd, CALLBACK + 1, 0, 0);
                0
            }
            CALLBACK if lp as u32 == WM_LBUTTONUP => {
                crate::panel::show(hwnd);
                0
            }
            CALLBACK if lp as u32 == WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return 0;
                }
                AppendMenuW(menu, MF_STRING, 2, w!("Open"));
                AppendMenuW(menu, MF_STRING, 1, w!("Exit"));
                let mut p = POINT::default();
                GetCursorPos(&mut p);
                SetForegroundWindow(hwnd);
                let cmd = TrackPopupMenu(
                    menu,
                    TPM_RIGHTBUTTON | TPM_RETURNCMD,
                    p.x,
                    p.y,
                    0,
                    hwnd,
                    null(),
                );
                DestroyMenu(menu);
                if cmd == 1 {
                    DestroyWindow(hwnd);
                } else if cmd == 2 {
                    crate::panel::show(hwnd);
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => crate::panel::message(hwnd, msg, wp, lp, ONLINE.load(Ordering::Relaxed)),
        }
    }
}

pub fn run(rx: tokio::sync::watch::Receiver<Option<crate::Activity>>) {
    crate::panel::init(rx);
    // All window and icon handles belong to this message-loop thread.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            style: CS_DROPSHADOW,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpfnWndProc: Some(window),
            hInstance: instance,
            lpszClassName: w!("YTMusicPresenceRust"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.lpszClassName,
            w!("Music"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return error("Could not create the system tray window.");
        }
        crate::panel::setup_window(hwnd);

        // The bundled ICO contains a single 32x32 image after its directory.
        let image = include_bytes!("../mikuicon_1024x1024.ico")[22..].to_vec();
        let icon = CreateIconFromResourceEx(
            image.as_ptr(),
            image.len() as u32,
            1,
            0x30000,
            0,
            0,
            LR_DEFAULTCOLOR,
        );
        if icon.is_null() {
            return error("Could not load the system tray icon.");
        }
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: CALLBACK,
            hIcon: icon,
            ..Default::default()
        };
        TASKBAR_CREATED.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );
        SetTimer(hwnd, 1, 1000, None);
        let mut shown = None;
        let mut msg = MSG::default();
        loop {
            let online = ONLINE.load(Ordering::Relaxed);
            if shown != Some(online) {
                let label = if online {
                    "YouTube Music — Connected to Discord"
                } else {
                    "YouTube Music — Waiting for Discord"
                };
                data.szTip.fill(0);
                for (dest, c) in data.szTip.iter_mut().zip(label.encode_utf16()) {
                    *dest = c;
                }
                let action = if shown.is_none() { NIM_ADD } else { NIM_MODIFY };
                shown = (Shell_NotifyIconW(action, &data) != 0).then_some(online);
            }
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.message == CALLBACK + 1 {
                shown = None;
            }
        }
        Shell_NotifyIconW(NIM_DELETE, &data);
        DestroyIcon(icon);
    }
}

#[test]
#[ignore = "Interactive tray preview; exit from the tray menu"]
fn preview() {
    let track = crate::Track {
        title: std::env::var("YTM_PREVIEW_TITLE").unwrap_or_else(|_| "Midnight City".into()),
        artist: std::env::var("YTM_PREVIEW_ARTIST").unwrap_or_else(|_| "M83".into()),
        artwork: std::env::var("YTM_PREVIEW_ARTWORK").unwrap_or_default(),
        duration: 243.,
        current_time: 86.,
        playing: std::env::var_os("YTM_PREVIEW_PAUSED").is_none(),
        ..Default::default()
    };
    let (_tx, rx) = tokio::sync::watch::channel(track.activity(crate::now()));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    runtime.spawn(crate::cover::run(rx.clone()));
    connected(true);
    run(rx);
}
