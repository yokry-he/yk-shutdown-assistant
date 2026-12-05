//! 前台窗口是否铺满一块显示器。几何判断是纯函数，方便单测；
//! 各系统只负责把窗口列表填进来。macOS 用 CGWindowList，Windows 用
//! SHQueryUserNotificationState 加上前台窗口矩形，Linux X11 看 _NET_WM_STATE_FULLSCREEN。

use std::sync::atomic::{AtomicBool, Ordering};

static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn set_active(active: bool) {
    ACTIVE.store(active, Ordering::Relaxed);
}

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub fn supported() -> bool {
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        return true;
    }
    if cfg!(target_os = "linux") {
        return std::env::var_os("DISPLAY").is_some();
    }
    false
}

pub fn probe() -> bool {
    #[cfg(target_os = "macos")]
    {
        return macos::probe();
    }
    #[cfg(target_os = "windows")]
    {
        return win32::probe();
    }
    #[cfg(target_os = "linux")]
    {
        return linux::probe();
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct WindowInfo {
    pub bounds: Rect,
    pub layer: i64,
    pub pid: i64,
    pub alpha: f64,
}

pub fn covers_display(window: Rect, display: Rect) -> bool {
    if display.w < 1.0 || display.h < 1.0 || window.w < 1.0 || window.h < 1.0 {
        return false;
    }
    let (iw, ih) = overlap(window, display);
    (iw * ih) / (display.w * display.h) >= 0.92
}

fn overlap(window: Rect, display: Rect) -> (f64, f64) {
    let x1 = window.x.max(display.x);
    let y1 = window.y.max(display.y);
    let x2 = (window.x + window.w).min(display.x + display.w);
    let y2 = (window.y + window.h).min(display.y + display.h);
    ((x2 - x1).max(0.0), (y2 - y1).max(0.0))
}

fn intersects(window: Rect, display: Rect) -> bool {
    let (iw, ih) = overlap(window, display);
    iw > 8.0 && ih > 8.0
}

/// 窗口按从前到后排列。某一块显示器上最前面的普通窗口若盖住该屏 92% 以上，视为全屏。
pub fn front_is_fullscreen(windows: &[WindowInfo], displays: &[Rect], own_pid: i64) -> bool {
    for display in displays {
        let Some(front) = windows.iter().find(|win| {
            win.layer == 0
                && win.pid != own_pid
                && win.alpha > 0.2
                && intersects(win.bounds, *display)
        }) else {
            continue;
        };
        if covers_display(front.bounds, *display) {
            return true;
        }
    }
    false
}

/// `QUNS_BUSY` = 2，`QUNS_RUNNING_D3D_FULL_SCREEN` = 3，`QUNS_PRESENTATION_MODE` = 4。
pub fn notification_state_is_fullscreen(state: i32) -> bool {
    matches!(state, 2 | 3 | 4)
}

#[cfg(target_os = "linux")]
mod linux {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

    pub fn probe() -> bool {
        fullscreen_atom().unwrap_or(false)
    }

    fn fullscreen_atom() -> Option<bool> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let active = intern(&conn, b"_NET_ACTIVE_WINDOW")?;
        let state = intern(&conn, b"_NET_WM_STATE")?;
        let full = intern(&conn, b"_NET_WM_STATE_FULLSCREEN")?;
        let reply = conn
            .get_property(false, root, active, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let win = reply.value32()?.next()?;
        let reply = conn
            .get_property(false, win, state, AtomEnum::ATOM, 0, 32)
            .ok()?
            .reply()
            .ok()?;
        let hit = reply
            .value32()
            .map(|mut atoms| atoms.any(|atom| atom == full))
            .unwrap_or(false);
        Some(hit)
    }

    fn intern(conn: &x11rb::rust_connection::RustConnection, name: &[u8]) -> Option<u32> {
        conn.intern_atom(false, name)
            .ok()?
            .reply()
            .ok()
            .map(|reply| reply.atom)
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{front_is_fullscreen, Rect, WindowInfo};
    use std::ffi::CString;
    use std::os::raw::{c_char, c_void};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    type CFTypeRef = *const c_void;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithCString(
            alloc: *const c_void,
            c_str: *const c_char,
            encoding: u32,
        ) -> CFTypeRef;
        fn CFRelease(cf: CFTypeRef);
        fn CFArrayGetCount(array: CFTypeRef) -> isize;
        fn CFArrayGetValueAtIndex(array: CFTypeRef, idx: isize) -> CFTypeRef;
        fn CFDictionaryGetValue(dict: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
        fn CFNumberGetValue(number: CFTypeRef, the_type: i32, value: *mut c_void) -> bool;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> CFTypeRef;
        fn CGRectMakeWithDictionaryRepresentation(dict: CFTypeRef, rect: *mut CGRect) -> bool;
        fn CGGetActiveDisplayList(max_displays: u32, displays: *mut u32, count: *mut u32) -> i32;
        fn CGDisplayBounds(display: u32) -> CGRect;
        fn CGMainDisplayID() -> u32;
    }

    const UTF8: u32 = 0x0800_0100;
    const SINT64: i32 = 4;
    const DOUBLE: i32 = 13;

    fn cf_key(name: &str) -> CFTypeRef {
        let c = CString::new(name).unwrap_or_else(|_| CString::new("").unwrap());
        unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8) }
    }

    fn num_i64(value: CFTypeRef) -> Option<i64> {
        if value.is_null() {
            return None;
        }
        unsafe {
            let mut out = 0i64;
            if CFNumberGetValue(value, SINT64, &mut out as *mut i64 as *mut c_void) {
                return Some(out);
            }
            let mut as_f = 0f64;
            if CFNumberGetValue(value, DOUBLE, &mut as_f as *mut f64 as *mut c_void) {
                return Some(as_f as i64);
            }
        }
        None
    }

    fn num_f64(value: CFTypeRef) -> Option<f64> {
        if value.is_null() {
            return None;
        }
        unsafe {
            let mut out = 0f64;
            if CFNumberGetValue(value, DOUBLE, &mut out as *mut f64 as *mut c_void) {
                return Some(out);
            }
        }
        num_i64(value).map(|n| n as f64)
    }

    pub fn probe() -> bool {
        unsafe {
            let list = CGWindowListCopyWindowInfo(1 | 16, 0);
            if list.is_null() {
                return false;
            }
            let k_bounds = cf_key("kCGWindowBounds");
            let k_layer = cf_key("kCGWindowLayer");
            let k_pid = cf_key("kCGWindowOwnerPID");
            let k_alpha = cf_key("kCGWindowAlpha");
            if k_bounds.is_null() {
                CFRelease(list);
                return false;
            }
            let mut windows = Vec::new();
            let count = CFArrayGetCount(list);
            for index in 0..count {
                let dict = CFArrayGetValueAtIndex(list, index);
                if dict.is_null() {
                    continue;
                }
                let bounds_dict = CFDictionaryGetValue(dict, k_bounds);
                if bounds_dict.is_null() {
                    continue;
                }
                let mut rect = CGRect {
                    origin: CGPoint { x: 0.0, y: 0.0 },
                    size: CGSize {
                        width: 0.0,
                        height: 0.0,
                    },
                };
                if !CGRectMakeWithDictionaryRepresentation(bounds_dict, &mut rect) {
                    continue;
                }
                windows.push(WindowInfo {
                    bounds: Rect {
                        x: rect.origin.x,
                        y: rect.origin.y,
                        w: rect.size.width,
                        h: rect.size.height,
                    },
                    layer: num_i64(CFDictionaryGetValue(dict, k_layer)).unwrap_or(0),
                    pid: num_i64(CFDictionaryGetValue(dict, k_pid)).unwrap_or(0),
                    alpha: num_f64(CFDictionaryGetValue(dict, k_alpha)).unwrap_or(1.0),
                });
            }
            for key in [k_bounds, k_layer, k_pid, k_alpha] {
                if !key.is_null() {
                    CFRelease(key);
                }
            }
            CFRelease(list);

            let mut ids = [0u32; 16];
            let mut count = 0u32;
            let mut displays = Vec::new();
            if CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) == 0 && count > 0 {
                for id in ids.iter().take(count as usize) {
                    let bounds = CGDisplayBounds(*id);
                    displays.push(Rect {
                        x: bounds.origin.x,
                        y: bounds.origin.y,
                        w: bounds.size.width,
                        h: bounds.size.height,
                    });
                }
            } else {
                let bounds = CGDisplayBounds(CGMainDisplayID());
                displays.push(Rect {
                    x: bounds.origin.x,
                    y: bounds.origin.y,
                    w: bounds.size.width,
                    h: bounds.size.height,
                });
            }
            front_is_fullscreen(&windows, &displays, std::process::id() as i64)
        }
    }
}

