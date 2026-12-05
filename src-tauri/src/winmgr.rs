#[cfg(target_os = "linux")]
use x11rb::connection::Connection;
use crate::config::AppConfig;
use crate::engine::AppState;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_notification::NotificationExt;

pub fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

pub fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

pub fn open_path(app: &AppHandle, path: &std::path::Path) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_path(path.to_string_lossy().as_ref(), None::<&str>).map_err(|e| e.to_string())
}

pub fn set_autostart(app: &AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let auto = app.autolaunch();
    let result = if enabled { auto.enable() } else { auto.disable() };
    if let Err(err) = result {
        log::warn!("开机自启设置失败：{err}");
    }
}

pub fn register_shortcuts(app: &AppHandle, config: &AppConfig) {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if let Err(err) = register_one(app, &config.general.hotkey_cancel, "cancel") {
        log::info!("取消快捷键未注册：{err}");
    }
    if let Err(err) = register_one(app, &config.general.hotkey_main, "main") {
        log::info!("主窗口快捷键未注册：{err}");
    }
    if let Err(err) = register_one(app, &config.general.hotkey_countdown, "countdown") {
        log::info!("倒计时快捷键未注册：{err}");
    }
    if let Err(err) = register_one(app, &config.todo_overlay.hotkey, "overlay") {
        log::info!("待办浮层快捷键未注册：{err}");
    }
}

fn register_one(app: &AppHandle, accel: &str, action: &'static str) -> Result<(), String> {
    if accel.trim().is_empty() {
        return Ok(());
    }
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let app_handle = app.clone();
    app.global_shortcut()
        .on_shortcut(accel, move |_app, _shortcut, event| {
            use tauri_plugin_global_shortcut::ShortcutState;
            if event.state != ShortcutState::Pressed {
                return;
            }
            match action {
                "cancel" => {
                    let app = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::engine::cancel_current(&app).await;
                    });
                }
                "main" => show_main(&app_handle),
                "countdown" => {
                    let app = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let minutes = app.state::<AppState>().config.read().map(|c| c.countdown.default_minutes).unwrap_or(60);
                        let _ = crate::commands::begin_countdown(&app, minutes, None).await;
                    });
                }
                "overlay" => {
                    let app = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::commands::toggle_overlay(&app).await;
                    });
                }
                _ => {}
            }
        })
        .map_err(|e| e.to_string())
}

pub fn ensure_warning(app: &AppHandle, config: &AppConfig) {
    if let Some(win) = app.get_webview_window("warning") {
        let _ = win.show();
        return;
    }
    let (w, h) = match config.warning.popup_size.as_str() {
        "small" => (320.0, 220.0),
        "large" => (460.0, 420.0),
        _ => (400.0, 420.0),
    };
    let builder = WebviewWindowBuilder::new(app, "warning", WebviewUrl::App("warning.html".into()))
        .title("即将关机")
        .inner_size(w, h)
        .decorations(false)
        .always_on_top(config.warning.popup_always_on_top)
        .skip_taskbar(true)
        .resizable(false)
        .focused(config.warning.popup_take_focus)
        .visible(true)
        .shadow(true);
    match builder.build() {
        Ok(win) => place_corner(&win, &config.warning.popup_position),
        Err(err) => log::warn!("无法打开提醒窗口：{err}"),
    }
}

fn place_corner(win: &tauri::WebviewWindow, position: &str) {
    let Ok(Some(monitor)) = win.current_monitor().or_else(|_| win.primary_monitor()) else {
        return;
    };
    let origin = monitor.position();
    let size = monitor.size();
    let scale = monitor.scale_factor();
    let win_size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(380, 280));
    let margin = (24.0 * scale) as i32;
    let (x, y) = match position {
        "top_left" => (origin.x + margin, origin.y + margin),
        "top_right" => (origin.x + size.width as i32 - win_size.width as i32 - margin, origin.y + margin),
        "bottom_left" => (origin.x + margin, origin.y + size.height as i32 - win_size.height as i32 - margin),
        "center" => (
            origin.x + (size.width as i32 - win_size.width as i32) / 2,
            origin.y + (size.height as i32 - win_size.height as i32) / 2,
        ),
        _ => (
            origin.x + size.width as i32 - win_size.width as i32 - margin,
            origin.y + size.height as i32 - win_size.height as i32 - margin,
        ),
    };
    let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
}

