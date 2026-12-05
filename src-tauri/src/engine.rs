//! 墙上时钟调度循环。纯计算在 scheduler，这里负责读写数据库、发事件和调用电源模块。

use crate::config::{resolved_action, AppConfig};
use crate::db::{self, RuleRow, TodoRow};
use crate::domain::{parse_date, DayInfo, DayType, PowerAction};
use crate::holiday::{self, classify_day};
use crate::power::{self, HostOs};
use crate::scheduler::{self, NextPlan, SchedParams, SchedRule};
use crate::todo::{self, RepeatSpec};
use chrono::{Duration, Local, NaiveDate};
use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

#[derive(Debug, Clone, Serialize)]
pub struct LivePlan {
    pub rule_id: i64,
    pub kind: String,
    pub name: String,
    pub action: String,
    pub origin: String,
    pub fire_at_ms: i64,
    pub logical_date: Option<String>,
    pub warn_offsets_sec: Vec<i64>,
    pub wake_grace: bool,
    pub snooze_used: i32,
    pub snooze_left: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct LiveState {
    pub phase: String,
    pub plan: Option<LivePlan>,
    pub last_error: Option<String>,
    pub todo_due: bool,
    pub fired: Vec<i64>,
}

impl Default for LiveState {
    fn default() -> Self {
        Self {
            phase: "idle".into(),
            plan: None,
            last_error: None,
            todo_due: false,
            fired: Vec::new(),
        }
    }
}

pub struct AppState {
    pub db: SqlitePool,
    pub config: Arc<RwLock<AppConfig>>,
    pub notify: Arc<Notify>,
    pub live: Arc<Mutex<LiveState>>,
    pub boot: Instant,
}

pub fn poke(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.notify.notify_waiters();
    }
}

fn cfg_of(app: &AppHandle) -> AppConfig {
    app.state::<AppState>().config.read().expect("config").clone()
}

fn params_from(cfg: &AppConfig, boot: Instant) -> SchedParams {
    let rollover = crate::domain::parse_time(&cfg.daily.day_rollover_time)
        .unwrap_or_else(|| chrono::NaiveTime::from_hms_opt(4, 0, 0).unwrap());
    SchedParams {
        rollover,
        judge_by_next_day: cfg.daily.judge_by == "next_day",
        missed_grace: Duration::seconds(cfg.shutdown.missed_grace_sec),
        wake_countdown: Duration::seconds(cfg.shutdown.wake_countdown_sec),
        min_uptime: Duration::minutes(cfg.shutdown.min_uptime_min),
        uptime: Duration::from_std(boot.elapsed()).unwrap_or_else(|_| Duration::hours(1)),
        default_warn_offsets: cfg.shutdown.warn_offsets_sec.clone(),
    }
}

async fn load_rules(pool: &SqlitePool) -> Vec<SchedRule> {
    db::list_rules(pool)
        .await
        .unwrap_or_default()
        .iter()
        .filter_map(RuleRow::to_sched)
        .collect()
}

async fn day_lookup(pool: &SqlitePool, cfg: &AppConfig) -> (HashMap<NaiveDate, DayType>, HashMap<NaiveDate, crate::domain::HolidayNote>) {
    let today = Local::now().date_naive();
    let start = today - Duration::days(3);
    let end = today + Duration::days(14);
    let overs = db::override_map(pool).await.unwrap_or_default();
    let holidays = if cfg.daily.use_holiday_data {
        db::holiday_map(pool, start, end).await.unwrap_or_default()
    } else {
        HashMap::new()
    };
    (overs, holidays)
}

fn info_for(
    date: NaiveDate,
    overs: &HashMap<NaiveDate, DayType>,
    holidays: &HashMap<NaiveDate, crate::domain::HolidayNote>,
    use_holiday: bool,
) -> DayInfo {
    classify_day(date, overs.get(&date).copied(), holidays.get(&date), use_holiday)
}

