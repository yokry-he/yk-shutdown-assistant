use crate::config::AppConfig;
use crate::domain::{parse_date, parse_time, DayType, PowerAction, RuleKind};
use crate::holiday::HolidayRow;
use crate::scheduler::SchedRule;
use chrono::{DateTime, Local, LocalResult, NaiveDate, NaiveDateTime, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::{sqlite::SqlitePoolOptions, Row, SqlitePool};
use std::path::Path;

pub fn ms_to_local(ms: i64) -> NaiveDateTime {
    DateTime::from_timestamp_millis(ms)
        .unwrap_or_else(|| DateTime::from_timestamp(0, 0).unwrap())
        .with_timezone(&Local)
        .naive_local()
}

pub fn local_to_ms(dt: NaiveDateTime) -> i64 {
    match Local.from_local_datetime(&dt) {
        LocalResult::Single(d) => d.timestamp_millis(),
        LocalResult::Ambiguous(early, _) => early.timestamp_millis(),
        LocalResult::None => {
            let fixed = crate::clock::resolve_local(&Local, dt.date(), dt.time());
            fixed.timestamp_millis()
        }
    }
}

pub async fn open_pool(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::query("PRAGMA journal_mode=WAL").execute(&mut *conn).await?;
                sqlx::query("PRAGMA busy_timeout=5000").execute(&mut *conn).await?;
                sqlx::query("PRAGMA foreign_keys=ON").execute(&mut *conn).await?;
                Ok(())
            })
        })
        .connect(&url)
        .await?;
    let sql = include_str!("../migrations/0001_init.sql");
    for stmt in sql.split(';') {
        let stmt = stmt.trim();
        if stmt.is_empty() {
            continue;
        }
        sqlx::query(stmt).execute(&pool).await?;
    }
    Ok(pool)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleRow {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub day_type: Option<String>,
    pub time_of_day: Option<String>,
    pub target_at: Option<i64>,
    pub duration_sec: Option<i64>,
    pub action: String,
    pub enabled: bool,
    pub warn_offsets_sec: Option<Vec<i64>>,
    pub skip_date: Option<String>,
    pub status: String,
    pub snooze_used: i32,
    pub snoozed_to: Option<i64>,
    pub last_fired_on: Option<String>,
}

impl RuleRow {
    pub fn to_sched(&self) -> Option<SchedRule> {
        Some(SchedRule {
            id: self.id,
            kind: RuleKind::parse(&self.kind)?,
            name: self.name.clone(),
            day_type: self.day_type.as_deref().and_then(DayType::parse),
            time_of_day: self.time_of_day.as_deref().and_then(parse_time),
            target_local: self.target_at.map(ms_to_local),
            action: self.action.clone(),
            enabled: self.enabled,
            skip_date: self.skip_date.as_deref().and_then(parse_date),
            status: self.status.clone(),
            snoozed_to_local: self.snoozed_to.map(ms_to_local),
            last_fired_on: self.last_fired_on.as_deref().and_then(parse_date),
            warn_offsets_sec: self.warn_offsets_sec.clone(),
            snooze_used: self.snooze_used,
        })
    }
}

fn opt_string(row: &sqlx::sqlite::SqliteRow, name: &str) -> Option<String> {
    row.try_get::<Option<String>, _>(name).ok().flatten()
}
fn req_string(row: &sqlx::sqlite::SqliteRow, name: &str) -> String {
    row.try_get::<String, _>(name).unwrap_or_default()
}
fn opt_i64(row: &sqlx::sqlite::SqliteRow, name: &str) -> Option<i64> {
    row.try_get::<Option<i64>, _>(name).ok().flatten()
}
fn req_i64(row: &sqlx::sqlite::SqliteRow, name: &str) -> i64 {
    row.try_get::<i64, _>(name).unwrap_or(0)
}

fn map_rule(row: &sqlx::sqlite::SqliteRow) -> RuleRow {
    let offsets = opt_string(row, "warn_offsets_sec");
    RuleRow {
        id: req_i64(row, "id"),
        kind: req_string(row, "kind"),
        name: req_string(row, "name"),
        day_type: opt_string(row, "day_type"),
        time_of_day: opt_string(row, "time_of_day"),
        target_at: opt_i64(row, "target_at"),
        duration_sec: opt_i64(row, "duration_sec"),
        action: {
            let action = req_string(row, "action");
            if action.is_empty() { "shutdown".into() } else { action }
        },
        enabled: req_i64(row, "enabled") != 0,
        warn_offsets_sec: offsets.and_then(|s| serde_json::from_str(&s).ok()),
        skip_date: opt_string(row, "skip_date"),
        status: {
            let status = req_string(row, "status");
            if status.is_empty() { "pending".into() } else { status }
        },
        snooze_used: req_i64(row, "snooze_used") as i32,
        snoozed_to: opt_i64(row, "snoozed_to"),
        last_fired_on: opt_string(row, "last_fired_on"),
    }
}