pub fn sync_pet(app: &AppHandle, config: &AppConfig) {
    if config.pet.enabled && config.pet.hide_on_fullscreen && crate::fullscreen::is_active() {
        if let Some(win) = app.get_webview_window("pet") {
            let _ = win.hide();
        }
        return;
    }
    let wayland = std::env::var("WAYLAND_DISPLAY").is_ok()
        && std::env::var("DISPLAY").is_err();
    if !config.pet.enabled || wayland && std::env::var("SA_PET_FORCE").ok().as_deref() != Some("1") {
        // Wayland 下透明置顶经常不可用。有 X11 DISPLAY 时仍尝试（包括 XWayland）。
        if !config.pet.enabled {
            if let Some(win) = app.get_webview_window("pet") {
                let _ = win.hide();
            }
            return;
        }
    }
    if app.get_webview_window("pet").is_none() {
        let size = 480.0 * config.pet.scale;
        match WebviewWindowBuilder::new(app, "pet", WebviewUrl::App("pet.html".into()))
            .title("晚晚")
            .inner_size(size, size + 40.0)
            .decorations(false)
            .transparent(true)
            .always_on_top(config.pet.always_on_top)
            .skip_taskbar(true)
            .resizable(false)
            .shadow(false)
            .visible(true)
            .build()
        {
            Ok(win) => {
                if let Some(pos) = &config.pet.position {
                    let _ = win.set_position(tauri::PhysicalPosition::new(pos.x, pos.y));
                } else {
                    place_corner(&win, "bottom_right");
                }
                let _ = win.set_ignore_cursor_events(false);
            }
            Err(err) => {
                log::warn!("桌宠窗口创建失败，已关闭桌宠：{err}");
                return;
            }
        }
    } else if let Some(win) = app.get_webview_window("pet") {
        let size = 480.0 * config.pet.scale;
        let _ = win.set_size(tauri::LogicalSize::new(size, size + 40.0));
        let _ = win.show();
        let _ = win.set_always_on_top(config.pet.always_on_top);
    }
    let _ = PageLoadEvent::Finished;
}

pub fn sync_overlay(app: &AppHandle, config: &AppConfig) {
    let Some(win) = app.get_webview_window("overlay").or_else(|| create_overlay(app, config)) else {
        return;
    };
    if !config.todo_overlay.enabled {
        let _ = win.hide();
        return;
    }
    let _ = win.show();
    let _ = win.set_always_on_top(true);
    let _ = win.set_visible_on_all_workspaces(true);
    let _ = win.set_focusable(false);
    let _ = win.set_ignore_cursor_events(config.todo_overlay.locked);
    let _ = win.set_size(tauri::LogicalSize::new(
        config.todo_overlay.width as f64,
        config.todo_overlay.height as f64,
    ));
    if let Some(pos) = &config.todo_overlay.position {
        let _ = win.set_position(tauri::PhysicalPosition::new(pos.x, pos.y));
    }
    raise_overlay_level(&win);
}

