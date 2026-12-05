use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveTime, Offset, TimeZone};

pub fn clock_jumped(wall: Duration, mono: Duration) -> bool {
    (wall - mono).num_milliseconds().abs() > 5_000
}

/// 夏令时缺口顺延到下一分钟；重叠的本地时间取第一次。
pub fn resolve_local<Tz: TimeZone>(tz: &Tz, date: NaiveDate, time: NaiveTime) -> DateTime<Tz> {
    let mut cursor = date.and_time(time);
    for _ in 0..180 {
        match tz.from_local_datetime(&cursor) {
            LocalResult::Single(dt) => return dt,
            LocalResult::Ambiguous(earliest, _) => return earliest,
            LocalResult::None => {
                cursor += Duration::minutes(1);
            }
        }
    }
    tz.from_utc_datetime(&date.and_time(time).and_utc().naive_utc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime, Timelike};
    use chrono_tz::America::New_York;

    #[test]
    fn detects_wall_clock_jumps() {
        assert!(!clock_jumped(Duration::seconds(2), Duration::seconds(2)));
        assert!(clock_jumped(Duration::seconds(30), Duration::seconds(2)));
        assert!(clock_jumped(Duration::seconds(-20), Duration::seconds(2)));
    }

    #[test]
    fn dst_gap_moves_forward_and_overlap_keeps_the_first() {
        // 2026-03-08 美国夏令时开始，02:30 不存在。
        let gap = resolve_local(
            &New_York,
            NaiveDate::from_ymd_opt(2026, 3, 8).unwrap(),
            NaiveTime::from_hms_opt(2, 30, 0).unwrap(),
        );
        assert_eq!(gap.hour(), 3);
        assert_eq!(gap.minute(), 0);

        // 2026-11-01 01:30 出现两次，取第一次（仍是 EDT，UTC-4）。
        let overlap = resolve_local(
            &New_York,
            NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            NaiveTime::from_hms_opt(1, 30, 0).unwrap(),
        );
        assert_eq!(overlap.hour(), 1);
        assert_eq!(overlap.minute(), 30);
        assert_eq!(overlap.offset().fix().local_minus_utc(), -4 * 3600);
    }
}
