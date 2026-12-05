use crate::domain::DayType;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Weekday};
use serde::Serialize;

#[derive(Debug, Clone)]
pub struct RepeatSpec {
    pub kind: String,
    pub weekdays: i32,
    pub until: Option<NaiveDate>,
}

pub fn notification_at(due: NaiveDateTime, remind_before_min: i64) -> NaiveDateTime {
    due - Duration::minutes(remind_before_min.max(0))
}

pub fn weekday_bit(day: Weekday) -> i32 {
    1 << day.num_days_from_monday()
}

pub fn next_due_after(
    current: NaiveDateTime,
    spec: &RepeatSpec,
    day_of: &dyn Fn(NaiveDate) -> DayType,
) -> Option<NaiveDateTime> {
    let time = current.time();
    let next = match spec.kind.as_str() {
        "none" | "" => return None,
        "daily" => current.date().succ_opt()?.and_time(time),
        "workdays" => next_matching(current.date(), time, day_of, |t| t == DayType::Workday)?,
        "restdays" => next_matching(current.date(), time, day_of, |t| t == DayType::Restday)?,
        "weekly" => next_weekday(current.date(), time, spec.weekdays)?,
        "monthly" => next_month(current)?,
        _ => return None,
    };
    if let Some(until) = spec.until {
        if next.date() > until {
            return None;
        }
    }
    Some(next)
}

fn next_matching(
    from: NaiveDate,
    time: chrono::NaiveTime,
    day_of: &dyn Fn(NaiveDate) -> DayType,
    pred: impl Fn(DayType) -> bool,
) -> Option<NaiveDateTime> {
    let mut date = from.succ_opt()?;
    for _ in 0..370 {
        if pred(day_of(date)) {
            return Some(date.and_time(time));
        }
        date = date.succ_opt()?;
    }
    None
}