fn create_overlay(app: &AppHandle, config: &AppConfig) -> Option<tauri::WebviewWindow> {
    let win = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("今日待办")
        .inner_size(config.todo_overlay.width as f64, config.todo_overlay.height as f64)
        .min_inner_size(220.0, 160.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .shadow(false)
        .resizable(true)
        .visible(config.todo_overlay.enabled)
        .build()
        .map_err(|err| {
            log::warn!("待办浮层窗口创建失败：{err}");
            err
        })
        .ok()?;
    if let Some(pos) = &config.todo_overlay.position {
        let _ = win.set_position(tauri::PhysicalPosition::new(pos.x, pos.y));
    } else {
        place_corner(&win, "top_left");
    }
    let _ = win.set_focusable(false);
    let _ = win.set_ignore_cursor_events(config.todo_overlay.locked);
    apply_overlay_effects(&win);
    raise_overlay_level(&win);
    Some(win)
}

fn apply_overlay_effects(win: &tauri::WebviewWindow) {
    use tauri::window::{Effect, EffectState, EffectsBuilder};
    let effect = if cfg!(target_os = "windows") {
        Effect::Acrylic
    } else {
        Effect::HudWindow
    };
    let _ = win.set_effects(
        EffectsBuilder::new()
            .effect(effect)
            .state(EffectState::Active)
            .radius(16.0)
            .build(),
    );
}

fn raise_overlay_level(win: &tauri::WebviewWindow) {
    let _ = win.set_always_on_top(true);
    let _ = win.set_visible_on_all_workspaces(true);
    #[cfg(target_os = "macos")]
    macos_overlay_level(win);
}

#[cfg(target_os = "macos")]
fn macos_overlay_level(win: &tauri::WebviewWindow) {
    let Ok(ptr) = win.ns_window() else {
        return;
    };
    if ptr.is_null() {
        return;
    }
    unsafe {
        let ns = &*(ptr as *mut objc2::runtime::AnyObject);
        // NSStatusWindowLevel，盖过普通窗口，并尽量留在全屏空间之上。
        let _: () = objc2::msg_send![ns, setLevel: 25isize];
        let _: () = objc2::msg_send![ns, setHidesOnDeactivate: false];
        let current: usize = objc2::msg_send![ns, collectionBehavior];
        let behavior = current | (1 | (1 << 4) | (1 << 6) | (1 << 8));
        let _: () = objc2::msg_send![ns, setCollectionBehavior: behavior];
    }
}

pub fn start_cursor_poll(app: AppHandle) {
    std::thread::spawn(move || {
        let conn = x11_pointer();
        loop {
            let near = app
                .get_webview_window("pet")
                .and_then(|win| {
                    if !win.is_visible().unwrap_or(false) {
                        return None;
                    }
                    let cursor = conn.as_ref().and_then(|c| c.pos());
                    let origin = win.outer_position().ok()?;
                    let size = win.outer_size().ok()?;
                    let (x, y, inside) = if let Some((cx, cy)) = cursor {
                        let rx = cx - origin.x;
                        let ry = cy - origin.y;
                        let inside = rx >= 0 && ry >= 0 && rx < size.width as i32 && ry < size.height as i32;
                        (rx, ry, inside)
                    } else {
                        (0, 0, false)
                    };
                    let _ = win.emit("pet://cursor", serde_json::json!({ "x": x, "y": y, "inside": inside }));
                    Some(inside)
                })
                .unwrap_or(false);
            let pause = if near { 33 } else { 200 };
            std::thread::sleep(std::time::Duration::from_millis(pause));
        }
    });
}

struct PointerConn {
    #[cfg(target_os = "linux")]
    conn: x11rb::rust_connection::RustConnection,
    #[cfg(target_os = "linux")]
    root: u32,
}

fn x11_pointer() -> Option<PointerConn> {
    #[cfg(target_os = "linux")]
    {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        Some(PointerConn { conn, root })
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

impl PointerConn {
    fn pos(&self) -> Option<(i32, i32)> {
        #[cfg(target_os = "linux")]
        {
            use x11rb::protocol::xproto::ConnectionExt;
            let reply = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
            Some((reply.root_x as i32, reply.root_y as i32))
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }
}

pub fn start_fullscreen_watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        let (enabled, hide) = app
            .try_state::<crate::engine::AppState>()
            .and_then(|state| state.config.read().ok().map(|cfg| (cfg.pet.enabled, cfg.pet.hide_on_fullscreen)))
            .unwrap_or((false, false));
        let active = enabled && hide && crate::fullscreen::supported() && crate::fullscreen::probe();
        if active != crate::fullscreen::is_active() {
            crate::fullscreen::set_active(active);
            if let Some(win) = app.get_webview_window("pet") {
                if active {
                    let _ = win.hide();
                } else if enabled {
                    let _ = win.show();
                }
            }
            let _ = app.emit("pet://fullscreen", serde_json::json!({ "active": active }));
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    });
}
