use crate::Activity;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::watch;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

mod draw;
mod text;

const WIDTH: i32 = 356;
const HEIGHT: i32 = 210;
const PLAYER_HEIGHT: i32 = 118;
static TRACK: OnceLock<watch::Receiver<Option<Activity>>> = OnceLock::new();
static SHARING: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Close,
    Share,
}

thread_local! {
    static SCALE: Cell<f32> = const { Cell::new(1.) };
    static FOCUS: Cell<Option<Action>> = const { Cell::new(None) };
    static GLASS: Cell<bool> = const { Cell::new(false) };
    static ANCHOR: Cell<POINT> = const { Cell::new(POINT{x:0,y:0}) };
    static DISPLAYED: RefCell<Option<Activity>> = const { RefCell::new(None) };
}

fn refresh_track() -> bool {
    let track = TRACK
        .get()
        .and_then(|rx| rx.borrow().clone())
        .filter(Activity::fresh);
    let show_player = track.is_some();
    let changed = DISPLAYED.replace(track).is_some() != show_player;
    if changed {
        FOCUS.set(None);
    }
    changed
}

fn compact() -> bool {
    DISPLAYED.with_borrow(Option::is_none)
}

#[test]
fn idle_collapses_only_when_no_track_is_available() {
    let (tx, rx) = watch::channel(None);
    init(rx);
    assert!(!refresh_track());
    assert!(compact());
    SCALE.set(1.);
    assert!(matches!(hit((46 << 16) | 300), Some(Action::Share)));
    let paused = crate::Track {
        title: "Example".into(),
        playing: false,
        ..Default::default()
    };
    tx.send_replace(paused.activity(crate::now()));
    assert!(refresh_track());
    assert!(!compact());
    assert!(matches!(hit((164 << 16) | 300), Some(Action::Share)));
    tx.send_replace(None);
    assert!(refresh_track());
    assert!(compact());
}

pub fn init(rx: watch::Receiver<Option<Activity>>) {
    let _ = TRACK.set(rx);
}

pub fn sharing() -> bool {
    SHARING.load(Ordering::Relaxed)
}

fn hit(lp: LPARAM) -> Option<Action> {
    let scale = SCALE.get();
    let x = (lp as i16 as f32 / scale) as i32;
    let y = ((lp >> 16) as i16 as f32 / scale) as i32 + if compact() { PLAYER_HEIGHT } else { 0 };
    match (x, y) {
        (305..=342, 10..=48) => Some(Action::Close),
        (14..=342, 132..=196) => Some(Action::Share),
        _ => None,
    }
}

// Resolve this optional user32 API at runtime. Blur-behind keeps the
// rounded region while allowing independent alpha for text and background.
fn blur(hwnd: HWND) -> bool {
    #[repr(C)]
    struct Attribute {
        kind: u32,
        data: *mut [u32; 4],
        size: usize,
    }
    type Apply = unsafe extern "system" fn(HWND, *mut Attribute) -> i32;
    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
    unsafe {
        let dll = GetModuleHandleW(windows_sys::core::w!("user32.dll"));
        let Some(proc) = GetProcAddress(dll, c"SetWindowCompositionAttribute".as_ptr().cast())
        else {
            return false;
        };
        let apply: Apply = std::mem::transmute(proc);
        let mut policy = [ACCENT_ENABLE_BLURBEHIND, 0, 0, 0];
        let mut attr = Attribute {
            kind: WCA_ACCENT_POLICY,
            data: &raw mut policy,
            size: size_of_val(&policy),
        };
        apply(hwnd, &mut attr) != 0
    }
}

pub fn setup_window(hwnd: HWND) {
    unsafe {
        let active = blur(hwnd);
        GLASS.set(active);
        if !active {
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            SetWindowLongW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED as i32);
            SetLayeredWindowAttributes(hwnd, 0, 232, LWA_ALPHA);
        }
    }
}

pub fn show(hwnd: HWND) {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        ANCHOR.set(p);
        refresh_track();
        layout(hwnd);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}

fn layout(hwnd: HWND) {
    unsafe {
        let p = ANCHOR.get();
        let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let area = info.rcWork;
        let mut dpi = 96;
        let mut dy = 96;
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
        #[cfg(test)]
        if let Some(value) = std::env::var("YTM_PREVIEW_DPI")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            dpi = value;
        }
        // Keep the vector layout and hit targets in the same coordinate system.
        let scale = (dpi as f32 / 96. / 1.5)
            .min((area.right - area.left - 16) as f32 / WIDTH as f32)
            .min((area.bottom - area.top - 16) as f32 / HEIGHT as f32)
            .max(0.5);
        SCALE.set(scale);
        FOCUS.set(None);
        let px = |n: i32| (n as f32 * scale).round() as i32;
        let height = px(if compact() {
            HEIGHT - PLAYER_HEIGHT
        } else {
            HEIGHT
        });
        let width = px(WIDTH);
        let x = (p.x - width / 2)
            .min(area.right - width - 8)
            .max(area.left + 8);
        let y = if p.y < (area.top + area.bottom) / 2 {
            p.y + px(14)
        } else {
            p.y - height - px(14)
        };
        let y = y.min(area.bottom - height - 8).max(area.top + 8);
        let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, px(50), px(50));
        if SetWindowRgn(hwnd, rgn, 0) == 0 {
            DeleteObject(rgn);
        }
        if GLASS.get() {
            blur(hwnd);
        }
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
    }
}

fn activate(hwnd: HWND, action: Action) {
    unsafe {
        match action {
            Action::Close => {
                ShowWindow(hwnd, SW_HIDE);
            }
            Action::Share => {
                SHARING.fetch_xor(true, Ordering::Relaxed);
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }
}

pub fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, online: bool) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                DISPLAYED.with_borrow(|track| {
                    draw::paint(
                        dc,
                        SCALE.get(),
                        online,
                        track.as_ref(),
                        FOCUS.get(),
                        GLASS.get(),
                    )
                });
                EndPaint(hwnd, &ps);
            }
            WM_ERASEBKGND => return 1,
            WM_TIMER if IsWindowVisible(hwnd) != 0 => {
                if refresh_track() {
                    layout(hwnd);
                }
                InvalidateRect(hwnd, null(), 0);
            }
            WM_CLOSE => activate(hwnd, Action::Close),
            WM_ACTIVATE if wp & 0xffff == WA_INACTIVE as usize => activate(hwnd, Action::Close),
            WM_LBUTTONUP => {
                if let Some(action) = hit(lp) {
                    activate(hwnd, action);
                }
            }
            WM_MOUSEMOVE => {
                let hover = hit(lp);
                SetCursor(LoadCursorW(
                    null_mut(),
                    if hover.is_some() { IDC_HAND } else { IDC_ARROW },
                ));
                if FOCUS.replace(hover) != hover {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            WM_KEYDOWN => match wp {
                27 => activate(hwnd, Action::Close),
                9 => {
                    FOCUS.set(Some(match FOCUS.get() {
                        Some(Action::Share) if !compact() => Action::Close,
                        _ => Action::Share,
                    }));
                    InvalidateRect(hwnd, null(), 0);
                }
                13 | 32 if lp & (1 << 30) == 0 => {
                    if let Some(action) = FOCUS.get() {
                        activate(hwnd, action)
                    }
                }
                _ => (),
            },
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}