pub async fn list_rules(pool: &SqlitePool) -> Result<Vec<RuleRow>, sqlx::Error> {
    let rows = sqlx::query("SELECT * FROM shutdown_rules ORDER BY id")
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(map_rule).collect())
}

pub async fn insert_rule(pool: &SqlitePool, row: &RuleRow) -> Result<i64, sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    let offsets = row
        .warn_offsets_sec
        .as_ref()
        .map(|v| serde_json::to_string(v).unwrap_or_else(|_| "null".into()));
    let result = sqlx::query(
        "INSERT INTO shutdown_rules
        (kind, name, day_type, time_of_day, target_at, duration_sec, action, enabled, warn_offsets_sec, skip_date, status, snooze_used, snoozed_to, last_fired_on, created_at, updated_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&row.kind)
    .bind(&row.name)
    .bind(&row.day_type)
    .bind(&row.time_of_day)
    .bind(row.target_at)
    .bind(row.duration_sec)
    .bind(&row.action)
    .bind(if row.enabled { 1 } else { 0 })
    .bind(offsets)
    .bind(&row.skip_date)
    .bind(&row.status)
    .bind(row.snooze_used)
    .bind(row.snoozed_to)
    .bind(&row.last_fired_on)
    .bind(now)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(result.last_insert_rowid())
}

pub async fn set_rule_status(pool: &SqlitePool, id: i64, status: &str) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query("UPDATE shutdown_rules SET status = ?, updated_at = ? WHERE id = ?")
        .bind(status)
        .bind(now)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn mark_daily_fired(pool: &SqlitePool, id: i64, logical: &str) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "UPDATE shutdown_rules SET last_fired_on = ?, snoozed_to = NULL, snooze_used = 0, updated_at = ? WHERE id = ?",
    )
    .bind(logical)
    .bind(now)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_skip_date(pool: &SqlitePool, id: i64, date: &str) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "UPDATE shutdown_rules SET skip_date = ?, snoozed_to = NULL, snooze_used = 0, updated_at = ? WHERE id = ?",
    )
    .bind(date)
    .bind(now)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_snoozed_to(pool: &SqlitePool, id: i64, at_ms: i64, used: i32) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "UPDATE shutdown_rules SET snoozed_to = ?, snooze_used = ?, updated_at = ? WHERE id = ?",
    )
    .bind(at_ms)
    .bind(used)
    .bind(now)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