pub async fn recompute(app: &AppHandle) {
    let state = app.state::<AppState>();
    let pool = state.db.clone();
    let boot = state.boot;
    let cfg = cfg_of(app);
    let rules = load_rules(&pool).await;
    let (overs, holidays) = day_lookup(&pool, &cfg).await;
    let use_holiday = cfg.daily.use_holiday_data;
    let params = params_from(&cfg, boot);
    let now = Local::now().naive_local();
    let mut output = scheduler::compute_next(now, &rules, &|d| info_for(d, &overs, &holidays, use_holiday), &params);

    for missed in output.missed.drain(..) {
        let planned_ms = db::local_to_ms(missed.planned_at);
        let _ = db::log_event(
            &pool,
            Some(missed.rule_id),
            planned_ms,
            "missed",
            &missed.reason,
        )
        .await;
        if missed.kind == crate::domain::RuleKind::Daily {
            if let Some(date) = missed.logical_date {
                let _ = db::mark_daily_fired(&pool, missed.rule_id, &date.to_string()).await;
            }
        } else {
            let _ = db::set_rule_status(&pool, missed.rule_id, "missed").await;
        }
        let _ = app.emit(
            "shutdown://missed",
            serde_json::json!({
                "ruleId": missed.rule_id,
                "plannedAt": planned_ms,
                "reason": missed.reason,
            }),
        );
    }

    if let Some(next) = output.next.as_ref().filter(|n| n.wake_grace) {
        let at = db::local_to_ms(next.fire_at);
        let _ = db::set_snoozed_to(&pool, next.rule_id, at, next.snooze_used).await;
        let rules = load_rules(&pool).await;
        output = scheduler::compute_next(now, &rules, &|d| info_for(d, &overs, &holidays, use_holiday), &params);
    }

    let plan = output.next.map(|n| live_from(&cfg, n));
    let changed = {
        let mut live = state.live.lock().expect("live");
        let same = match (&live.plan, &plan) {
            (Some(a), Some(b)) => a.rule_id == b.rule_id && a.fire_at_ms == b.fire_at_ms,
            (None, None) => true,
            _ => false,
        };
        if !same {
            live.fired.clear();
        }
        live.plan = plan.clone();
        live.phase = if plan.is_some() { "armed".into() } else { "idle".into() };
        !same
    };
    if changed {
        let _ = app.emit("schedule://next-changed", &plan);
        crate::tray::refresh(app);
    }
    if plan.is_none() {
        close_warning(app);
    }
}

fn live_from(cfg: &AppConfig, next: NextPlan) -> LivePlan {
    let left = (cfg.shutdown.snooze_max_count as i32 - next.snooze_used).max(0);
    LivePlan {
        rule_id: next.rule_id,
        kind: next.kind.as_str().into(),
        name: next.name,
        action: next.action,
        origin: next.origin,
        fire_at_ms: db::local_to_ms(next.fire_at),
        logical_date: next.logical_date.map(|d| d.to_string()),
        warn_offsets_sec: next.warn_offsets_sec,
        wake_grace: next.wake_grace,
        snooze_used: next.snooze_used,
        snooze_left: left,
    }
}

async fn fire_warnings(app: &AppHandle) {
    let cfg = cfg_of(app);
    let now = chrono::Utc::now().timestamp_millis();
    let state = app.state::<AppState>();
    let Some(plan) = state.live.lock().expect("live").plan.clone() else {
        return;
    };
    let remain_ms = plan.fire_at_ms - now;
    if remain_ms <= 0 {
        execute_current(app, None).await;
        return;
    }
    let remain_sec = remain_ms / 1000;
    let mut offsets = plan.warn_offsets_sec.clone();
    offsets.sort_unstable();
    let last = *offsets.first().unwrap_or(&60);
    let mut newly = Vec::new();
    {
        let mut live = state.live.lock().expect("live");
        for off in &offsets {
            if remain_sec <= *off && !live.fired.contains(off) {
                live.fired.push(*off);
                newly.push(*off);
            }
        }
        if !newly.is_empty() {
            live.phase = "warning".into();
        }
    }
    if remain_sec <= 10 {
        let _ = app.emit("shutdown://tick", serde_json::json!({ "remainSec": remain_sec }));
    }
    if newly.is_empty() {
        return;
    }
    let todos = if cfg.todo.list_in_warning {
        db::warning_todos(&state.db, cfg.todo.max_in_warning).await.unwrap_or_default()
    } else {
        Vec::new()
    };
    for off in newly {
        let is_last = off == last || remain_sec <= last;
        let payload = serde_json::json!({
            "targetAt": plan.fire_at_ms,
            "remainSec": remain_sec,
            "offsetSec": off,
            "isLast": is_last,
            "origin": plan.origin,
            "action": plan.action,
            "todos": todos,
            "snoozeLeft": plan.snooze_left,
            "snoozeMinutes": cfg.shutdown.snooze_minutes,
            "allowCancel": cfg.shutdown.allow_cancel,
            "dryRun": cfg.shutdown.dry_run,
        });
        let _ = app.emit("shutdown://warning", &payload);
        let early_popup = cfg.warning.early_style == "popup";
        if cfg.warning.popup_enabled && (is_last || early_popup) {
            crate::winmgr::ensure_warning(app, &cfg);
        }
        if cfg.warning.system_notification {
            crate::winmgr::notify(
                app,
                "即将关机",
                &format!("{}，剩余约 {} 秒。请先保存文件。", plan.origin, remain_sec.max(0)),
            );
        }
        crate::tray::refresh(app);
    }
}

