use crate::domain::{weekday_fallback, DayInfo, DaySource, DayType, HolidayNote};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolidayRow {
    pub date: String,
    pub year: i32,
    pub name: String,
    pub is_off_day: bool,
    pub source: String,
}

pub fn classify_day(
    date: NaiveDate,
    manual: Option<DayType>,
    holiday: Option<&HolidayNote>,
    use_holiday: bool,
) -> DayInfo {
    if let Some(day_type) = manual {
        return DayInfo {
            date,
            day_type,
            source: DaySource::Manual,
            name: None,
        };
    }
    if use_holiday {
        if let Some(note) = holiday {
            return DayInfo {
                date,
                day_type: if note.is_off_day {
                    DayType::Restday
                } else {
                    DayType::Workday
                },
                source: DaySource::Holiday,
                name: Some(note.name.clone()),
            };
        }
    }
    weekday_fallback(date)
}

pub fn parse_holiday_cn(body: &str) -> Result<Vec<HolidayRow>, String> {
    #[derive(Deserialize)]
    struct File {
        year: i32,
        days: Vec<Day>,
    }
    #[derive(Deserialize)]
    struct Day {
        name: String,
        date: String,
        #[serde(rename = "isOffDay")]
        is_off_day: bool,
    }
    let file: File = serde_json::from_str(body).map_err(|e| format!("holiday-cn 解析失败：{e}"))?;
    Ok(file
        .days
        .into_iter()
        .map(|d| HolidayRow {
            year: file.year,
            date: d.date,
            name: d.name,
            is_off_day: d.is_off_day,
            source: "holiday-cn".into(),
        })
        .collect())
}

pub fn parse_timor(body: &str, year: i32) -> Result<Vec<HolidayRow>, String> {
    #[derive(Deserialize)]
    struct Resp {
        code: i32,
        #[serde(default)]
        holiday: HashMap<String, Day>,
    }
    #[derive(Deserialize)]
    struct Day {
        holiday: bool,
        name: String,
        date: Option<String>,
    }
    let resp: Resp = serde_json::from_str(body).map_err(|e| format!("timor 解析失败：{e}"))?;
    if resp.code != 0 {
        return Err(format!("timor 返回 code={}", resp.code));
    }
    let mut rows: Vec<_> = resp
        .holiday
        .into_iter()
        .map(|(key, day)| {
            let date = day.date.unwrap_or_else(|| format!("{year}-{key}"));
            HolidayRow {
                year,
                date,
                name: day.name,
                is_off_day: day.holiday,
                source: "timor".into(),
            }
        })
        .collect();
    rows.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(rows)
}

pub fn backoff_secs(fail_count: i64) -> i64 {
    match fail_count {
        0 | 1 => 3600,
        2 => 6 * 3600,
        _ => 24 * 3600,
    }
}

pub fn should_check(now_ms: i64, checked_at: Option<i64>, status: Option<&str>, fail_count: i64, interval_days: i64) -> bool {
    let Some(checked) = checked_at else {
        return true;
    };
    let elapsed = now_ms.saturating_sub(checked) / 1000;
    if status == Some("ok") {
        elapsed >= interval_days.saturating_mul(86_400)
    } else {
        elapsed >= backoff_secs(fail_count)
    }
}

pub fn years_to_fetch(today: NaiveDate, prefetch_next: bool) -> Vec<i32> {
    let mut years = vec![today.year()];
    if prefetch_next && today.month() >= 11 {
        years.push(today.year() + 1);
    }
    years
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, Weekday};

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn priority_is_manual_then_holiday_then_weekend() {
        let sat = date(2026, 12, 5);
        assert_eq!(sat.weekday(), Weekday::Sat);
        let manual = classify_day(sat, Some(DayType::Workday), None, true);
        assert_eq!(manual.source, DaySource::Manual);
        assert_eq!(manual.day_type, DayType::Workday);

        let off = HolidayNote {
            name: "国庆节".into(),
            is_off_day: true,
        };
        let holiday = classify_day(date(2026, 10, 6), None, Some(&off), true);
        assert_eq!(holiday.source, DaySource::Holiday);
        assert_eq!(holiday.day_type, DayType::Restday);

        let makeup = HolidayNote {
            name: "国庆调休".into(),
            is_off_day: false,
        };
        let work = classify_day(sat, None, Some(&makeup), true);
        assert_eq!(work.day_type, DayType::Workday);
        assert_eq!(work.source, DaySource::Holiday);

        let ignored = classify_day(sat, None, Some(&makeup), false);
        assert_eq!(ignored.source, DaySource::Weekday);
        assert_eq!(ignored.day_type, DayType::Restday);

        let fri = classify_day(date(2026, 12, 4), None, None, true);
        assert_eq!(fri.day_type, DayType::Workday);
        assert_eq!(fri.source, DaySource::Weekday);
    }

    #[test]
    fn parses_holiday_cn_and_timor() {
        let body = r#"{
            "year": 2026,
            "days": [
                {"name": "元旦", "date": "2026-01-01", "isOffDay": true},
                {"name": "元旦调休", "date": "2026-01-04", "isOffDay": false}
            ]
        }"#;
        let rows = parse_holiday_cn(body).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].is_off_day);
        assert!(!rows[1].is_off_day);
        assert_eq!(rows[0].source, "holiday-cn");

        let timor = r#"{
            "code": 0,
            "holiday": {
                "01-01": {"holiday": true, "name": "元旦", "date": "2026-01-01"},
                "01-04": {"holiday": false, "name": "补班", "date": "2026-01-04"}
            }
        }"#;
        let rows = parse_timor(timor, 2026).unwrap();
        assert_eq!(rows[0].date, "2026-01-01");
        assert!(rows[0].is_off_day);
        assert!(!rows.iter().find(|r| r.date == "2026-01-04").unwrap().is_off_day);
        assert_eq!(rows[0].source, "timor");
    }

    #[test]
    fn weekly_refresh_and_failure_backoff() {
        assert!(should_check(10_000, None, None, 0, 7));
        let day = 86_400 * 1000;
        assert!(!should_check(3 * day, Some(0), Some("ok"), 0, 7));
        assert!(should_check(8 * day, Some(0), Some("ok"), 0, 7));
        assert!(!should_check(1800 * 1000, Some(0), Some("failed"), 1, 7));
        assert!(should_check(3700 * 1000, Some(0), Some("failed"), 1, 7));
        assert_eq!(backoff_secs(2), 6 * 3600);
        assert_eq!(backoff_secs(4), 24 * 3600);
        assert_eq!(years_to_fetch(date(2026, 10, 1), true), vec![2026]);
        assert_eq!(years_to_fetch(date(2026, 11, 2), true), vec![2026, 2027]);
    }
}
