use crate::engine::{AppState, LivePlan};
use crate::domain::PowerAction;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

fn icon(bytes: &[u8]) -> Image<'static> {
    Image::from_bytes(bytes).unwrap_or_else(|_| Image::from_bytes(include_bytes!("../icons/32x32.png")).expect("icon"))
}

pub fn install(app: &AppHandle) -> Result<(), String> {
    let menu = build_menu(app, None, &[])?;
    let image = icon(include_bytes!("../icons/32x32.png"));
    let _ = TrayIconBuilder::with_id("main-tray")
        .tooltip("关机助手")
        .icon(image)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::winmgr::show_main(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| {
            let id = event.id.as_ref();
            handle_menu(app, id);
        })
        .build(app)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn handle_menu(app: &AppHandle, id: &str) {
    if let Some(mins) = id.strip_prefix("cd-") {
        if let Ok(minutes) = mins.parse::<i64>() {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::commands::begin_countdown(&app, minutes, None).await;
            });
            return;
        }
    }
    match id {
        "open" | "settings" => {
            crate::winmgr::show_main(app);
            if id == "settings" {
                let _ = app.emit("app://navigate", "settings");
            }
        }
        "cancel" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::engine::cancel_current(&app).await;
            });
        }
        "snooze" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::engine::snooze_current(&app, None).await;
            });
        }
        "overlay" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::commands::toggle_overlay(&app).await;
            });
        }
        "pet" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let state = app.state::<AppState>();
                let enabled = !state.config.read().map(|c| c.pet.enabled).unwrap_or(true);
                let _ = crate::commands::pet_set_enabled(app.clone(), state, enabled).await;
            });
        }
        "quit" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::commands::quit_app(app).await;
            });
        }
        _ => {}
    }
}

pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id("main-tray") else {
        return;
    };
    let state = app.state::<AppState>();
    let plan = state.live.lock().ok().and_then(|l| l.plan.clone());
    let quick = state.config.read().map(|c| c.countdown.quick_minutes.clone()).unwrap_or_else(|_| vec![15, 30, 60, 120]);
    let tooltip = match &plan {
        Some(p) => format!("下一次关机：{}", describe(p)),
        None => "关机助手 · 还没有计划".into(),
    };
    let _ = tray.set_tooltip(Some(tooltip));
    if let Ok(menu) = build_menu(app, plan.as_ref(), &quick) {
        let _ = tray.set_menu(Some(menu));
    }
    let _ = PowerAction::Shutdown;
}

fn describe(plan: &LivePlan) -> String {
    let when = chrono::DateTime::from_timestamp_millis(plan.fire_at_ms)
        .map(|t| t.with_timezone(&chrono::Local).format("%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "未知时间".into());
    format!("{when}（{}）", plan.origin)
}

fn build_menu(app: &AppHandle, plan: Option<&LivePlan>, quick: &[i64]) -> Result<Menu<Wry>, String> {
    let status = MenuItem::with_id(
        app,
        "status",
        match plan {
            Some(p) => format!("下一次：{}", describe(p)),
            None => "还没有关机计划".into(),
        },
        false,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let mut cd_items: Vec<MenuItem<Wry>> = Vec::new();
    for mins in quick {
        cd_items.push(
            MenuItem::with_id(app, format!("cd-{mins}"), format!("{mins} 分钟"), true, None::<&str>).map_err(|e| e.to_string())?,
        );
    }
    let refs: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = cd_items.iter().map(|i| i as _).collect();
    let submenu = Submenu::with_items(app, "开始倒计时", true, &refs).map_err(|e| e.to_string())?;
    let cancel = MenuItem::with_id(app, "cancel", "取消本次关机", plan.is_some(), None::<&str>).map_err(|e| e.to_string())?;
    let snooze = MenuItem::with_id(app, "snooze", "延后 10 分钟", plan.is_some(), None::<&str>).map_err(|e| e.to_string())?;
    let (pet_on, overlay_on) = app
        .state::<AppState>()
        .config
        .read()
        .map(|c| (c.pet.enabled, c.todo_overlay.enabled))
        .unwrap_or((true, true));
    let pet = MenuItem::with_id(
        app,
        "pet",
        if pet_on { "桌宠：已开启" } else { "桌宠：已关闭" },
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let overlay = MenuItem::with_id(
        app,
        "overlay",
        if overlay_on { "待办浮层：已开启" } else { "待办浮层：已关闭" },
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;
    let open = MenuItem::with_id(app, "open", "打开主窗口", true, None::<&str>).map_err(|e| e.to_string())?;
    let settings = MenuItem::with_id(app, "settings", "设置…", true, None::<&str>).map_err(|e| e.to_string())?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>).map_err(|e| e.to_string())?;
    let sep = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let sep2 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let sep3 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    Menu::with_items(
        app,
        &[&status, &sep, &submenu, &cancel, &snooze, &sep2, &overlay, &pet, &open, &settings, &sep3, &quit],
    )
    .map_err(|e| e.to_string())
}
