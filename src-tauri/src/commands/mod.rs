use crate::config::{self, AppConfig};
use crate::db::{self, RuleRow, TodoRow};
use crate::domain::{parse_date, DayType, PowerAction};
use crate::engine::{self, AppState, LivePlan};
use crate::power::{self, HostOs};
use crate::scheduler::{self, SchedParams};
use crate::todo::{self, select_overlay_todos, OverlayTodo};
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::time::SystemTime;
use tauri::{AppHandle, Emitter, Manager, State};

fn cfg(state: &State<'_, AppState>) -> AppConfig {
    state.config.read().expect("config").clone()
}

fn touch(app: &AppHandle) {
    engine::poke(app);
}

#[derive(Serialize)]
pub struct Dashboard {
    pub next: Option<LivePlan>,
    pub remain_sec: i64,
    pub day: DayDto,
    pub dry_run: bool,
    pub phase: String,
    pub last_error: Option<String>,
    pub open_todos: i64,
    pub done_todos: i64,
    pub quick_minutes: Vec<i64>,
    pub snooze_minutes: i64,
}

#[derive(Serialize)]
pub struct DayDto {
    pub date: String,
    pub day_type: String,
    pub source: String,
    pub name: Option<String>,
    pub label: String,
}

#[derive(Deserialize)]
pub struct SetConfigBody {
    pub values: Map<String, Value>,
}

#[derive(Deserialize)]
pub struct TodoBody {
    pub id: Option<i64>,
    pub title: String,
    pub note: Option<String>,
    pub due_at: Option<i64>,
    pub remind_before_min: Option<i64>,
    pub repeat_kind: Option<String>,
    pub repeat_weekdays: Option<i32>,
    pub repeat_until: Option<String>,
    pub priority: Option<i32>,
    pub list_in_warning: Option<bool>,
}

#[derive(Deserialize)]
pub struct OnceBody {
    pub at_ms: i64,
    pub action: Option<String>,
    pub name: Option<String>,
}

#[tauri::command]
pub async fn get_dashboard(app: AppHandle, state: State<'_, AppState>) -> Result<Dashboard, String> {
    let config = cfg(&state);
    let live = state.live.lock().map_err(|e| e.to_string())?.clone();
    let now = chrono::Utc::now().timestamp_millis();
    let remain = live.plan.as_ref().map(|p| ((p.fire_at_ms - now) / 1000).max(0)).unwrap_or(0);
    let today = Local::now().date_naive();
    let day = day_dto(&state, &config, today).await?;
    let todos = db::list_todos(&state.db).await.map_err(|e| e.to_string())?;
    let open_todos = todos.iter().filter(|t| t.status == "open").count() as i64;
    let done_todos = todos.iter().filter(|t| t.status == "done").count() as i64;
    let _ = app;
    Ok(Dashboard {
        next: live.plan,
        remain_sec: remain,
        day,
        dry_run: config.shutdown.dry_run,
        phase: live.phase,
        last_error: live.last_error,
        open_todos,
        done_todos,
        quick_minutes: config.countdown.quick_minutes,
        snooze_minutes: config.shutdown.snooze_minutes,
    })
}

async fn day_dto(state: &State<'_, AppState>, config: &AppConfig, date: NaiveDate) -> Result<DayDto, String> {
    let overs = db::override_map(&state.db).await.map_err(|e| e.to_string())?;
    let holidays = if config.daily.use_holiday_data {
        db::holiday_map(&state.db, date, date).await.map_err(|e| e.to_string())?
    } else {
        Default::default()
    };
    let info = crate::holiday::classify_day(
        date,
        overs.get(&date).copied(),
        holidays.get(&date),
        config.daily.use_holiday_data,
    );
    Ok(DayDto {
        date: date.to_string(),
        day_type: info.day_type.as_str().into(),
        source: info.source.as_str().into(),
        label: format!("{} · {}", info.day_type.label_zh(), info.source.label_zh()),
        name: info.name,
    })
}