fn next_weekday(from: NaiveDate, time: chrono::NaiveTime, mask: i32) -> Option<NaiveDateTime> {
    let mask = if mask == 0 {
        weekday_bit(from.weekday())
    } else {
        mask
    };
    let mut date = from.succ_opt()?;
    for _ in 0..21 {
        if mask & weekday_bit(date.weekday()) != 0 {
            return Some(date.and_time(time));
        }
        date = date.succ_opt()?;
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverlayTodo {
    pub id: i64,
    pub title: String,
    pub due_ms: Option<i64>,
    pub status: String,
    pub completed_ms: Option<i64>,
}

/// 浮层只放「今天及以前到期」的未完成待办。没有截止时间的未完成项也算今天。
/// `include_done` 时再附上今天完成的条目。未完成排在前面，并按到期时刻排序。
pub fn select_overlay_todos(
    todos: &[OverlayTodo],
    today: NaiveDate,
    include_done: bool,
    max_items: usize,
    to_date: impl Fn(i64) -> NaiveDate,
) -> Vec<OverlayTodo> {
    let mut picked = Vec::new();
    for todo in todos {
        let due_day = todo.due_ms.map(&to_date);
        if todo.status == "open" {
            let show = due_day.map(|day| day <= today).unwrap_or(true);
            if show {
                picked.push(todo.clone());
            }
        } else if include_done && todo.status == "done" {
            let done_day = todo.completed_ms.map(&to_date).or(due_day);
            if done_day == Some(today) {
                picked.push(todo.clone());
            }
        }
    }
    picked.sort_by(|a, b| {
        let rank = |status: &str| if status == "open" { 0 } else { 1 };
        rank(&a.status)
            .cmp(&rank(&b.status))
            .then(a.due_ms.unwrap_or(i64::MAX).cmp(&b.due_ms.unwrap_or(i64::MAX)))
            .then(a.id.cmp(&b.id))
    });
    if max_items == 0 {
        picked.clear();
    } else {
        picked.truncate(max_items);
    }
    picked
}

fn next_month(current: NaiveDateTime) -> Option<NaiveDateTime> {
    let y = current.year();
    let m = current.month();
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let mut day = current.day();
    let date = loop {
        if let Some(d) = NaiveDate::from_ymd_opt(ny, nm, day) {
            break d;
        }
        if day == 0 {
            return None;
        }
        day -= 1;
    };
    Some(date.and_time(current.time()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, Weekday};

    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }
    fn weekend(date: NaiveDate) -> DayType {
        match date.weekday() {
            Weekday::Sat | Weekday::Sun => DayType::Restday,
            _ => DayType::Workday,
        }
    }

    #[test]
    fn repeats_daily_workday_and_weekly() {
        let spec = RepeatSpec {
            kind: "daily".into(),
            weekdays: 0,
            until: None,
        };
        assert_eq!(
            next_due_after(dt("2026-12-04 09:00:00"), &spec, &weekend).unwrap(),
            dt("2026-12-05 09:00:00")
        );
        let spec = RepeatSpec {
            kind: "workdays".into(),
            weekdays: 0,
            until: None,
        };
        // 周五的下一次工作日是下周一
        assert_eq!(
            next_due_after(dt("2026-12-04 15:00:00"), &spec, &weekend).unwrap(),
            dt("2026-12-07 15:00:00")
        );
        assert_eq!(weekday_bit(Weekday::Mon), 1);
        assert_eq!(weekday_bit(Weekday::Sun), 64);
        let spec = RepeatSpec {
            kind: "weekly".into(),
            weekdays: weekday_bit(Weekday::Fri),
            until: None,
        };
        assert_eq!(
            next_due_after(dt("2026-12-02 17:30:00"), &spec, &weekend).unwrap(),
            dt("2026-12-04 17:30:00")
        );
        let spec = RepeatSpec {
            kind: "none".into(),
            weekdays: 0,
            until: None,
        };
        assert!(next_due_after(dt("2026-12-02 17:30:00"), &spec, &weekend).is_none());
    }

    #[test]
    fn remind_before_and_until() {
        assert_eq!(
            notification_at(dt("2026-12-04 18:00:00"), 30),
            dt("2026-12-04 17:30:00")
        );
        let spec = RepeatSpec {
            kind: "daily".into(),
            weekdays: 0,
            until: Some(NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()),
        };
        assert!(next_due_after(dt("2026-12-04 09:00:00"), &spec, &weekend).is_none());
    }

    #[test]
    fn overlay_keeps_today_and_overdue_and_caps_the_list() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let to_date = |ms: i64| today + Duration::days(ms);
        let todos = vec![
            item(1, "明天", Some(1), "open", None),
            item(2, "今天晚些", Some(0), "open", None),
            item(3, "昨天没做完", Some(-1), "open", None),
            item(4, "没有时间", None, "open", None),
            item(5, "今天完成", Some(0), "done", Some(0)),
            item(6, "昨天完成", Some(-1), "done", Some(-1)),
        ];
        let open_only = select_overlay_todos(&todos, today, false, 8, to_date);
        let titles: Vec<_> = open_only.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["昨天没做完", "今天晚些", "没有时间"]);
        let with_done = select_overlay_todos(&todos, today, true, 8, to_date);
        assert_eq!(with_done.last().unwrap().title, "今天完成");
        assert!(!with_done.iter().any(|t| t.title == "昨天完成"));
        assert!(!with_done.iter().any(|t| t.title == "明天"));
        let capped = select_overlay_todos(&todos, today, false, 1, to_date);
        assert_eq!(capped.len(), 1);
        assert_eq!(capped[0].title, "昨天没做完");
    }

    fn item(id: i64, title: &str, due_ms: Option<i64>, status: &str, completed_ms: Option<i64>) -> OverlayTodo {
        OverlayTodo {
            id,
            title: title.into(),
            due_ms,
            status: status.into(),
            completed_ms,
        }
    }

    #[test]
    fn monthly_clamps_to_month_end() {
        let spec = RepeatSpec {
            kind: "monthly".into(),
            weekdays: 0,
            until: None,
        };
        assert_eq!(
            next_due_after(dt("2026-01-31 08:00:00"), &spec, &weekend).unwrap(),
            dt("2026-02-28 08:00:00")
        );
    }
}
