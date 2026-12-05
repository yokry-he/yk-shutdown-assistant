use chrono::{Datelike, NaiveDate, NaiveDateTime, Weekday};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction {
    Shutdown,
    Restart,
    Sleep,
    Hibernate,
    Logout,
}

impl PowerAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shutdown => "shutdown",
            Self::Restart => "restart",
            Self::Sleep => "sleep",
            Self::Hibernate => "hibernate",
            Self::Logout => "logout",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "shutdown" => Self::Shutdown,
            "restart" => Self::Restart,
            "sleep" => Self::Sleep,
            "hibernate" => Self::Hibernate,
            "logout" => Self::Logout,
            _ => return None,
        })
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Shutdown => "关机",
            Self::Restart => "重启",
            Self::Sleep => "睡眠",
            Self::Hibernate => "休眠",
            Self::Logout => "注销",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    Countdown,
    Once,
    Daily,
}

impl RuleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Countdown => "countdown",
            Self::Once => "once",
            Self::Daily => "daily",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "countdown" => Self::Countdown,
            "once" => Self::Once,
            "daily" => Self::Daily,
            _ => return None,
        })
    }

    /// 同一分钟内越早的优先级数值越小。
    pub fn tie_rank(self) -> u8 {
        match self {
            Self::Countdown => 0,
            Self::Once => 1,
            Self::Daily => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayType {
    Workday,
    Restday,
}

impl DayType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Workday => "workday",
            Self::Restday => "restday",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "workday" => Self::Workday,
            "restday" => Self::Restday,
            _ => return None,
        })
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Workday => "工作日",
            Self::Restday => "休息日",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaySource {
    Manual,
    Holiday,
    Weekday,
}

impl DaySource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Holiday => "holiday",
            Self::Weekday => "weekday",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Manual => "手动",
            Self::Holiday => "节假日数据",
            Self::Weekday => "周末规则",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayInfo {
    pub date: NaiveDate,
    pub day_type: DayType,
    pub source: DaySource,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolidayNote {
    pub name: String,
    pub is_off_day: bool,
}

pub fn weekday_fallback(date: NaiveDate) -> DayInfo {
    let work = !matches!(date.weekday(), Weekday::Sat | Weekday::Sun);
    DayInfo {
        date,
        day_type: if work { DayType::Workday } else { DayType::Restday },
        source: DaySource::Weekday,
        name: None,
    }
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

pub fn parse_time(s: &str) -> Option<chrono::NaiveTime> {
    chrono::NaiveTime::parse_from_str(s, "%H:%M").ok()
}

pub fn parse_dt(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok()
}