#[cfg(target_os = "windows")]
mod win32 {
    use super::{covers_display, notification_state_is_fullscreen, Rect};
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::Shell::SHQueryUserNotificationState;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId};

    pub fn probe() -> bool {
        unsafe {
            if let Ok(state) = SHQueryUserNotificationState() {
                if notification_state_is_fullscreen(state.0) {
                    return true;
                }
            }
            let hwnd = GetForegroundWindow();
            if hwnd.is_invalid() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid as u64 == std::process::id() as u64 {
                return false;
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_err() {
                return false;
            }
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if monitor.is_invalid() {
                return false;
            }
            let mut info = MONITORINFO::default();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return false;
            }
            let window = Rect {
                x: rect.left as f64,
                y: rect.top as f64,
                w: (rect.right - rect.left) as f64,
                h: (rect.bottom - rect.top) as f64,
            };
            let display = Rect {
                x: info.rcMonitor.left as f64,
                y: info.rcMonitor.top as f64,
                w: (info.rcMonitor.right - info.rcMonitor.left) as f64,
                h: (info.rcMonitor.bottom - info.rcMonitor.top) as f64,
            };
            covers_display(window, display)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            w: 1440.0,
            h: 900.0,
        }
    }

    #[test]
    fn fullscreen_window_covers_the_display() {
        let window = Rect {
            x: 0.0,
            y: 0.0,
            w: 1440.0,
            h: 900.0,
        };
        assert!(covers_display(window, screen()));
    }

    #[test]
    fn maximized_window_under_the_menu_bar_does_not_count() {
        // 菜单栏加程序坞大约吃掉一成高度，低于 92% 的阈值。
        let window = Rect {
            x: 0.0,
            y: 25.0,
            w: 1440.0,
            h: 780.0,
        };
        assert!(!covers_display(window, screen()));
    }

    #[test]
    fn a_small_front_window_hides_the_fullscreen_one_behind_it() {
        let display = screen();
        let windows = [
            WindowInfo {
                bounds: Rect {
                    x: 100.0,
                    y: 100.0,
                    w: 400.0,
                    h: 300.0,
                },
                layer: 0,
                pid: 7,
                alpha: 1.0,
            },
            WindowInfo {
                bounds: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 1440.0,
                    h: 900.0,
                },
                layer: 0,
                pid: 8,
                alpha: 1.0,
            },
        ];
        assert!(!front_is_fullscreen(&windows, &[display], 1));
    }

    #[test]
    fn own_windows_are_ignored() {
        let display = screen();
        let windows = [
            WindowInfo {
                bounds: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 1440.0,
                    h: 900.0,
                },
                layer: 0,
                pid: 1,
                alpha: 1.0,
            },
            WindowInfo {
                bounds: Rect {
                    x: 40.0,
                    y: 40.0,
                    w: 800.0,
                    h: 600.0,
                },
                layer: 0,
                pid: 2,
                alpha: 1.0,
            },
        ];
        assert!(!front_is_fullscreen(&windows, &[display], 1));
    }

    #[test]
    fn video_sized_window_counts_when_it_is_in_front() {
        let display = screen();
        let windows = [WindowInfo {
            bounds: Rect {
                x: -2.0,
                y: 0.0,
                w: 1444.0,
                h: 900.0,
            },
            layer: 0,
            pid: 9,
            alpha: 1.0,
        }];
        assert!(front_is_fullscreen(&windows, &[display], 1));
    }

    #[test]
    fn notification_states_that_mean_fullscreen() {
        assert!(!notification_state_is_fullscreen(1));
        assert!(notification_state_is_fullscreen(2));
        assert!(notification_state_is_fullscreen(3));
        assert!(notification_state_is_fullscreen(4));
        assert!(!notification_state_is_fullscreen(5));
    }
}