pub async fn execute_current(app: &AppHandle, override_action: Option<PowerAction>) {
    let state = app.state::<AppState>();
    let cfg = cfg_of(app);
    let plan = state.live.lock().expect("live").plan.clone();
    let Some(plan) = plan else {
        return;
    };
    {
        let mut live = state.live.lock().expect("live");
        if live.phase == "executing" {
            return;
        }
        live.phase = "executing".into();
    }
    let _ = app.emit(
        "shutdown://executing",
        serde_json::json!({ "action": plan.action, "dryRun": cfg.shutdown.dry_run }),
    );
    let action = override_action
        .or_else(|| PowerAction::parse(&plan.action))
        .unwrap_or(cfg.shutdown.action);
    let report = power::execute(HostOs::current(), action, cfg.shutdown.dry_run, cfg.shutdown.force_close_apps);
    let _ = db::log_event(&state.db, Some(plan.rule_id), plan.fire_at_ms, &report.result, &report.detail).await;
    if plan.kind == "daily" {
        if let Some(date) = &plan.logical_date {
            let _ = db::mark_daily_fired(&state.db, plan.rule_id, date).await;
        }
    } else if report.result == "failed" {
        let _ = db::set_rule_status(&state.db, plan.rule_id, "pending").await;
        {
            let mut live = state.live.lock().expect("live");
            live.last_error = Some(report.detail.clone());
        }
        let _ = db::set_snoozed_to(&state.db, plan.rule_id, chrono::Utc::now().timestamp_millis() + 120_000, plan.snooze_used).await;
    } else {
        let _ = db::set_rule_status(&state.db, plan.rule_id, "fired").await;
    }
    if report.result == "failed" {
        let _ = app.emit("shutdown://error", serde_json::json!({ "detail": report.detail }));
        crate::winmgr::notify(app, "关机没有成功", &report.detail);
    }
    close_warning(app);
    {
        let mut live = state.live.lock().expect("live");
        live.phase = "idle".into();
        live.plan = None;
        live.fired.clear();
    }
    recompute(app).await;
}

pub async fn cancel_current(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let plan = state.live.lock().expect("live").plan.clone().ok_or("当前没有关机计划")?;
    if plan.kind == "daily" {
        let date = plan.logical_date.clone().unwrap_or_else(|| Local::now().date_naive().to_string());
        db::set_skip_date(&state.db, plan.rule_id, &date).await.map_err(|e| e.to_string())?;
    } else {
        db::set_rule_status(&state.db, plan.rule_id, "cancelled").await.map_err(|e| e.to_string())?;
    }
    let _ = db::log_event(&state.db, Some(plan.rule_id), plan.fire_at_ms, "cancelled", "用户取消本次").await;
    let _ = app.emit("shutdown://cancelled", serde_json::json!({ "ruleId": plan.rule_id }));
    close_warning(app);
    recompute(app).await;
    Ok(())
}

pub async fn snooze_current(app: &AppHandle, minutes: Option<i64>) -> Result<i32, String> {
    let state = app.state::<AppState>();
    let cfg = cfg_of(app);
    if cfg.shutdown.snooze_max_count <= 0 {
        return Err("已禁用延后".into());
    }
    let plan = state.live.lock().expect("live").plan.clone().ok_or("当前没有关机计划")?;
    if plan.snooze_used >= cfg.shutdown.snooze_max_count as i32 {
        return Err("已达延后上限".into());
    }
    let mins = minutes.unwrap_or(cfg.shutdown.snooze_minutes).clamp(1, 120);
    let used = plan.snooze_used + 1;
    let at = chrono::Utc::now().timestamp_millis() + mins * 60_000;
    if plan.kind == "countdown" {
        db::set_countdown_snooze(&state.db, plan.rule_id, at, used, mins).await.map_err(|e| e.to_string())?;
    } else {
        db::set_snoozed_to(&state.db, plan.rule_id, at, used).await.map_err(|e| e.to_string())?;
    }
    let left = cfg.shutdown.snooze_max_count as i32 - used;
    let _ = db::log_event(&state.db, Some(plan.rule_id), plan.fire_at_ms, "snoozed", &format!("延后 {mins} 分钟，剩余 {left} 次")).await;
    let _ = app.emit("shutdown://snoozed", serde_json::json!({ "minutes": mins, "left": left }));
    close_warning(app);
    recompute(app).await;
    Ok(left)
}