/// 倒计时被延后后，标题改成这一段的新时长。每日规则仍只改触发点，不改名字。
pub async fn set_countdown_snooze(pool: &SqlitePool, id: i64, at_ms: i64, used: i32, minutes: i64) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    let name = format!("已延后 {minutes} 分钟");
    sqlx::query(
        "UPDATE shutdown_rules SET snoozed_to = ?, snooze_used = ?, name = ?, duration_sec = ?, updated_at = ? WHERE id = ?",
    )
    .bind(at_ms)
    .bind(used)
    .bind(name)
    .bind(minutes * 60)
    .bind(now)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_rule(pool: &SqlitePool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM shutdown_rules WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn cancel_other_countdowns(pool: &SqlitePool, keep: i64) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "UPDATE shutdown_rules SET status = 'cancelled', updated_at = ? WHERE kind = 'countdown' AND status = 'pending' AND id != ?",
    )
    .bind(now)
    .bind(keep)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn ensure_daily_rules(pool: &SqlitePool, cfg: &AppConfig) -> Result<(), sqlx::Error> {
    let rows = list_rules(pool).await?;
    for (day, enabled, time) in [
        ("workday", cfg.daily.workday_enabled, cfg.daily.workday_time.as_str()),
        ("restday", cfg.daily.restday_enabled, cfg.daily.restday_time.as_str()),
    ] {
        let action = cfg.shutdown.action.as_str();
        let name = format!(
            "{} {}",
            if day == "workday" { "工作日" } else { "休息日" },
            time
        );
        if let Some(existing) = rows.iter().find(|r| r.kind == "daily" && r.day_type.as_deref() == Some(day)) {
            let now = chrono::Utc::now().timestamp_millis();
            sqlx::query(
                "UPDATE shutdown_rules SET name = ?, time_of_day = ?, enabled = ?, action = ?, updated_at = ? WHERE id = ?",
            )
            .bind(&name)
            .bind(time)
            .bind(if enabled { 1 } else { 0 })
            .bind(action)
            .bind(now)
            .bind(existing.id)
            .execute(pool)
            .await?;
        } else {
            insert_rule(
                pool,
                &RuleRow {
                    id: 0,
                    kind: "daily".into(),
                    name,
                    day_type: Some(day.into()),
                    time_of_day: Some(time.into()),
                    target_at: None,
                    duration_sec: None,
                    action: action.into(),
                    enabled,
                    warn_offsets_sec: None,
                    skip_date: None,
                    status: "pending".into(),
                    snooze_used: 0,
                    snoozed_to: None,
                    last_fired_on: None,
                },
            )
            .await?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoRow {
    pub id: i64,
    pub title: String,
    pub note: Option<String>,
    pub due_at: Option<i64>,
    pub remind_before_min: i64,
    pub repeat_kind: String,
    pub repeat_weekdays: i32,
    pub repeat_until: Option<String>,
    pub priority: i32,
    pub status: String,
    pub next_fire_at: Option<i64>,
    pub snoozed_until: Option<i64>,
    pub snooze_used: i32,
    pub list_in_warning: bool,
    pub completed_at: Option<i64>,
}

fn map_todo(row: &sqlx::sqlite::SqliteRow) -> TodoRow {
    let repeat = req_string(row, "repeat_kind");
    let status = req_string(row, "status");
    TodoRow {
        id: req_i64(row, "id"),
        title: req_string(row, "title"),
        note: opt_string(row, "note"),
        due_at: opt_i64(row, "due_at"),
        remind_before_min: req_i64(row, "remind_before_min"),
        repeat_kind: if repeat.is_empty() { "none".into() } else { repeat },
        repeat_weekdays: req_i64(row, "repeat_weekdays") as i32,
        repeat_until: opt_string(row, "repeat_until"),
        priority: req_i64(row, "priority") as i32,
        status: if status.is_empty() { "open".into() } else { status },
        next_fire_at: opt_i64(row, "next_fire_at"),
        snoozed_until: opt_i64(row, "snoozed_until"),
        snooze_used: req_i64(row, "snooze_used") as i32,
        list_in_warning: req_i64(row, "list_in_warning") != 0,
        completed_at: opt_i64(row, "completed_at"),
    }
}

pub async fn list_todos(pool: &SqlitePool) -> Result<Vec<TodoRow>, sqlx::Error> {
    let rows = sqlx::query("SELECT * FROM todos ORDER BY id DESC")
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(map_todo).collect())
}

pub async fn get_todo(pool: &SqlitePool, id: i64) -> Result<Option<TodoRow>, sqlx::Error> {
    let row = sqlx::query("SELECT * FROM todos WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row.as_ref().map(map_todo))
}

pub async fn insert_todo(pool: &SqlitePool, row: &TodoRow) -> Result<i64, sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    let result = sqlx::query(
        "INSERT INTO todos
        (title, note, due_at, remind_before_min, repeat_kind, repeat_weekdays, repeat_until, priority, status, next_fire_at, snoozed_until, snooze_used, list_in_warning, completed_at, created_at, updated_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&row.title)
    .bind(&row.note)
    .bind(row.due_at)
    .bind(row.remind_before_min)
    .bind(&row.repeat_kind)
    .bind(row.repeat_weekdays)
    .bind(&row.repeat_until)
    .bind(row.priority)
    .bind(&row.status)
    .bind(row.next_fire_at)
    .bind(row.snoozed_until)
    .bind(row.snooze_used)
    .bind(if row.list_in_warning { 1 } else { 0 })
    .bind(row.completed_at)
    .bind(now)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(result.last_insert_rowid())
}

pub async fn save_todo(pool: &SqlitePool, row: &TodoRow) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "UPDATE todos SET title=?, note=?, due_at=?, remind_before_min=?, repeat_kind=?, repeat_weekdays=?, repeat_until=?, priority=?, status=?, next_fire_at=?, snoozed_until=?, snooze_used=?, list_in_warning=?, completed_at=?, updated_at=? WHERE id=?",
    )
    .bind(&row.title)
    .bind(&row.note)
    .bind(row.due_at)
    .bind(row.remind_before_min)
    .bind(&row.repeat_kind)
    .bind(row.repeat_weekdays)
    .bind(&row.repeat_until)
    .bind(row.priority)
    .bind(&row.status)
    .bind(row.next_fire_at)
    .bind(row.snoozed_until)
    .bind(row.snooze_used)
    .bind(if row.list_in_warning { 1 } else { 0 })
    .bind(row.completed_at)
    .bind(now)
    .bind(row.id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_todo(pool: &SqlitePool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM todos WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn due_todos(pool: &SqlitePool, now_ms: i64) -> Result<Vec<TodoRow>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT * FROM todos WHERE status = 'open' AND next_fire_at IS NOT NULL AND next_fire_at <= ? ORDER BY next_fire_at",
    )
    .bind(now_ms)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(map_todo).collect())
}

#[derive(Debug, Clone, Serialize)]
pub struct WarningTodo {
    pub id: i64,
    pub title: String,
    pub due_at: Option<i64>,
}

pub async fn warning_todos(pool: &SqlitePool, limit: i64) -> Result<Vec<WarningTodo>, sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    let rows = sqlx::query(
        "SELECT id, title, due_at FROM todos
         WHERE status = 'open' AND list_in_warning = 1
           AND (due_at IS NULL OR due_at <= ?)
         ORDER BY CASE WHEN due_at IS NULL THEN 1 ELSE 0 END, due_at, priority DESC
         LIMIT ?",
    )
    .bind(now + 36 * 3_600_000)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| WarningTodo {
            id: req_i64(r, "id"),
            title: req_string(r, "title"),
            due_at: opt_i64(r, "due_at"),
        })
        .collect())
}

