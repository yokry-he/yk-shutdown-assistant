//! 纯函数调度：不读数据库、不碰系统时钟，方便把跨零点、宽限和优先级测透。

use crate::domain::{DayInfo, DayType, RuleKind};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

#[derive(Debug, Clone)]
pub struct SchedParams {
    pub rollover: NaiveTime,
    pub judge_by_next_day: bool,
    pub missed_grace: Duration,
    pub wake_countdown: Duration,
    pub min_uptime: Duration,
    pub uptime: Duration,
    pub default_warn_offsets: Vec<i64>,
}

#[derive(Debug, Clone)]
pub struct SchedRule {
    pub id: i64,
    pub kind: RuleKind,
    pub name: String,
    pub day_type: Option<DayType>,
    pub time_of_day: Option<NaiveTime>,
    pub target_local: Option<NaiveDateTime>,
    pub action: String,
    pub enabled: bool,
    pub skip_date: Option<NaiveDate>,
    pub status: String,
    pub snoozed_to_local: Option<NaiveDateTime>,
    pub last_fired_on: Option<NaiveDate>,
    pub warn_offsets_sec: Option<Vec<i64>>,
    pub snooze_used: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextPlan {
    pub rule_id: i64,
    pub kind: RuleKind,
    pub name: String,
    pub action: String,
    pub fire_at: NaiveDateTime,
    pub logical_date: Option<NaiveDate>,
    pub warn_offsets_sec: Vec<i64>,
    pub wake_grace: bool,
    pub snooze_used: i32,
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissedTrigger {
    pub rule_id: i64,
    pub kind: RuleKind,
    pub logical_date: Option<NaiveDate>,
    pub planned_at: NaiveDateTime,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleOutput {
    pub next: Option<NextPlan>,
    pub missed: Vec<MissedTrigger>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayPreview {
    pub date: NaiveDate,
    pub day_type: DayType,
    pub fire_at: Option<NaiveDateTime>,
    pub skipped: bool,
    pub enabled: bool,
}

pub fn logical_date(local: NaiveDateTime, rollover: NaiveTime) -> NaiveDate {
    if local.time() < rollover {
        local.date().pred_opt().unwrap_or(local.date())
    } else {
        local.date()
    }
}

pub fn daily_fire_local(evening: NaiveDate, time: NaiveTime, rollover: NaiveTime) -> NaiveDateTime {
    if time < rollover {
        evening.succ_opt().unwrap_or(evening).and_time(time)
    } else {
        evening.and_time(time)
    }
}

fn minute_floor(dt: NaiveDateTime) -> NaiveDateTime {
    dt.with_second(0)
        .unwrap_or(dt)
        .with_nanosecond(0)
        .unwrap_or(dt)
}

fn offsets_of(rule: &SchedRule, params: &SchedParams) -> Vec<i64> {
    let mut v = rule
        .warn_offsets_sec
        .clone()
        .filter(|items| !items.is_empty())
        .unwrap_or_else(|| params.default_warn_offsets.clone());
    v.sort_unstable();
    v.dedup();
    v
}

fn origin_of(rule: &SchedRule) -> String {
    match rule.kind {
        // 倒计时的名字是开始时的时长。延后之后如果还写「1 分钟」，就会和剩余时间对不上。
        RuleKind::Countdown if rule.snooze_used > 0 || rule.snoozed_to_local.is_some() => {
            if rule.name.starts_with("已延后") {
                format!("倒计时 · {}", rule.name)
            } else {
                "倒计时 · 已延后".into()
            }
        }
        RuleKind::Countdown => format!("倒计时 · {}", rule.name),
        RuleKind::Once => format!("一次性 · {}", rule.name),
        RuleKind::Daily => match rule.day_type {
            Some(DayType::Workday) => "工作日规则".into(),
            Some(DayType::Restday) => "休息日规则".into(),
            None => rule.name.clone(),
        },
    }
}

struct Cand {
    plan: NextPlan,
}

pub fn compute_next(
    now: NaiveDateTime,
    rules: &[SchedRule],
    day_of: &dyn Fn(NaiveDate) -> DayInfo,
    params: &SchedParams,
) -> ScheduleOutput {
    let mut missed = Vec::new();
    let mut cands: Vec<Cand> = Vec::new();
    let today = logical_date(now, params.rollover);

    for rule in rules.iter().filter(|r| r.enabled && r.kind == RuleKind::Daily) {
        if rule.time_of_day.is_none() || rule.day_type.is_none() {
            continue;
        }
        // 往回看一个逻辑日，才能在睡过今晚之后仍报一次 missed。
        for offset in -1..8 {
            let evening = today + Duration::days(offset);
            consider_daily(now, evening, rule, day_of, params, &mut cands, &mut missed);
        }
    }

    for rule in rules.iter().filter(|r| r.enabled && r.kind != RuleKind::Daily) {
        if rule.status != "pending" {
            continue;
        }
        let Some(base) = rule.target_local else {
            continue;
        };
        let planned = rule.snoozed_to_local.unwrap_or(base);
        push_instant(now, rule, planned, None, params, &mut cands, &mut missed);
    }

    cands.sort_by(|a, b| {
        minute_floor(a.plan.fire_at)
            .cmp(&minute_floor(b.plan.fire_at))
            .then(a.plan.kind.tie_rank().cmp(&b.plan.kind.tie_rank()))
            .then(a.plan.fire_at.cmp(&b.plan.fire_at))
            .then(a.plan.rule_id.cmp(&b.plan.rule_id))
    });

    ScheduleOutput {
        next: cands.into_iter().next().map(|c| c.plan),
        missed,
    }
}

fn consider_daily(
    now: NaiveDateTime,
    evening: NaiveDate,
    rule: &SchedRule,
    day_of: &dyn Fn(NaiveDate) -> DayInfo,
    params: &SchedParams,
    cands: &mut Vec<Cand>,
    missed: &mut Vec<MissedTrigger>,
) {
    let Some(time) = rule.time_of_day else {
        return;
    };
    let Some(rule_day) = rule.day_type else {
        return;
    };
    let selector_date = if params.judge_by_next_day {
        evening.succ_opt().unwrap_or(evening)
    } else {
        evening
    };
    if day_of(selector_date).day_type != rule_day {
        return;
    }
    if rule.skip_date == Some(evening) || rule.last_fired_on == Some(evening) {
        return;
    }
    let natural = daily_fire_local(evening, time, params.rollover);
    // 延后只改这一次，不改规则。只在延后时刻靠近这次自然触发时采用它。
    let planned = match rule.snoozed_to_local {
        Some(snz) if (snz - natural).num_hours().abs() <= 18 => snz,
        _ => natural,
    };

    if params.min_uptime > Duration::zero() {
        let boot = now - params.uptime;
        let safe_after = boot + params.min_uptime;
        if planned >= boot && planned < safe_after {
            if planned <= now && now.signed_duration_since(planned) <= Duration::hours(18) {
                missed.push(MissedTrigger {
                    rule_id: rule.id,
                    kind: rule.kind,
                    logical_date: Some(evening),
                    planned_at: planned,
                    reason: "开机时间不足，已跳过".into(),
                });
            }
            return;
        }
    }
    push_instant(now, rule, planned, Some(evening), params, cands, missed);
}

fn push_instant(
    now: NaiveDateTime,
    rule: &SchedRule,
    planned: NaiveDateTime,
    logical: Option<NaiveDate>,
    params: &SchedParams,
    cands: &mut Vec<Cand>,
    missed: &mut Vec<MissedTrigger>,
) {
    let (fire_at, wake_grace) = if planned >= now {
        (planned, false)
    } else {
        let late = now.signed_duration_since(planned);
        if late <= params.missed_grace {
            (now + params.wake_countdown, true)
        } else {
            // 只把最近 18 小时里错过的一次告诉用户，更早的不再反复报。
            if late <= Duration::hours(18) {
                missed.push(MissedTrigger {
                    rule_id: rule.id,
                    kind: rule.kind,
                    logical_date: logical,
                    planned_at: planned,
                    reason: "已超过宽限，跳过".into(),
                });
            }
            return;
        }
    };
    cands.push(Cand {
        plan: NextPlan {
            rule_id: rule.id,
            kind: rule.kind,
            name: rule.name.clone(),
            action: rule.action.clone(),
            fire_at,
            logical_date: logical.or_else(|| Some(logical_date(fire_at, params.rollover))),
            warn_offsets_sec: offsets_of(rule, params),
            wake_grace,
            snooze_used: rule.snooze_used,
            origin: origin_of(rule),
        },
    });
}

pub fn preview_evenings(
    start: NaiveDate,
    days: i64,
    rules: &[SchedRule],
    day_of: &dyn Fn(NaiveDate) -> DayInfo,
    params: &SchedParams,
) -> Vec<DayPreview> {
    let mut out = Vec::new();
    for offset in 0..days {
        let date = start + Duration::days(offset);
        let info = day_of(date);
        let selector = if params.judge_by_next_day {
            day_of(date.succ_opt().unwrap_or(date)).day_type
        } else {
            info.day_type
        };
        let rule = rules.iter().find(|r| {
            r.kind == RuleKind::Daily && r.day_type == Some(selector) && r.time_of_day.is_some()
        });
        let (fire_at, skipped, enabled) = if let Some(rule) = rule {
            let time = rule.time_of_day.unwrap();
            let skipped = rule.skip_date == Some(date);
            (
                Some(daily_fire_local(date, time, params.rollover)),
                skipped,
                rule.enabled,
            )
        } else {
            (None, false, false)
        };
        out.push(DayPreview {
            date,
            day_type: info.day_type,
            fire_at,
            skipped,
            enabled,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{weekday_fallback, DaySource, DayType};
    use chrono::Weekday;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }
    fn dt(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }
    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn params() -> SchedParams {
        SchedParams {
            rollover: t(4, 0),
            judge_by_next_day: false,
            missed_grace: Duration::seconds(60),
            wake_countdown: Duration::seconds(30),
            min_uptime: Duration::minutes(3),
            uptime: Duration::hours(5),
            default_warn_offsets: vec![60],
        }
    }
    fn daily(id: i64, day: DayType, hm: (u32, u32)) -> SchedRule {
        SchedRule {
            id,
            kind: RuleKind::Daily,
            name: format!("{} {}", day.label_zh(), format!("{:02}:{:02}", hm.0, hm.1)),
            day_type: Some(day),
            time_of_day: Some(t(hm.0, hm.1)),
            target_local: None,
            action: "shutdown".into(),
            enabled: true,
            skip_date: None,
            status: "pending".into(),
            snoozed_to_local: None,
            last_fired_on: None,
            warn_offsets_sec: None,
            snooze_used: 0,
        }
    }
    fn pair() -> Vec<SchedRule> {
        vec![
            daily(1, DayType::Workday, (23, 0)),
            daily(2, DayType::Restday, (1, 0)),
        ]
    }
    fn plain_day(date: NaiveDate) -> DayInfo {
        weekday_fallback(date)
    }

    #[test]
    fn logical_day_rolls_at_four() {
        assert_eq!(logical_date(dt("2026-12-05 03:59:59"), t(4, 0)), d("2026-12-04"));
        assert_eq!(logical_date(dt("2026-12-05 04:00:00"), t(4, 0)), d("2026-12-05"));
    }

    #[test]
    fn friday_evening_uses_workday_clock() {
        // 2026-12-04 是周五
        assert_eq!(d("2026-12-04").weekday(), Weekday::Fri);
        let out = compute_next(dt("2026-12-04 22:00:00"), &pair(), &plain_day, &params());
        let next = out.next.unwrap();
        assert_eq!(next.fire_at, dt("2026-12-04 23:00:00"));
        assert_eq!(next.origin, "工作日规则");
        assert_eq!(next.kind, RuleKind::Daily);
        assert!(out.missed.is_empty());
    }

    #[test]
    fn saturday_rest_lands_after_midnight() {
        assert_eq!(d("2026-12-05").weekday(), Weekday::Sat);
        let out = compute_next(dt("2026-12-05 10:00:00"), &pair(), &plain_day, &params());
        let next = out.next.unwrap();
        assert_eq!(next.fire_at, dt("2026-12-06 01:00:00"));
        assert_eq!(next.logical_date, Some(d("2026-12-05")));
        assert_eq!(next.origin, "休息日规则");
    }

    #[test]
    fn judge_next_day_lets_friday_use_rest_time() {
        let mut p = params();
        p.judge_by_next_day = true;
        let out = compute_next(dt("2026-12-04 20:00:00"), &pair(), &plain_day, &p);
        let next = out.next.unwrap();
        assert_eq!(next.fire_at, dt("2026-12-05 01:00:00"));
        assert_eq!(next.origin, "休息日规则");
    }

    fn countdown(name: &str, target: &str, snoozed_to: Option<&str>, snooze_used: i32) -> SchedRule {
        SchedRule {
            id: 9,
            kind: RuleKind::Countdown,
            name: name.into(),
            day_type: None,
            time_of_day: None,
            target_local: Some(dt(target)),
            action: "shutdown".into(),
            enabled: true,
            skip_date: None,
            status: "pending".into(),
            snoozed_to_local: snoozed_to.map(dt),
            last_fired_on: None,
            warn_offsets_sec: None,
            snooze_used,
        }
    }

    #[test]
    fn countdown_beats_daily_in_the_same_minute() {
        let mut rules = pair();
        rules.push(SchedRule {
            id: 9,
            kind: RuleKind::Countdown,
            name: "45 秒".into(),
            day_type: None,
            time_of_day: None,
            target_local: Some(dt("2026-12-04 23:00:40")),
            action: "shutdown".into(),
            enabled: true,
            skip_date: None,
            status: "pending".into(),
            snoozed_to_local: None,
            last_fired_on: None,
            warn_offsets_sec: Some(vec![60]),
            snooze_used: 0,
        });
        let out = compute_next(dt("2026-12-04 22:00:00"), &rules, &plain_day, &params());
        assert_eq!(out.next.unwrap().kind, RuleKind::Countdown);
    }

    #[test]
    fn snoozed_countdown_does_not_keep_the_original_minute_label() {
        let rules = vec![countdown("1 分钟", "2026-12-04 23:01:00", Some("2026-12-04 23:10:00"), 1)];
        let next = compute_next(dt("2026-12-04 23:00:13"), &rules, &plain_day, &params()).next.unwrap();
        assert_eq!(next.fire_at, dt("2026-12-04 23:10:00"));
        assert_eq!(next.origin, "倒计时 · 已延后");
    }

    #[test]
    fn snoozed_countdown_label_uses_the_new_length() {
        let rules = vec![countdown("已延后 10 分钟", "2026-12-04 23:01:00", Some("2026-12-04 23:10:00"), 1)];
        let next = compute_next(dt("2026-12-04 23:00:13"), &rules, &plain_day, &params()).next.unwrap();
        assert_eq!(next.origin, "倒计时 · 已延后 10 分钟");
        assert_eq!(next.fire_at, dt("2026-12-04 23:10:00"));
    }

    #[test]
    fn fresh_countdown_keeps_the_requested_length() {
        let rules = vec![countdown("10 分钟", "2026-12-04 23:10:00", None, 0)];
        let next = compute_next(dt("2026-12-04 23:00:13"), &rules, &plain_day, &params()).next.unwrap();
        assert_eq!(next.origin, "倒计时 · 10 分钟");
    }

    #[test]
    fn earlier_minute_still_wins_over_priority() {
        let mut rules = pair();
        rules.push(SchedRule {
            id: 9,
            kind: RuleKind::Countdown,
            name: "稍后".into(),
            day_type: None,
            time_of_day: None,
            target_local: Some(dt("2026-12-04 23:01:00")),
            action: "shutdown".into(),
            enabled: true,
            skip_date: None,
            status: "pending".into(),
            snoozed_to_local: None,
            last_fired_on: None,
            warn_offsets_sec: None,
            snooze_used: 0,
        });
        let out = compute_next(dt("2026-12-04 22:00:00"), &rules, &plain_day, &params());
        let next = out.next.unwrap();
        assert_eq!(next.kind, RuleKind::Daily);
        assert_eq!(next.fire_at, dt("2026-12-04 23:00:00"));
    }

    #[test]
    fn once_ranks_between_countdown_and_daily() {
        let rules = vec![
            daily(1, DayType::Workday, (23, 0)),
            SchedRule {
                id: 3,
                kind: RuleKind::Once,
                name: "一次".into(),
                day_type: None,
                time_of_day: None,
                target_local: Some(dt("2026-12-04 23:00:20")),
                action: "restart".into(),
                enabled: true,
                skip_date: None,
                status: "pending".into(),
                snoozed_to_local: None,
                last_fired_on: None,
                warn_offsets_sec: None,
                snooze_used: 0,
            },
            SchedRule {
                id: 4,
                kind: RuleKind::Countdown,
                name: "倒计时".into(),
                day_type: None,
                time_of_day: None,
                target_local: Some(dt("2026-12-04 23:00:50")),
                action: "shutdown".into(),
                enabled: true,
                skip_date: None,
                status: "pending".into(),
                snoozed_to_local: None,
                last_fired_on: None,
                warn_offsets_sec: None,
                snooze_used: 0,
            },
        ];
        let out = compute_next(dt("2026-12-04 22:00:00"), &rules, &plain_day, &params());
        assert_eq!(out.next.unwrap().kind, RuleKind::Countdown);
    }

    #[test]
    fn far_past_daily_is_missed_and_next_is_tomorrow() {
        let out = compute_next(dt("2026-12-04 23:05:00"), &pair(), &plain_day, &params());
        assert!(out.missed.iter().any(|m| m.rule_id == 1 && m.planned_at == dt("2026-12-04 23:00:00")));
        let next = out.next.unwrap();
        // 周五已过，周六晚上拖到周日 01:00
        assert_eq!(next.fire_at, dt("2026-12-06 01:00:00"));
    }

    #[test]
    fn within_grace_wakes_into_a_short_countdown() {
        let now = dt("2026-12-04 23:00:30");
        let out = compute_next(now, &pair(), &plain_day, &params());
        let next = out.next.unwrap();
        assert!(next.wake_grace);
        assert_eq!(next.fire_at, now + Duration::seconds(30));
        assert!(out.missed.is_empty());
    }

    #[test]
    fn skip_date_and_last_fired_suppress_that_evening() {
        let mut rules = pair();
        rules[0].skip_date = Some(d("2026-12-04"));
        let out = compute_next(dt("2026-12-04 22:00:00"), &rules, &plain_day, &params());
        assert_eq!(out.next.unwrap().fire_at, dt("2026-12-06 01:00:00"));

        let mut rules = pair();
        rules[0].last_fired_on = Some(d("2026-12-04"));
        let out = compute_next(dt("2026-12-04 22:00:00"), &rules, &plain_day, &params());
        assert_ne!(out.next.unwrap().rule_id, 1);
    }

    #[test]
    fn short_uptime_skips_a_daily_that_falls_inside_the_boot_window() {
        let mut p = params();
        p.uptime = Duration::seconds(90);
        let out = compute_next(dt("2026-12-04 23:00:20"), &pair(), &plain_day, &p);
        assert!(out.missed.iter().any(|m| m.reason.contains("开机")));
        assert!(out.next.unwrap().fire_at > dt("2026-12-04 23:10:00"));
    }

    #[test]
    fn manual_rest_day_on_friday_uses_rest_rule() {
        let out = compute_next(
            dt("2026-12-04 22:00:00"),
            &pair(),
            &|date| {
                if date == d("2026-12-04") {
                    DayInfo {
                        date,
                        day_type: DayType::Restday,
                        source: DaySource::Manual,
                        name: Some("公司休息".into()),
                    }
                } else {
                    plain_day(date)
                }
            },
            &params(),
        );
        assert_eq!(out.next.unwrap().fire_at, dt("2026-12-05 01:00:00"));
    }

    #[test]
    fn disabled_rule_is_ignored() {
        let mut rules = pair();
        rules[0].enabled = false;
        let out = compute_next(dt("2026-12-04 22:00:00"), &rules, &plain_day, &params());
        assert_eq!(out.next.unwrap().origin, "休息日规则");
    }
}