fn close_warning(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("warning") {
        let _ = win.close();
    }
}

async fn check_todos(app: &AppHandle) {
    let state = app.state::<AppState>();
    let cfg = cfg_of(app);
    let now = chrono::Utc::now().timestamp_millis();
    let due = db::due_todos(&state.db, now).await.unwrap_or_default();
    if due.is_empty() {
        return;
    }
    for mut todo in due {
        let _ = app.emit(
            "todo://due",
            serde_json::json!({ "id": todo.id, "title": todo.title, "dueAt": todo.due_at }),
        );
        if matches!(cfg.todo.notify_style.as_str(), "system" | "both") {
            crate::winmgr::notify(app, "待办提醒", &format!("该做「{}」啦", todo.title));
        }
        todo.next_fire_at = None;
        let _ = db::save_todo(&state.db, &todo).await;
    }
    state.live.lock().expect("live").todo_due = true;
    let _ = app.emit("todo://changed", serde_json::json!({}));
    crate::tray::refresh(app);
}

pub fn advance_todo(todo: &mut TodoRow, cfg: &AppConfig, day_of: &dyn Fn(NaiveDate) -> DayType) {
    let now_ms = chrono::Utc::now().timestamp_millis();
    if todo.repeat_kind == "none" || todo.due_at.is_none() {
        todo.status = "done".into();
        todo.completed_at = Some(now_ms);
        todo.next_fire_at = None;
        return;
    }
    let due = db::ms_to_local(todo.due_at.unwrap_or(now_ms));
    let spec = RepeatSpec {
        kind: todo.repeat_kind.clone(),
        weekdays: todo.repeat_weekdays,
        until: todo.repeat_until.as_deref().and_then(parse_date),
    };
    match todo::next_due_after(due, &spec, day_of) {
        Some(next) => {
            let next_ms = db::local_to_ms(next);
            todo.due_at = Some(next_ms);
            todo.status = "open".into();
            todo.completed_at = None;
            todo.snooze_used = 0;
            todo.snoozed_until = None;
            let remind = if todo.remind_before_min >= 0 {
                todo.remind_before_min
            } else {
                cfg.todo.remind_before_min
            };
            todo.next_fire_at = Some(db::local_to_ms(todo::notification_at(next, remind)));
        }
        None => {
            todo.status = "done".into();
            todo.completed_at = Some(now_ms);
            todo.next_fire_at = None;
        }
    }
}

pub async fn spawn(app: AppHandle) {
    let tick_app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let pace = tick(&tick_app).await;
            let notify = tick_app.state::<AppState>().notify.clone();
            tokio::select! {
                _ = notify.notified() => {}
                _ = tokio::time::sleep(pace) => {}
            }
        }
    });
    let holiday_app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            refresh_holidays_if_due(&holiday_app, false).await;
            tokio::time::sleep(std::time::Duration::from_secs(60 * 30)).await;
        }
    });
}

async fn tick(app: &AppHandle) -> std::time::Duration {
    recompute(app).await;
    fire_warnings(app).await;
    check_todos(app).await;
    let remain = app
        .state::<AppState>()
        .live
        .lock()
        .expect("live")
        .plan
        .as_ref()
        .map(|p| p.fire_at_ms - chrono::Utc::now().timestamp_millis())
        .unwrap_or(60_000);
    if remain <= 10_000 {
        std::time::Duration::from_millis(500)
    } else {
        std::time::Duration::from_secs(2)
    }
}

pub async fn refresh_holidays_if_due(app: &AppHandle, force: bool) -> String {
    let cfg = cfg_of(app);
    if !cfg.daily.use_holiday_data && !force {
        return "未启用节假日数据".into();
    }
    let years = holiday::years_to_fetch(Local::now().date_naive(), cfg.daily.holiday_prefetch_next_year);
    let mut notes = Vec::new();
    for year in years {
        let meta = db::holiday_meta(&app.state::<AppState>().db, year).await.ok().flatten();
        let due = force
            || holiday::should_check(
                chrono::Utc::now().timestamp_millis(),
                meta.as_ref().and_then(|m| m.checked_at),
                meta.as_ref().and_then(|m| m.status.as_deref()),
                meta.as_ref().map(|m| m.fail_count).unwrap_or(0),
                cfg.daily.holiday_check_days,
            );
        if !due && !cfg.daily.holiday_check_on_start {
            continue;
        }
        if !due && !force {
            // 启动时检查由 holiday_check_on_start 控制；定时循环里 should_check 已经为 false 就跳过。
            if meta.as_ref().and_then(|m| m.fetched_at).is_some() {
                continue;
            }
        }
        match fetch_year(&cfg, year).await {
            Ok((rows, source)) => {
                let _ = db::replace_year(&app.state::<AppState>().db, year, &rows, None).await;
                notes.push(format!("{year} 年已从 {source} 更新 {} 天", rows.len()));
            }
            Err(err) => {
                let _ = db::mark_holiday_check(&app.state::<AppState>().db, year, "failed").await;
                notes.push(format!("{year} 年更新失败：{err}"));
            }
        }
    }
    if notes.is_empty() {
        "节假日缓存仍有效".into()
    } else {
        let text = notes.join("；");
        let _ = app.emit("holiday://updated", serde_json::json!({ "message": text }));
        recompute(app).await;
        text
    }
}