pub async fn load_settings(pool: &SqlitePool) -> Result<Map<String, Value>, sqlx::Error> {
    let rows = sqlx::query("SELECT key, value FROM settings")
        .fetch_all(pool)
        .await?;
    let mut map = Map::new();
    for row in rows {
        let key: String = row.try_get("key")?;
        let value: String = row.try_get("value")?;
        if let Ok(v) = serde_json::from_str::<Value>(&value) {
            map.insert(key, v);
        }
    }
    Ok(map)
}

pub async fn save_settings(pool: &SqlitePool, cfg: &AppConfig) -> Result<(), sqlx::Error> {
    let flat = crate::config::flatten(cfg);
    let now = chrono::Utc::now().timestamp_millis();
    for (key, value) in flat {
        let text = serde_json::to_string(&value).unwrap_or_else(|_| "null".into());
        sqlx::query(
            "INSERT INTO settings(key, value, updated_at) VALUES (?, ?, ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(text)
        .bind(now)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn log_event(
    pool: &SqlitePool,
    rule_id: Option<i64>,
    planned_at: i64,
    result: &str,
    detail: &str,
) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "INSERT INTO shutdown_log(rule_id, planned_at, result, detail, logged_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(rule_id)
    .bind(planned_at)
    .bind(result)
    .bind(detail)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn cleanup(pool: &SqlitePool, cfg: &AppConfig) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    let history_before = now - cfg.data.history_keep_days * 86_400_000;
    sqlx::query("DELETE FROM shutdown_log WHERE logged_at < ?")
        .bind(history_before)
        .execute(pool)
        .await?;
    if cfg.todo.keep_done_days > 0 {
        let done_before = now - cfg.todo.keep_done_days * 86_400_000;
        sqlx::query("DELETE FROM todos WHERE status = 'done' AND completed_at IS NOT NULL AND completed_at < ?")
            .bind(done_before)
            .execute(pool)
            .await?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct HolidayDto {
    pub date: String,
    pub name: String,
    pub is_off_day: bool,
    pub source: String,
}

pub async fn holidays_between(pool: &SqlitePool, start: &str, end: &str) -> Result<Vec<HolidayDto>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT date, name, is_off_day, source FROM holidays WHERE date >= ? AND date <= ? ORDER BY date",
    )
    .bind(start)
    .bind(end)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| HolidayDto {
            date: req_string(r, "date"),
            name: req_string(r, "name"),
            is_off_day: req_i64(r, "is_off_day") != 0,
            source: req_string(r, "source"),
        })
        .collect())
}

