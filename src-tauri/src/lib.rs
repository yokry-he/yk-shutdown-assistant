mod clock;
mod commands;
mod config;
mod db;
mod domain;
mod engine;
mod fullscreen;
mod holiday;
mod power;
mod scheduler;
mod todo;
mod tray;
mod winmgr;

use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use tauri::{Emitter, Manager};

pub fn run() {
    use tauri_plugin_autostart::MacosLauncher;
    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = app.emit("app://focus-main", ());
            winmgr::show_main(app);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(
            tauri_plugin_sql::Builder::default()
                .add_migrations(
                    "sqlite:yk-shutdown-assistant.db",
                    vec![tauri_plugin_sql::Migration {
                        version: 1,
                        description: "init",
                        sql: include_str!("../migrations/0001_init.sql"),
                        kind: tauri_plugin_sql::MigrationKind::Up,
                    }],
                )
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard,
            commands::start_countdown,
            commands::schedule_once,
            commands::cancel_plan,
            commands::snooze_shutdown,
            commands::shutdown_now,
            commands::list_rules,
            commands::delete_rule,
            commands::toggle_rule,
            commands::list_todos,
            commands::upsert_todo,
            commands::delete_todo,
            commands::complete_todo,
            commands::snooze_todo,
            commands::get_config,
            commands::get_config_schema,
            commands::set_config,
            commands::reset_config,
            commands::export_config,
            commands::import_config,
            commands::get_holidays,
            commands::refresh_holidays,
            commands::set_day_override,
            commands::remove_day_override,
            commands::get_day_type,
            commands::list_overrides,
            commands::preview_week,
            commands::pet_set_enabled,
            commands::pet_set_ignore_cursor,
            commands::overlay_todos,
            commands::overlay_appearance,
            commands::overlay_set_enabled,
            commands::overlay_save_bounds,
            commands::show_todos,
            commands::pet_save_position,
            commands::test_power_action,
            commands::supported_actions,
            commands::open_data_dir,
            commands::get_app_info,
            commands::get_warning_state,
            commands::focus_main,
            commands::quit_app,
            commands::clear_holiday_cache,
            commands::clear_history,
            commands::skip_tonight,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            tauri::async_runtime::block_on(bootstrap(handle)).map_err(|err| -> Box<dyn std::error::Error> {
                Box::new(std::io::Error::other(err))
            })?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let app = window.app_handle().clone();
                    let action = app
                        .try_state::<engine::AppState>()
                        .and_then(|s| s.config.read().ok().map(|c| c.general.close_action.clone()))
                        .unwrap_or_else(|| "minimize".into());
                    match action.as_str() {
                        "quit" => {
                            tauri::async_runtime::spawn(async move {
                                let _ = commands::quit_app(app).await;
                            });
                        }
                        _ => {
                            let _ = window.hide();
                        }
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("关机助手启动失败");
}

async fn bootstrap(app: tauri::AppHandle) -> Result<(), String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let pool = db::open_pool(&dir.join("yk-shutdown-assistant.db")).await.map_err(|e| e.to_string())?;
    let stored = db::load_settings(&pool).await.map_err(|e| e.to_string())?;
    let mut cfg = config::load_config(&stored, config::is_dev_build());
    if std::env::var("SA_FORCE_DRY_RUN").ok().as_deref() == Some("1")
        || std::env::var("SA_DEMO").ok().as_deref() == Some("1")
    {
        cfg.shutdown.dry_run = true;
    }
    db::save_settings(&pool, &cfg).await.map_err(|e| e.to_string())?;
    db::ensure_daily_rules(&pool, &cfg).await.map_err(|e| e.to_string())?;
    db::cleanup(&pool, &cfg).await.map_err(|e| e.to_string())?;
    app.manage(engine::AppState {
        db: pool,
        config: Arc::new(RwLock::new(cfg.clone())),
        notify: Arc::new(tokio::sync::Notify::new()),
        live: Arc::new(Mutex::new(engine::LiveState::default())),
        boot: Instant::now(),
    });
    tray::install(&app)?;
    winmgr::sync_pet(&app, &cfg);
    winmgr::start_fullscreen_watch(app.clone());
    winmgr::register_shortcuts(&app, &cfg);
    if cfg.general.autostart {
        winmgr::set_autostart(&app, true);
    }
    winmgr::start_cursor_poll(app.clone());
    if std::env::var("SA_DEMO").ok().as_deref() == Some("1") {
        engine::seed_demo(&app).await;
    }
    let overlay_cfg = app.state::<engine::AppState>().config.read().map(|c| c.clone()).unwrap_or(cfg);
    winmgr::sync_overlay(&app, &overlay_cfg);
    engine::spawn(app).await;
    Ok(())
}