async fn fetch_year(cfg: &AppConfig, year: i32) -> Result<(Vec<holiday::HolidayRow>, String), String> {
    let mut builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(cfg.daily.holiday_timeout_sec.max(3) as u64));
    if !cfg.daily.holiday_proxy.trim().is_empty() {
        let proxy = reqwest::Proxy::all(cfg.daily.holiday_proxy.trim()).map_err(|e| e.to_string())?;
        builder = builder.proxy(proxy);
    }
    let client = builder.build().map_err(|e| e.to_string())?;
    let primary = cfg.daily.holiday_source.replace("{year}", &year.to_string());
    if let Ok(text) = get_text(&client, &primary).await {
        if let Ok(rows) = holiday::parse_holiday_cn(&text) {
            if !rows.is_empty() {
                return Ok((rows, "holiday-cn".into()));
            }
        }
    }
    if !cfg.daily.holiday_fallback_source.trim().is_empty() {
        let url = cfg.daily.holiday_fallback_source.replace("{year}", &year.to_string());
        if let Ok(text) = get_text(&client, &url).await {
            if let Ok(rows) = holiday::parse_timor(&text, year) {
                if !rows.is_empty() {
                    return Ok((rows, "timor".into()));
                }
            }
        }
    }
    Err("主源和备用源都没有返回可用数据".into())
}

async fn get_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.text().await.map_err(|e| e.to_string())
}

pub async fn seed_demo(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut cfg = cfg_of(app);
    cfg.shutdown.dry_run = true;
    cfg.general.onboarding_done = true;
    cfg.pet.enabled = true;
    {
        *state.config.write().expect("config") = cfg.clone();
    }
    let _ = db::save_settings(&state.db, &cfg).await;
    let _ = db::ensure_daily_rules(&state.db, &cfg).await;
    let existing = db::list_todos(&state.db).await.unwrap_or_default();
    if existing.is_empty() {
        let now = chrono::Utc::now().timestamp_millis();
        for (title, due_off, done) in [
            ("提交周报", Some(2 * 3_600_000), false),
            ("买牛奶", Some(5 * 3_600_000), false),
            ("给妈妈打电话", Some(-3_600_000), true),
        ] {
            let _ = db::insert_todo(
                &state.db,
                &TodoRow {
                    id: 0,
                    title: title.into(),
                    note: None,
                    due_at: due_off.map(|o| now + o),
                    remind_before_min: 0,
                    repeat_kind: "none".into(),
                    repeat_weekdays: 0,
                    repeat_until: None,
                    priority: 0,
                    status: if done { "done".into() } else { "open".into() },
                    next_fire_at: if done { None } else { due_off.map(|o| now + o) },
                    snoozed_until: None,
                    snooze_used: 0,
                    list_in_warning: true,
                    completed_at: if done { Some(now) } else { None },
                },
            )
            .await;
        }
    }
    let rules = db::list_rules(&state.db).await.unwrap_or_default();
    if !rules.iter().any(|r| r.kind == "countdown" && r.status == "pending") {
        let at = chrono::Utc::now().timestamp_millis() + 55_000;
        let id = db::insert_rule(
            &state.db,
            &RuleRow {
                id: 0,
                kind: "countdown".into(),
                name: "演示倒计时".into(),
                day_type: None,
                time_of_day: None,
                target_at: Some(at),
                duration_sec: Some(55),
                action: "shutdown".into(),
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
        .unwrap_or(0);
        let _ = db::cancel_other_countdowns(&state.db, id).await;
    }
}

pub fn resolved_power(cfg: &AppConfig, explicit: Option<String>, countdown: bool) -> PowerAction {
    explicit
        .as_deref()
        .and_then(PowerAction::parse)
        .unwrap_or_else(|| resolved_action(cfg, countdown))
}