pub async fn begin_countdown(app: &AppHandle, minutes: i64, action: Option<String>) -> Result<i64, String> {
    let state = app.state::<AppState>();
    let config = cfg(&state);
    if minutes < 1 || minutes > config.countdown.max_minutes {
        return Err(format!("时长需要在 1–{} 分钟之间", config.countdown.max_minutes));
    }
    let power = engine::resolved_power(&config, action, true);
    if !power::supported_actions(HostOs::current()).contains(&power) {
        return Err(format!("当前系统不支持{}", power.label_zh()));
    }
    let at = chrono::Utc::now().timestamp_millis() + minutes * 60_000;
    let id = db::insert_rule(
        &state.db,
        &RuleRow {
            id: 0,
            kind: "countdown".into(),
            name: format!("{minutes} 分钟"),
            day_type: None,
            time_of_day: None,
            target_at: Some(at),
            duration_sec: Some(minutes * 60),
            action: power.as_str().into(),
            enabled: true,
            warn_offsets_sec: None,
            skip_date: None,
            status: "pending".into(),
            snooze_used: 0,
            snoozed_to: None,
            last_fired_on: None,
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    db::cancel_other_countdowns(&state.db, id).await.map_err(|e| e.to_string())?;
    touch(app);
    Ok(id)
}

#[tauri::command]
pub async fn start_countdown(app: AppHandle, minutes: i64, action: Option<String>) -> Result<i64, String> {
    begin_countdown(&app, minutes, action).await
}

#[tauri::command]
pub async fn schedule_once(app: AppHandle, state: State<'_, AppState>, body: OnceBody) -> Result<i64, String> {
    let config = cfg(&state);
    if body.at_ms <= chrono::Utc::now().timestamp_millis() {
        return Err("时间需要晚于现在".into());
    }
    let power = engine::resolved_power(&config, body.action, false);
    let id = db::insert_rule(
        &state.db,
        &RuleRow {
            id: 0,
            kind: "once".into(),
            name: body.name.unwrap_or_else(|| "定时".into()),
            day_type: None,
            time_of_day: None,
            target_at: Some(body.at_ms),
            duration_sec: None,
            action: power.as_str().into(),
            enabled: true,
            warn_offsets_sec: None,
            skip_date: None,
            status: "pending".into(),
            snooze_used: 0,
            snoozed_to: None,
            last_fired_on: None,
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    touch(&app);
    Ok(id)
}

#[tauri::command]
pub async fn cancel_plan(app: AppHandle, current: Option<bool>, plan_id: Option<i64>) -> Result<(), String> {
    if current.unwrap_or(true) || plan_id.is_none() {
        engine::cancel_current(&app).await
    } else {
        let id = plan_id.unwrap();
        let state = app.state::<AppState>();
        db::set_rule_status(&state.db, id, "cancelled").await.map_err(|e| e.to_string())?;
        touch(&app);
        Ok(())
    }
}

#[tauri::command]
pub async fn snooze_shutdown(app: AppHandle, minutes: Option<i64>) -> Result<i32, String> {
    engine::snooze_current(&app, minutes).await
}

#[tauri::command]
pub async fn shutdown_now(app: AppHandle, action: Option<String>) -> Result<(), String> {
    let parsed = action.as_deref().and_then(PowerAction::parse);
    engine::execute_current(&app, parsed).await;
    Ok(())
}

#[tauri::command]
pub async fn list_rules(state: State<'_, AppState>) -> Result<Vec<RuleRow>, String> {
    db::list_rules(&state.db).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_rule(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    db::delete_rule(&state.db, id).await.map_err(|e| e.to_string())?;
    touch(&app);
    Ok(())
}

#[tauri::command]
pub async fn toggle_rule(app: AppHandle, state: State<'_, AppState>, id: i64, enabled: bool) -> Result<(), String> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query("UPDATE shutdown_rules SET enabled = ?, updated_at = ? WHERE id = ?")
        .bind(if enabled { 1 } else { 0 })
        .bind(now)
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|e| e.to_string())?;
    touch(&app);
    Ok(())
}

#[tauri::command]
pub async fn list_todos(state: State<'_, AppState>) -> Result<Vec<TodoRow>, String> {
    db::list_todos(&state.db).await.map_err(|e| e.to_string())
}

fn schedule_next(todo: &mut TodoRow, config: &AppConfig) {
    let Some(due_ms) = todo.due_at else {
        todo.next_fire_at = None;
        return;
    };
    let due = db::ms_to_local(due_ms);
    let remind = todo.remind_before_min;
    todo.next_fire_at = Some(db::local_to_ms(todo::notification_at(due, remind)));
    let _ = config;
}

#[tauri::command]
pub async fn upsert_todo(app: AppHandle, state: State<'_, AppState>, body: TodoBody) -> Result<TodoRow, String> {
    let config = cfg(&state);
    let title = body.title.trim().to_string();
    if title.is_empty() || title.chars().count() > 120 {
        return Err("标题需要 1–120 个字".into());
    }
    if body.note.as_ref().map(|n| n.chars().count()).unwrap_or(0) > 2000 {
        return Err("备注不能超过 2000 字".into());
    }
    let repeat = body.repeat_kind.unwrap_or_else(|| "none".into());
    if !matches!(repeat.as_str(), "none" | "daily" | "workdays" | "restdays" | "weekly" | "monthly") {
        return Err("不支持的重复规则".into());
    }
    let mut row = if let Some(id) = body.id {
        db::get_todo(&state.db, id).await.map_err(|e| e.to_string())?.ok_or("待办不存在")?
    } else {
        TodoRow {
            id: 0,
            title: String::new(),
            note: None,
            due_at: None,
            remind_before_min: config.todo.remind_before_min,
            repeat_kind: "none".into(),
            repeat_weekdays: 0,
            repeat_until: None,
            priority: 0,
            status: "open".into(),
            next_fire_at: None,
            snoozed_until: None,
            snooze_used: 0,
            list_in_warning: config.todo.list_in_warning,
            completed_at: None,
        }
    };
    row.title = title;
    row.note = body.note;
    row.due_at = body.due_at;
    row.remind_before_min = body.remind_before_min.unwrap_or(row.remind_before_min);
    row.repeat_kind = repeat;
    row.repeat_weekdays = body.repeat_weekdays.unwrap_or(row.repeat_weekdays);
    row.repeat_until = body.repeat_until;
    row.priority = body.priority.unwrap_or(row.priority);
    row.list_in_warning = body.list_in_warning.unwrap_or(row.list_in_warning);
    if row.status != "done" {
        schedule_next(&mut row, &config);
    }
    if body.id.is_some() {
        db::save_todo(&state.db, &row).await.map_err(|e| e.to_string())?;
    } else {
        row.id = db::insert_todo(&state.db, &row).await.map_err(|e| e.to_string())?;
    }
    let _ = app.emit("todo://changed", json!({}));
    Ok(row)
}

#[tauri::command]
pub async fn delete_todo(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    db::delete_todo(&state.db, id).await.map_err(|e| e.to_string())?;
    let _ = app.emit("todo://changed", json!({}));
    Ok(())
}

async fn day_fn(state: &AppState, config: &AppConfig) -> Result<impl Fn(NaiveDate) -> DayType, String> {
    let overs = db::override_map(&state.db).await.map_err(|e| e.to_string())?;
    let today = Local::now().date_naive();
    let holidays = db::holiday_map(&state.db, today, today + chrono::Duration::days(400))
        .await
        .unwrap_or_default();
    let use_holiday = config.daily.use_holiday_data;
    Ok(move |date: NaiveDate| {
        crate::holiday::classify_day(date, overs.get(&date).copied(), holidays.get(&date), use_holiday).day_type
    })
}

#[tauri::command]
pub async fn complete_todo(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<TodoRow, String> {
    let config = cfg(&state);
    let mut todo = db::get_todo(&state.db, id).await.map_err(|e| e.to_string())?.ok_or("待办不存在")?;
    let classify = day_fn(&state, &config).await?;
    engine::advance_todo(&mut todo, &config, &classify);
    db::save_todo(&state.db, &todo).await.map_err(|e| e.to_string())?;
    let _ = app.emit("todo://changed", json!({}));
    touch(&app);
    Ok(todo)
}

#[tauri::command]
pub async fn snooze_todo(app: AppHandle, state: State<'_, AppState>, id: i64, minutes: Option<i64>) -> Result<TodoRow, String> {
    let config = cfg(&state);
    let mut todo = db::get_todo(&state.db, id).await.map_err(|e| e.to_string())?.ok_or("待办不存在")?;
    if todo.snooze_used >= config.todo.snooze_max_count as i32 {
        return Err("已达稍后提醒上限".into());
    }
    let mins = minutes.unwrap_or(config.todo.snooze_minutes);
    let at = chrono::Utc::now().timestamp_millis() + mins * 60_000;
    todo.snooze_used += 1;
    todo.snoozed_until = Some(at);
    todo.next_fire_at = Some(at);
    todo.status = "open".into();
    db::save_todo(&state.db, &todo).await.map_err(|e| e.to_string())?;
    let _ = app.emit("todo://changed", json!({}));
    Ok(todo)
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    cfg(&state)
}

#[derive(Serialize)]
pub struct FieldDto {
    pub key: &'static str,
    pub group: &'static str,
    pub group_label: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: &'static str,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub min_items: Option<usize>,
    pub max_items: Option<usize>,
    pub options: &'static [&'static str],
}

#[tauri::command]
pub fn get_config_schema() -> Vec<FieldDto> {
    config::field_specs()
        .iter()
        .map(|s| FieldDto {
            key: s.key,
            group: s.group,
            group_label: config::group_label(s.group),
            label: s.label,
            help: s.help,
            kind: s.kind,
            min: s.min,
            max: s.max,
            min_items: s.min_items,
            max_items: s.max_items,
            options: s.options,
        })
        .collect()
}

#[tauri::command]
pub async fn set_config(app: AppHandle, state: State<'_, AppState>, body: SetConfigBody) -> Result<AppConfig, String> {
    let dev = config::is_dev_build();
    let mut current = cfg(&state);
    config::apply_values(&mut current, &body.values)?;
    // apply_values 用 load_config(false) 重建。开发构建里如果这次没改 dry_run，保留调用前的值。
    if dev && !body.values.contains_key("shutdown.dry_run") {
        let previous = cfg(&state);
        current.shutdown.dry_run = previous.shutdown.dry_run;
    }
    db::save_settings(&state.db, &current).await.map_err(|e| e.to_string())?;
    db::ensure_daily_rules(&state.db, &current).await.map_err(|e| e.to_string())?;
    *state.config.write().map_err(|e| e.to_string())? = current.clone();
    apply_side_effects(&app, &current, &body.values);
    let _ = app.emit("config://changed", json!({ "keys": body.values.keys().collect::<Vec<_>>() }));
    touch(&app);
    Ok(current)
}

fn apply_side_effects(app: &AppHandle, config: &AppConfig, changed: &Map<String, Value>) {
    if changed.keys().any(|k| k.starts_with("general.autostart") || k == "general.autostart") || changed.contains_key("general.autostart") {
        crate::winmgr::set_autostart(app, config.general.autostart);
    }
    if changed.keys().any(|k| k.starts_with("general.hotkey") || k == "todo_overlay.hotkey") {
        crate::winmgr::register_shortcuts(app, config);
    }
    if changed.contains_key("pet.enabled") || changed.keys().any(|k| k.starts_with("pet.")) {
        crate::winmgr::sync_pet(app, config);
    }
    if changed.keys().any(|k| k.starts_with("todo_overlay.")) {
        crate::winmgr::sync_overlay(app, config);
        crate::tray::refresh(app);
    }
}

#[tauri::command]
pub async fn reset_config(app: AppHandle, state: State<'_, AppState>, group: String) -> Result<AppConfig, String> {
    let dev = config::is_dev_build();
    let mut current = cfg(&state);
    config::reset_group(&mut current, &group, dev);
    db::save_settings(&state.db, &current).await.map_err(|e| e.to_string())?;
    db::ensure_daily_rules(&state.db, &current).await.map_err(|e| e.to_string())?;
    *state.config.write().map_err(|e| e.to_string())? = current.clone();
    crate::winmgr::set_autostart(&app, current.general.autostart);
    crate::winmgr::register_shortcuts(&app, &current);
    crate::winmgr::sync_pet(&app, &current);
    crate::winmgr::sync_overlay(&app, &current);
    let _ = app.emit("config://changed", json!({ "group": group }));
    touch(&app);
    Ok(current)
}

#[tauri::command]
pub async fn export_config(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let config = cfg(&state);
    let text = serde_json::to_string_pretty(&json!({
        "app": "yk-shutdown-assistant",
        "config_version": config.general.config_version,
        "config": config,
    }))
    .map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn import_config(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<AppConfig, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|e| format!("不是合法的 JSON：{e}"))?;
    let nested = value.get("config").cloned().unwrap_or(value);
    let flat = match nested {
        Value::Object(map) => {
            let mut out = Map::new();
            let mut dotted = false;
            for (k, v) in &map {
                if k.contains('.') {
                    dotted = true;
                    out.insert(k.clone(), v.clone());
                }
            }
            if dotted {
                out
            } else {
                let mut out = Map::new();
                for (group, inner) in map {
                    if let Value::Object(fields) = inner {
                        for (field, v) in fields {
                            out.insert(format!("{group}.{field}"), v);
                        }
                    }
                }
                out
            }
        }
        _ => return Err("配置文件格式不对".into()),
    };
    for (k, v) in &flat {
        if config::spec_by_key(k).is_some() {
            config::validate_key(k, v)?;
        }
    }
    let dev = config::is_dev_build();
    let loaded = config::load_config(&flat, dev);
    db::save_settings(&state.db, &loaded).await.map_err(|e| e.to_string())?;
    db::ensure_daily_rules(&state.db, &loaded).await.map_err(|e| e.to_string())?;
    *state.config.write().map_err(|e| e.to_string())? = loaded.clone();
    crate::winmgr::sync_pet(&app, &loaded);
    let _ = app.emit("config://changed", json!({ "imported": true }));
    touch(&app);
    Ok(loaded)
}

#[tauri::command]
pub async fn get_holidays(state: State<'_, AppState>, year: i32) -> Result<Vec<db::HolidayDto>, String> {
    let start = format!("{year}-01-01");
    let end = format!("{year}-12-31");
    db::holidays_between(&state.db, &start, &end).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn refresh_holidays(app: AppHandle) -> Result<String, String> {
    Ok(engine::refresh_holidays_if_due(&app, true).await)
}

#[tauri::command]
pub async fn set_day_override(app: AppHandle, state: State<'_, AppState>, date: String, day_type: String, note: Option<String>) -> Result<(), String> {
    if parse_date(&date).is_none() {
        return Err("日期格式应为 YYYY-MM-DD".into());
    }
    if DayType::parse(&day_type).is_none() {
        return Err("日类型应为 workday 或 restday".into());
    }
    db::set_override(&state.db, &date, &day_type, note).await.map_err(|e| e.to_string())?;
    touch(&app);
    Ok(())
}

#[tauri::command]
pub async fn remove_day_override(app: AppHandle, state: State<'_, AppState>, date: String) -> Result<(), String> {
    db::remove_override(&state.db, &date).await.map_err(|e| e.to_string())?;
    touch(&app);
    Ok(())
}

#[tauri::command]
pub async fn get_day_type(state: State<'_, AppState>, date: String) -> Result<DayDto, String> {
    let parsed = parse_date(&date).ok_or("日期格式应为 YYYY-MM-DD")?;
    day_dto(&state, &cfg(&state), parsed).await
}

#[tauri::command]
pub async fn list_overrides(state: State<'_, AppState>) -> Result<Vec<db::OverrideDto>, String> {
    db::list_overrides(&state.db).await.map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct PreviewDay {
    pub date: String,
    pub day_type: String,
    pub fire_at_ms: Option<i64>,
    pub skipped: bool,
    pub enabled: bool,
}

#[tauri::command]
pub async fn preview_week(state: State<'_, AppState>) -> Result<Vec<PreviewDay>, String> {
    let config = cfg(&state);
    let rules = db::list_rules(&state.db).await.map_err(|e| e.to_string())?;
    let sched: Vec<_> = rules.iter().filter_map(RuleRow::to_sched).collect();
    let overs = db::override_map(&state.db).await.map_err(|e| e.to_string())?;
    let today = Local::now().date_naive();
    let holidays = db::holiday_map(&state.db, today, today + chrono::Duration::days(10)).await.unwrap_or_default();
    let use_holiday = config.daily.use_holiday_data;
    let params = SchedParams {
        rollover: crate::domain::parse_time(&config.daily.day_rollover_time).unwrap_or_else(|| chrono::NaiveTime::from_hms_opt(4, 0, 0).unwrap()),
        judge_by_next_day: config.daily.judge_by == "next_day",
        missed_grace: chrono::Duration::seconds(config.shutdown.missed_grace_sec),
        wake_countdown: chrono::Duration::seconds(config.shutdown.wake_countdown_sec),
        min_uptime: chrono::Duration::zero(),
        uptime: chrono::Duration::hours(1),
        default_warn_offsets: config.shutdown.warn_offsets_sec.clone(),
    };
    let rows = scheduler::preview_evenings(today, 7, &sched, &|d| {
        crate::holiday::classify_day(d, overs.get(&d).copied(), holidays.get(&d), use_holiday)
    }, &params);
    Ok(rows
        .into_iter()
        .map(|r| PreviewDay {
            date: r.date.to_string(),
            day_type: r.day_type.as_str().into(),
            fire_at_ms: r.fire_at.map(db::local_to_ms),
            skipped: r.skipped,
            enabled: r.enabled,
        })
        .collect())
}

#[tauri::command]
pub async fn pet_set_enabled(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    let mut config = cfg(&state);
    config.pet.enabled = enabled;
    db::save_settings(&state.db, &config).await.map_err(|e| e.to_string())?;
    *state.config.write().map_err(|e| e.to_string())? = config.clone();
    crate::winmgr::sync_pet(&app, &config);
    let _ = app.emit("config://changed", json!({ "keys": ["pet.enabled"] }));
    Ok(())
}

#[tauri::command]
pub async fn overlay_todos(state: State<'_, AppState>) -> Result<Vec<OverlayTodo>, String> {
    let config = cfg(&state);
    let rows = db::list_todos(&state.db).await.map_err(|e| e.to_string())?;
    let today = chrono::Local::now().date_naive();
    let inputs: Vec<_> = rows
        .into_iter()
        .map(|todo| OverlayTodo {
            id: todo.id,
            title: todo.title,
            due_ms: todo.due_at,
            status: todo.status,
            completed_ms: todo.completed_at,
        })
        .collect();
    Ok(select_overlay_todos(
        &inputs,
        today,
        config.todo_overlay.show_completed,
        config.todo_overlay.max_items.max(0) as usize,
        |ms| db::ms_to_local(ms).date(),
    ))
}

#[derive(Serialize)]
pub struct OverlayAppearance {
    pub enabled: bool,
    pub opacity: i64,
    pub font_size: i64,
    pub locked: bool,
    pub show_completed: bool,
    pub max_items: i64,
}

#[tauri::command]
pub fn overlay_appearance(state: State<'_, AppState>) -> OverlayAppearance {
    let config = cfg(&state);
    OverlayAppearance {
        enabled: config.todo_overlay.enabled,
        opacity: config.todo_overlay.opacity,
        font_size: config.todo_overlay.font_size,
        locked: config.todo_overlay.locked,
        show_completed: config.todo_overlay.show_completed,
        max_items: config.todo_overlay.max_items,
    }
}

pub async fn toggle_overlay(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<AppState>();
    let mut config = cfg(&state);
    config.todo_overlay.enabled = !config.todo_overlay.enabled;
    let enabled = config.todo_overlay.enabled;
    db::save_settings(&state.db, &config).await.map_err(|e| e.to_string())?;
    *state.config.write().map_err(|e| e.to_string())? = config.clone();
    crate::winmgr::sync_overlay(app, &config);
    crate::tray::refresh(app);
    let _ = app.emit("config://changed", json!({ "keys": ["todo_overlay.enabled"] }));
    Ok(enabled)
}

#[tauri::command]
pub async fn overlay_set_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut config = cfg(&state);
    config.todo_overlay.enabled = enabled;
    db::save_settings(&state.db, &config).await.map_err(|e| e.to_string())?;
    *state.config.write().map_err(|e| e.to_string())? = config.clone();
    crate::winmgr::sync_overlay(&app, &config);
    crate::tray::refresh(&app);
    let _ = app.emit("config://changed", json!({ "keys": ["todo_overlay.enabled"] }));
    Ok(())
}

#[derive(Deserialize)]
pub struct OverlayBounds {
    pub x: i32,
    pub y: i32,
    pub width: i64,
    pub height: i64,
}

#[tauri::command]
pub async fn overlay_save_bounds(state: State<'_, AppState>, bounds: OverlayBounds) -> Result<(), String> {
    let mut config = cfg(&state);
    config.todo_overlay.position = Some(config::PetPos {
        x: bounds.x,
        y: bounds.y,
        monitor: None,
    });
    config.todo_overlay.width = bounds.width.clamp(220, 800);
    config.todo_overlay.height = bounds.height.clamp(160, 900);
    db::save_settings(&state.db, &config).await.map_err(|e| e.to_string())?;
    *state.config.write().map_err(|e| e.to_string())? = config;
    Ok(())
}

#[tauri::command]
pub fn show_todos(app: AppHandle) {
    crate::winmgr::show_main(&app);
    let _ = app.emit("app://navigate", "todos");
}

#[tauri::command]
pub fn pet_set_ignore_cursor(app: AppHandle, ignore: bool) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("pet") {
        win.set_ignore_cursor_events(ignore).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct PetPosBody {
    pub x: i32,
    pub y: i32,
    pub monitor: Option<String>,
}

#[tauri::command]
pub async fn pet_save_position(state: State<'_, AppState>, pos: PetPosBody) -> Result<(), String> {
    let mut config = cfg(&state);
    config.pet.position = Some(config::PetPos {
        x: pos.x,
        y: pos.y,
        monitor: pos.monitor,
    });
    db::save_settings(&state.db, &config).await.map_err(|e| e.to_string())?;
    *state.config.write().map_err(|e| e.to_string())? = config;
    Ok(())
}

#[derive(Serialize)]
pub struct TestReport {
    pub result: String,
    pub detail: String,
    pub command: String,
}

#[tauri::command]
pub fn test_power_action(action: String) -> Result<TestReport, String> {
    let action = PowerAction::parse(&action).ok_or("未知动作")?;
    let report = power::test_action(HostOs::current(), action);
    Ok(TestReport {
        result: report.result,
        detail: report.detail,
        command: report.command,
    })
}

#[tauri::command]
pub fn supported_actions() -> Vec<&'static str> {
    power::supported_actions(HostOs::current()).into_iter().map(PowerAction::as_str).collect()
}

#[tauri::command]
pub fn open_data_dir(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).ok();
    crate::winmgr::open_path(&app, &dir)
}

#[derive(Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub identifier: &'static str,
    pub dry_run_default_in_dev: bool,
    pub os: &'static str,
    pub wayland: bool,
    pub fullscreen_supported: bool,
    pub data_dir: String,
}

#[tauri::command]
pub fn get_app_info(app: AppHandle) -> Result<AppInfo, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(AppInfo {
        name: "关机助手",
        version: env!("CARGO_PKG_VERSION"),
        identifier: "com.yokry.yk-shutdown-assistant",
        dry_run_default_in_dev: cfg!(debug_assertions),
        os: if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        },
        wayland: std::env::var("WAYLAND_DISPLAY").is_ok() || std::env::var("XDG_SESSION_TYPE").map(|v| v.eq_ignore_ascii_case("wayland")).unwrap_or(false),
        fullscreen_supported: crate::fullscreen::supported(),
        data_dir: dir.display().to_string(),
    })
}

#[tauri::command]
pub async fn get_warning_state(state: State<'_, AppState>) -> Result<Value, String> {
    let config = cfg(&state);
    let (phase, plan) = {
        let live = state.live.lock().map_err(|e| e.to_string())?;
        (live.phase.clone(), live.plan.clone())
    };
    let todos = db::warning_todos(&state.db, config.todo.max_in_warning)
        .await
        .unwrap_or_default();
    Ok(json!({
        "phase": phase,
        "plan": plan,
        "todos": todos,
        "allowCancel": config.shutdown.allow_cancel,
        "snoozeMinutes": config.shutdown.snooze_minutes,
        "dryRun": config.shutdown.dry_run,
        "lockLastSec": config.shutdown.lock_last_sec,
        "cancelConfirm": config.shutdown.cancel_confirm,
    }))
}

#[tauri::command]
pub fn focus_main(app: AppHandle) {
    crate::winmgr::show_main(&app);
}

#[tauri::command]
pub async fn quit_app(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let plan = state.live.lock().map_err(|e| e.to_string())?.plan.clone();
    if let Some(plan) = plan {
        let _ = db::log_event(&state.db, Some(plan.rule_id), plan.fire_at_ms, "cancelled", "用户退出应用").await;
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn clear_holiday_cache(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    db::clear_holidays(&state.db).await.map_err(|e| e.to_string())?;
    touch(&app);
    Ok(())
}

#[tauri::command]
pub async fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    db::clear_history(&state.db).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn skip_tonight(app: AppHandle) -> Result<(), String> {
    engine::cancel_current(&app).await
}

pub fn uptime_note() -> String {
    format!("{:?}", SystemTime::now())
}
