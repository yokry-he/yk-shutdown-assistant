use crate::domain::DayType;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Weekday};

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