pub async fn replace_year(pool: &SqlitePool, year: i32, rows: &[HolidayRow], etag: Option<String>) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM holidays WHERE year = ?")
        .bind(year)
        .execute(&mut *tx)
        .await?;
    for row in rows {
        sqlx::query(
            "INSERT INTO holidays(date, year, name, is_off_day, source) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(date) DO UPDATE SET year=excluded.year, name=excluded.name, is_off_day=excluded.is_off_day, source=excluded.source",
        )
        .bind(&row.date)
        .bind(row.year)
        .bind(&row.name)
        .bind(if row.is_off_day { 1 } else { 0 })
        .bind(&row.source)
        .execute(&mut *tx)
        .await?;
    }
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "INSERT INTO holiday_meta(year, fetched_at, checked_at, etag, status, fail_count)
         VALUES (?, ?, ?, ?, 'ok', 0)
         ON CONFLICT(year) DO UPDATE SET fetched_at=excluded.fetched_at, checked_at=excluded.checked_at, etag=excluded.etag, status='ok', fail_count=0",
    )
    .bind(year)
    .bind(now)
    .bind(now)
    .bind(etag)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn mark_holiday_check(pool: &SqlitePool, year: i32, status: &str) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "INSERT INTO holiday_meta(year, checked_at, status, fail_count)
         VALUES (?, ?, ?, CASE WHEN ? = 'ok' THEN 0 ELSE 1 END)
         ON CONFLICT(year) DO UPDATE SET
           checked_at = excluded.checked_at,
           status = excluded.status,
           fail_count = CASE WHEN excluded.status = 'ok' THEN 0 ELSE holiday_meta.fail_count + 1 END",
    )
    .bind(year)
    .bind(now)
    .bind(status)
    .bind(status)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct HolidayMeta {
    pub year: i32,
    pub fetched_at: Option<i64>,
    pub checked_at: Option<i64>,
    pub etag: Option<String>,
    pub status: Option<String>,
    pub fail_count: i64,
}

pub async fn holiday_meta(pool: &SqlitePool, year: i32) -> Result<Option<HolidayMeta>, sqlx::Error> {
    let row = sqlx::query("SELECT * FROM holiday_meta WHERE year = ?")
        .bind(year)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| HolidayMeta {
        year,
        fetched_at: opt_i64(&r, "fetched_at"),
        checked_at: opt_i64(&r, "checked_at"),
        etag: opt_string(&r, "etag"),
        status: opt_string(&r, "status"),
        fail_count: req_i64(&r, "fail_count"),
    }))
}

pub async fn holiday_map(pool: &SqlitePool, start: NaiveDate, end: NaiveDate) -> Result<std::collections::HashMap<NaiveDate, crate::domain::HolidayNote>, sqlx::Error> {
    let rows = holidays_between(pool, &start.to_string(), &end.to_string()).await?;
    let mut map = std::collections::HashMap::new();
    for row in rows {
        if let Some(date) = parse_date(&row.date) {
            map.insert(
                date,
                crate::domain::HolidayNote {
                    name: row.name,
                    is_off_day: row.is_off_day,
                },
            );
        }
    }
    Ok(map)
}

#[derive(Debug, Clone, Serialize)]
pub struct OverrideDto {
    pub date: String,
    pub day_type: String,
    pub note: Option<String>,
}

pub async fn list_overrides(pool: &SqlitePool) -> Result<Vec<OverrideDto>, sqlx::Error> {
    let rows = sqlx::query("SELECT date, day_type, note FROM day_overrides ORDER BY date")
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| OverrideDto {
            date: req_string(r, "date"),
            day_type: req_string(r, "day_type"),
            note: opt_string(r, "note"),
        })
        .collect())
}

pub async fn override_map(pool: &SqlitePool) -> Result<std::collections::HashMap<NaiveDate, DayType>, sqlx::Error> {
    let rows = list_overrides(pool).await?;
    let mut map = std::collections::HashMap::new();
    for row in rows {
        if let (Some(date), Some(kind)) = (parse_date(&row.date), DayType::parse(&row.day_type)) {
            map.insert(date, kind);
        }
    }
    Ok(map)
}

pub async fn set_override(pool: &SqlitePool, date: &str, day_type: &str, note: Option<String>) -> Result<(), sqlx::Error> {
    let now = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "INSERT INTO day_overrides(date, day_type, note, created_at) VALUES (?, ?, ?, ?)
         ON CONFLICT(date) DO UPDATE SET day_type = excluded.day_type, note = excluded.note",
    )
    .bind(date)
    .bind(day_type)
    .bind(note)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_override(pool: &SqlitePool, date: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM day_overrides WHERE date = ?")
        .bind(date)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn clear_holidays(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM holidays").execute(pool).await?;
    sqlx::query("DELETE FROM holiday_meta").execute(pool).await?;
    Ok(())
}

pub async fn clear_history(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM shutdown_log").execute(pool).await?;
    Ok(())
}

pub fn action_str(action: PowerAction) -> String {
    action.as_str().to_string()
}
