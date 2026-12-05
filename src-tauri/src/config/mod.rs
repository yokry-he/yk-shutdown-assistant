//! AppConfig：默认值、校验、扁平键迁移。
//!
//! `shutdown.dry_run` 的产品默认值是 false。开发构建调用 `default_config(true)`，
//! 首次写入时演习模式为开。

use crate::domain::PowerAction;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountdownAction {
    Inherit,
    Shutdown,
    Restart,
    Sleep,
    Hibernate,
    Logout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PetPos {
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub monitor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShutdownCfg {
    pub action: PowerAction,
    pub warn_offsets_sec: Vec<i64>,
    pub snooze_minutes: i64,
    pub snooze_max_count: i64,
    pub allow_cancel: bool,
    pub cancel_confirm: bool,
    pub lock_last_sec: i64,
    pub force_close_apps: bool,
    pub missed_grace_sec: i64,
    pub wake_countdown_sec: i64,
    pub min_uptime_min: i64,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarningCfg {
    pub system_notification: bool,
    pub popup_enabled: bool,
    pub early_style: String,
    pub popup_position: String,
    pub popup_size: String,
    pub popup_always_on_top: bool,
    pub popup_take_focus: bool,
    pub fullscreen_mask: bool,
    pub mask_opacity: f64,
    pub sound_enabled: bool,
    pub sound_id: String,
    pub sound_volume: i64,
    pub final_tick_sound: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyCfg {
    pub workday_enabled: bool,
    pub workday_time: String,
    pub restday_enabled: bool,
    pub restday_time: String,
    pub judge_by: String,
    pub day_rollover_time: String,
    pub use_holiday_data: bool,
    pub holiday_source: String,
    pub holiday_fallback_source: String,
    pub holiday_check_days: i64,
    pub holiday_check_on_start: bool,
    pub holiday_prefetch_next_year: bool,
    pub holiday_timeout_sec: i64,
    pub holiday_proxy: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountdownCfg {
    pub quick_minutes: Vec<i64>,
    pub default_minutes: i64,
    pub max_minutes: i64,
    pub action: CountdownAction,
    pub remember_last: bool,
    pub show_end_clock: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TodoCfg {
    pub remind_before_min: i64,
    pub snooze_minutes: i64,
    pub snooze_max_count: i64,
    pub notify_style: String,
    pub list_in_warning: bool,
    pub max_in_warning: i64,
    pub missed_on_start: String,
    pub keep_done_days: i64,
    pub default_sort: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PetCfg {
    pub enabled: bool,
    pub skin: String,
    pub scale: f64,
    pub opacity: i64,
    pub always_on_top: bool,
    pub position: Option<PetPos>,
    pub snap_to_edge: bool,
    pub click_through: bool,
    pub single_click: String,
    pub double_click: String,
    pub wander: bool,
    pub wander_interval_sec: i64,
    pub speak: bool,
    pub chatter_level: String,
    pub bubble_seconds: i64,
    pub sound_enabled: bool,
    pub sound_volume: i64,
    pub hide_on_fullscreen: bool,
    pub sleepy_start_min: i64,
    pub fps: i64,
    pub drop_text_to_todo: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TodoOverlayCfg {
    pub enabled: bool,
    pub opacity: i64,
    pub show_completed: bool,
    pub max_items: i64,
    pub font_size: i64,
    pub locked: bool,
    pub hotkey: String,
    pub position: Option<PetPos>,
    pub width: i64,
    pub height: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeneralCfg {
    pub language: String,
    pub theme: String,
    pub accent_color: String,
    pub autostart: bool,
    pub start_minimized: bool,
    pub close_action: String,
    pub tray_show_countdown: bool,
    pub time_format: String,
    pub first_day_of_week: String,
    pub hotkey_cancel: String,
    pub hotkey_main: String,
    pub hotkey_countdown: String,
    pub check_update: bool,
    pub update_channel: String,
    pub log_level: String,
    pub log_keep_days: i64,
    pub onboarding_done: bool,
    pub config_version: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataCfg {
    pub history_keep_days: i64,
    pub auto_backup: bool,
    pub auto_backup_keep: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub shutdown: ShutdownCfg,
    pub warning: WarningCfg,
    pub daily: DailyCfg,
    pub countdown: CountdownCfg,
    pub todo: TodoCfg,
    pub pet: PetCfg,
    pub todo_overlay: TodoOverlayCfg,
    pub general: GeneralCfg,
    pub data: DataCfg,
}

#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: &'static str,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub min_items: Option<usize>,
    pub max_items: Option<usize>,
    pub options: &'static [&'static str],
}

pub fn field_specs() -> &'static [FieldSpec] {
    use std::sync::LazyLock;
    use FieldSpec as F;
    static SPECS: LazyLock<Vec<FieldSpec>> = LazyLock::new(|| specs());
    SPECS.as_slice()
}

fn specs() -> Vec<FieldSpec> {
    use FieldSpec as F;
    fn f(
        key: &'static str,
        group: &'static str,
        label: &'static str,
        help: &'static str,
        kind: &'static str,
        min: Option<f64>,
        max: Option<f64>,
        min_items: Option<usize>,
        max_items: Option<usize>,
        options: &'static [&'static str],
    ) -> FieldSpec {
        F {
            key,
            group,
            label,
            help,
            kind,
            min,
            max,
            min_items,
            max_items,
            options,
        }
    }
    const ACTIONS: &[&str] = &["shutdown", "restart", "sleep", "hibernate", "logout"];
    const CD_ACTIONS: &[&str] = &[
        "inherit", "shutdown", "restart", "sleep", "hibernate", "logout",
    ];
    vec![
        f("shutdown.action", "shutdown", "执行动作", "到点执行的动作；各系统不支持的动作会自动隐藏", "enum", None, None, None, None, ACTIONS),
        f("shutdown.warn_offsets_sec", "shutdown", "提前提醒", "距执行多少秒提醒，可叠加多次", "ints", Some(10.0), Some(1800.0), Some(1), Some(5), &[]),
        f("shutdown.snooze_minutes", "shutdown", "延后时长", "点「延后」一次顺延的分钟数", "int", Some(1.0), Some(120.0), None, None, &[]),
        f("shutdown.snooze_max_count", "shutdown", "最多延后次数", "0 表示禁用延后", "int", Some(0.0), Some(10.0), None, None, &[]),
        f("shutdown.allow_cancel", "shutdown", "允许取消本次", "关闭后弹窗不显示「取消本次」", "bool", None, None, None, None, &[]),
        f("shutdown.cancel_confirm", "shutdown", "取消前确认", "取消前二次确认", "bool", None, None, None, None, &[]),
        f("shutdown.lock_last_sec", "shutdown", "最后不可取消", "执行前最后 N 秒不可取消", "int", Some(0.0), Some(30.0), None, None, &[]),
        f("shutdown.force_close_apps", "shutdown", "强制关闭未响应程序", "Windows 追加 /f，可能丢失未保存的数据", "bool", None, None, None, None, &[]),
        f("shutdown.missed_grace_sec", "shutdown", "错过宽限", "超过该秒数才视为错过并跳过", "int", Some(0.0), Some(600.0), None, None, &[]),
        f("shutdown.wake_countdown_sec", "shutdown", "唤醒后倒计时", "刚过点且仍在宽限内时，再给多少秒", "int", Some(10.0), Some(300.0), None, None, &[]),
        f("shutdown.min_uptime_min", "shutdown", "最短开机时间", "开机不足 N 分钟不执行每日规则", "int", Some(0.0), Some(30.0), None, None, &[]),
        f("shutdown.dry_run", "shutdown", "演习模式", "走完整流程，但不执行电源命令。开发构建默认开启", "bool", None, None, None, None, &[]),
        f("warning.system_notification", "warning", "系统通知", "发送系统通知", "bool", None, None, None, None, &[]),
        f("warning.popup_enabled", "warning", "提醒弹窗", "显示置顶提醒弹窗", "bool", None, None, None, None, &[]),
        f("warning.early_style", "warning", "提前提醒形式", "多次提醒时，非最后一次的形式", "enum", None, None, None, None, &["toast", "popup"]),
        f("warning.popup_position", "warning", "弹窗位置", "多显示器时在鼠标所在屏", "enum", None, None, None, None, &["top_left", "top_right", "bottom_left", "bottom_right", "center"]),
        f("warning.popup_size", "warning", "弹窗大小", "小 320×200 / 中 360×240 / 大 440×300", "enum", None, None, None, None, &["small", "medium", "large"]),
        f("warning.popup_always_on_top", "warning", "弹窗置顶", "提醒弹窗保持在最前", "bool", None, None, None, None, &[]),
        f("warning.popup_take_focus", "warning", "弹窗抢焦点", "弹出时是否抢键盘焦点", "bool", None, None, None, None, &[]),
        f("warning.fullscreen_mask", "warning", "全屏遮罩", "半透明遮罩，防止被忽略", "bool", None, None, None, None, &[]),
        f("warning.mask_opacity", "warning", "遮罩不透明度", "0.3 到 0.9", "float", Some(0.3), Some(0.9), None, None, &[]),
        f("warning.sound_enabled", "warning", "提醒声音", "播放提醒音效", "bool", None, None, None, None, &[]),
        f("warning.sound_id", "warning", "音效", "chime 轻柔提示，warn-1min 最后一分钟；也可以填自定义文件名", "string", None, None, None, None, &[]),
        f("warning.sound_volume", "warning", "提醒音量", "0–100", "int", Some(0.0), Some(100.0), None, None, &[]),
        f("warning.final_tick_sound", "warning", "最后十秒滴答", "最后 10 秒每秒一声", "bool", None, None, None, None, &[]),
        f("daily.workday_enabled", "daily", "工作日规则", "启用工作日定时关机", "bool", None, None, None, None, &[]),
        f("daily.workday_time", "daily", "工作日时间", "工作日关机时间", "time", Some(0.0), Some(1439.0), None, None, &[]),
        f("daily.restday_enabled", "daily", "休息日规则", "启用休息日定时关机", "bool", None, None, None, None, &[]),
        f("daily.restday_time", "daily", "休息日时间", "早于逻辑日分界则视为次日凌晨", "time", Some(0.0), Some(1439.0), None, None, &[]),
        f("daily.judge_by", "daily", "判断依据", "按当天还是次日是否休息来选时间", "enum", None, None, None, None, &["today", "next_day"]),
        f("daily.day_rollover_time", "daily", "逻辑日分界", "此前的时刻仍归属前一天", "time", Some(0.0), Some(360.0), None, None, &[]),
        f("daily.use_holiday_data", "daily", "使用节假日数据", "启用法定节假日与调休", "bool", None, None, None, None, &[]),
        f("daily.holiday_source", "daily", "节假日主源", "http(s) 地址，需包含 {year}", "string", None, None, None, None, &[]),
        f("daily.holiday_fallback_source", "daily", "节假日备用源", "可空；非空时需为 http(s) 且包含 {year}", "string", None, None, None, None, &[]),
        f("daily.holiday_check_days", "daily", "检查间隔", "多少天检查一次更新", "int", Some(1.0), Some(30.0), None, None, &[]),
        f("daily.holiday_check_on_start", "daily", "启动时检查", "启动时检查一次节假日", "bool", None, None, None, None, &[]),
        f("daily.holiday_prefetch_next_year", "daily", "预取次年", "每年 11 月起尝试获取次年数据", "bool", None, None, None, None, &[]),
        f("daily.holiday_timeout_sec", "daily", "请求超时", "节假日请求超时秒数", "int", Some(3.0), Some(60.0), None, None, &[]),
        f("daily.holiday_proxy", "daily", "代理", "空，或 http(s):// / socks5://", "string", None, None, None, None, &[]),
        f("countdown.quick_minutes", "countdown", "快捷时长", "最多 8 个，每个 1–1440 分钟", "ints", Some(1.0), Some(1440.0), Some(1), Some(8), &[]),
        f("countdown.default_minutes", "countdown", "默认自定义时长", "自定义输入框的默认分钟数", "int", Some(1.0), Some(1440.0), None, None, &[]),
        f("countdown.max_minutes", "countdown", "自定义上限", "自定义时长上限（分钟）", "int", Some(60.0), Some(10080.0), None, None, &[]),
        f("countdown.action", "countdown", "倒计时动作", "inherit 表示跟随执行动作", "enum", None, None, None, None, CD_ACTIONS),
        f("countdown.remember_last", "countdown", "记住上次时长", "记住上次自定义时长", "bool", None, None, None, None, &[]),
        f("countdown.show_end_clock", "countdown", "显示结束时刻", "显示「将于 HH:MM 关机」", "bool", None, None, None, None, &[]),
        f("todo.remind_before_min", "todo", "默认提前提醒", "新待办默认提前多少分钟", "int", Some(0.0), Some(1440.0), None, None, &[]),
        f("todo.snooze_minutes", "todo", "稍后提醒时长", "「稍后提醒」每次推迟的分钟数", "int", Some(1.0), Some(240.0), None, None, &[]),
        f("todo.snooze_max_count", "todo", "稍后次数上限", "0 表示不能稍后", "int", Some(0.0), Some(20.0), None, None, &[]),
        f("todo.notify_style", "todo", "待办提醒形式", "系统通知、宠物气泡或两者", "enum", None, None, None, None, &["system", "pet", "both"]),
        f("todo.list_in_warning", "todo", "关机提醒中列出", "关机提醒里显示未完成待办", "bool", None, None, None, None, &[]),
        f("todo.max_in_warning", "todo", "最多列出几条", "关机提醒里最多几条待办", "int", Some(1.0), Some(10.0), None, None, &[]),
        f("todo.missed_on_start", "todo", "错过的待办", "启动时汇总为一条，或忽略", "enum", None, None, None, None, &["digest", "ignore"]),
        f("todo.keep_done_days", "todo", "已完成保留天数", "0 表示永久保留", "int", Some(0.0), Some(365.0), None, None, &[]),
        f("todo.default_sort", "todo", "默认排序", "截止时间、创建时间或手动", "enum", None, None, None, None, &["due", "created", "manual"]),
        f("todo_overlay.enabled", "todo_overlay", "显示待办浮层", "开关桌面上的今日待办卡片，立即显示或隐藏", "bool", None, None, None, None, &[]),
        f("todo_overlay.opacity", "todo_overlay", "不透明度", "卡片的不透明度百分比", "int", Some(20.0), Some(100.0), None, None, &[]),
        f("todo_overlay.show_completed", "todo_overlay", "显示今天已完成", "除了未完成，也列出今天完成的待办", "bool", None, None, None, None, &[]),
        f("todo_overlay.max_items", "todo_overlay", "最多条数", "卡片里最多显示几条", "int", Some(1.0), Some(20.0), None, None, &[]),
        f("todo_overlay.font_size", "todo_overlay", "字号", "卡片正文字号", "int", Some(12.0), Some(28.0), None, None, &[]),
        f("todo_overlay.locked", "todo_overlay", "锁定位置", "锁定后不能拖动，点击会穿透到后面的窗口", "bool", None, None, None, None, &[]),
        f("todo_overlay.hotkey", "todo_overlay", "显示快捷键", "全局开关待办浮层，空则禁用", "string", None, None, None, None, &[]),
        f("todo_overlay.position", "todo_overlay", "位置", "空表示主屏左上角，避免和右下角的桌宠重叠", "position", None, None, None, None, &[]),
        f("todo_overlay.width", "todo_overlay", "宽度", "卡片宽度（逻辑像素）", "int", Some(220.0), Some(800.0), None, None, &[]),
        f("todo_overlay.height", "todo_overlay", "高度", "卡片高度（逻辑像素）", "int", Some(160.0), Some(900.0), None, None, &[]),
        f("pet.enabled", "pet", "启用桌宠", "总开关；无法合成窗口时会自动关闭", "bool", None, None, None, None, &[]),
        f("pet.skin", "pet", "角色", "晚晚、小狐狸、小企鹅、困困云，或数据目录里的皮肤包 id", "string", None, None, None, None, &[]),
        f("pet.scale", "pet", "大小", "0.5–2.0，步长 0.1", "float", Some(0.5), Some(2.0), None, None, &[]),
        f("pet.opacity", "pet", "不透明度", "百分比", "int", Some(30.0), Some(100.0), None, None, &[]),
        f("pet.always_on_top", "pet", "桌宠置顶", "保持在其他窗口之上", "bool", None, None, None, None, &[]),
        f("pet.position", "pet", "位置", "空表示主屏右下角", "position", None, None, None, None, &[]),
        f("pet.snap_to_edge", "pet", "贴边吸附", "靠近屏幕边缘时自动吸附", "bool", None, None, None, None, &[]),
        f("pet.click_through", "pet", "点击穿透", "透明区域把点击交给后面的窗口", "bool", None, None, None, None, &[]),
        f("pet.single_click", "pet", "单击", "单击宠物时的行为", "enum", None, None, None, None, &["radial", "main", "none"]),
        f("pet.double_click", "pet", "双击", "双击宠物时的行为", "enum", None, None, None, None, &["main", "radial", "none"]),
        f("pet.wander", "pet", "溜达", "是否偶尔沿屏幕底边走动", "bool", None, None, None, None, &[]),
        f("pet.wander_interval_sec", "pet", "溜达间隔", "平均多少秒溜达一次", "int", Some(10.0), Some(300.0), None, None, &[]),
        f("pet.speak", "pet", "自言自语", "关闭后仍保留必要的提醒气泡", "bool", None, None, None, None, &[]),
        f("pet.chatter_level", "pet", "话痨程度", "待机自言自语的频率", "enum", None, None, None, None, &["quiet", "normal", "lively"]),
        f("pet.bubble_seconds", "pet", "气泡停留", "普通气泡停留秒数；带按钮的不自动消失", "int", Some(2.0), Some(30.0), None, None, &[]),
        f("pet.sound_enabled", "pet", "宠物音效", "点击、落地等音效", "bool", None, None, None, None, &[]),
        f("pet.sound_volume", "pet", "宠物音量", "0–100", "int", Some(0.0), Some(100.0), None, None, &[]),
        f("pet.hide_on_fullscreen", "pet", "全屏时隐藏", "检测到全屏应用时藏起来", "bool", None, None, None, None, &[]),
        f("pet.sleepy_start_min", "pet", "开始犯困", "距关机多少分钟开始犯困", "int", Some(5.0), Some(180.0), None, None, &[]),
        f("pet.fps", "pet", "动画帧率", "上限，越低越省电", "int", Some(6.0), Some(30.0), None, None, &[]),
        f("pet.drop_text_to_todo", "pet", "拖文字成待办", "把文字拖到宠物上创建待办（预留）", "bool", None, None, None, None, &[]),
        f("general.language", "general", "语言", "界面语言", "enum", None, None, None, None, &["system", "zh-CN", "en-US"]),
        f("general.theme", "general", "主题", "浅色、深色或跟随系统", "enum", None, None, None, None, &["system", "light", "dark"]),
        f("general.accent_color", "general", "主题色", "#RRGGBB", "color", None, None, None, None, &[]),
        f("general.autostart", "general", "开机自启", "登录后自动启动", "bool", None, None, None, None, &[]),
        f("general.start_minimized", "general", "自启时最小化", "自启时只留在托盘", "bool", None, None, None, None, &[]),
        f("general.close_action", "general", "关闭按钮", "最小化到托盘、退出或询问", "enum", None, None, None, None, &["minimize", "quit", "ask"]),
        f("general.tray_show_countdown", "general", "托盘显示剩余时间", "悬浮提示里显示下一次关机", "bool", None, None, None, None, &[]),
        f("general.time_format", "general", "时间格式", "24 小时或 12 小时", "enum", None, None, None, None, &["24h", "12h"]),
        f("general.first_day_of_week", "general", "一周开始", "日历从周几开始", "enum", None, None, None, None, &["mon", "sun"]),
        f("general.hotkey_cancel", "general", "取消快捷键", "全局取消本次关机，空则禁用", "string", None, None, None, None, &[]),
        f("general.hotkey_main", "general", "主窗口快捷键", "显示或隐藏主窗口", "string", None, None, None, None, &[]),
        f("general.hotkey_countdown", "general", "倒计时快捷键", "以默认时长开始倒计时", "string", None, None, None, None, &[]),
        f("general.check_update", "general", "检查更新", "自动检查更新（发布通道预留）", "bool", None, None, None, None, &[]),
        f("general.update_channel", "general", "更新通道", "stable 或 beta", "enum", None, None, None, None, &["stable", "beta"]),
        f("general.log_level", "general", "日志级别", "error / warn / info / debug", "enum", None, None, None, None, &["error", "warn", "info", "debug"]),
        f("general.log_keep_days", "general", "日志保留天数", "1–90", "int", Some(1.0), Some(90.0), None, None, &[]),
        f("general.onboarding_done", "general", "已完成引导", "内部：首次引导是否完成", "bool", None, None, None, None, &[]),
        f("general.config_version", "general", "配置版本", "内部：用于迁移", "int", Some(1.0), Some(99.0), None, None, &[]),
        f("data.history_keep_days", "data", "历史保留天数", "关机记录保留多久", "int", Some(7.0), Some(3650.0), None, None, &[]),
        f("data.auto_backup", "data", "自动备份", "每周备份配置与数据库", "bool", None, None, None, None, &[]),
        f("data.auto_backup_keep", "data", "备份份数", "保留几份自动备份", "int", Some(1.0), Some(30.0), None, None, &[]),
    ]
}

pub fn group_label(group: &str) -> &'static str {
    match group {
        "shutdown" => "关机行为",
        "warning" => "提醒样式",
        "daily" => "每日定时",
        "countdown" => "倒计时",
        "todo" => "待办",
        "pet" => "桌宠",
        "todo_overlay" => "待办浮层",
        "general" => "通用",
        "data" => "数据",
        _ => "其他",
    }
}

impl Default for ShutdownCfg {
    fn default() -> Self {
        Self {
            action: PowerAction::Shutdown,
            warn_offsets_sec: vec![60],
            snooze_minutes: 10,
            snooze_max_count: 3,
            allow_cancel: true,
            cancel_confirm: false,
            lock_last_sec: 0,
            force_close_apps: false,
            missed_grace_sec: 60,
            wake_countdown_sec: 30,
            min_uptime_min: 3,
            dry_run: false,
        }
    }
}

impl Default for WarningCfg {
    fn default() -> Self {
        Self {
            system_notification: true,
            popup_enabled: true,
            early_style: "toast".into(),
            popup_position: "bottom_right".into(),
            popup_size: "medium".into(),
            popup_always_on_top: true,
            popup_take_focus: false,
            fullscreen_mask: false,
            mask_opacity: 0.6,
            sound_enabled: true,
            sound_id: "chime".into(),
            sound_volume: 60,
            final_tick_sound: true,
        }
    }
}

impl Default for DailyCfg {
    fn default() -> Self {
        Self {
            workday_enabled: true,
            workday_time: "23:00".into(),
            restday_enabled: true,
            restday_time: "01:00".into(),
            judge_by: "today".into(),
            day_rollover_time: "04:00".into(),
            use_holiday_data: true,
            holiday_source: "https://cdn.jsdelivr.net/gh/NateScarlet/holiday-cn@master/{year}.json".into(),
            holiday_fallback_source: "https://timor.tech/api/holiday/year/{year}".into(),
            holiday_check_days: 7,
            holiday_check_on_start: true,
            holiday_prefetch_next_year: true,
            holiday_timeout_sec: 10,
            holiday_proxy: String::new(),
            }
    }
}

impl Default for CountdownCfg {
    fn default() -> Self {
        Self {
            quick_minutes: vec![15, 30, 60, 120],
            default_minutes: 60,
            max_minutes: 1440,
            action: CountdownAction::Inherit,
            remember_last: true,
            show_end_clock: true,
        }
    }
}

impl Default for TodoCfg {
    fn default() -> Self {
        Self {
            remind_before_min: 0,
            snooze_minutes: 10,
            snooze_max_count: 5,
            notify_style: "both".into(),
            list_in_warning: true,
            max_in_warning: 5,
            missed_on_start: "digest".into(),
            keep_done_days: 30,
            default_sort: "due".into(),
        }
    }
}

impl Default for PetCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            skin: "kitten".into(),
            scale: 1.0,
            opacity: 100,
            always_on_top: true,
            position: None,
            snap_to_edge: true,
            click_through: true,
            single_click: "radial".into(),
            double_click: "main".into(),
            wander: true,
            wander_interval_sec: 45,
            speak: true,
            chatter_level: "normal".into(),
            bubble_seconds: 6,
            sound_enabled: true,
            sound_volume: 40,
            hide_on_fullscreen: true,
            sleepy_start_min: 30,
            fps: 12,
            drop_text_to_todo: true,
        }
    }
}

impl Default for TodoOverlayCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            opacity: 82,
            show_completed: false,
            max_items: 8,
            font_size: 14,
            locked: false,
            hotkey: "CommandOrControl+Alt+T".into(),
            position: None,
            width: 320,
            height: 300,
        }
    }
}

impl Default for GeneralCfg {
    fn default() -> Self {
        Self {
            language: "system".into(),
            theme: "system".into(),
            accent_color: "#4F5BD5".into(),
            autostart: false,
            start_minimized: true,
            close_action: "minimize".into(),
            tray_show_countdown: true,
            time_format: "24h".into(),
            first_day_of_week: "mon".into(),
            hotkey_cancel: "CommandOrControl+Alt+Shift+X".into(),
            hotkey_main: "CommandOrControl+Alt+G".into(),
            hotkey_countdown: String::new(),
            check_update: true,
            update_channel: "stable".into(),
            log_level: "info".into(),
            log_keep_days: 7,
            onboarding_done: false,
            config_version: 1,
        }
    }
}

impl Default for DataCfg {
    fn default() -> Self {
        Self {
            history_keep_days: 90,
            auto_backup: false,
            auto_backup_keep: 5,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        default_config(false)
    }
}

pub fn default_config(dev: bool) -> AppConfig {
    let mut cfg = AppConfig {
        shutdown: ShutdownCfg::default(),
        warning: WarningCfg::default(),
        daily: DailyCfg::default(),
        countdown: CountdownCfg::default(),
        todo: TodoCfg::default(),
        pet: PetCfg::default(),
        todo_overlay: TodoOverlayCfg::default(),
        general: GeneralCfg::default(),
        data: DataCfg::default(),
    };
    if dev {
        cfg.shutdown.dry_run = true;
    }
    cfg
}

pub fn is_dev_build() -> bool {
    cfg!(debug_assertions)
}

pub fn flatten(cfg: &AppConfig) -> Map<String, Value> {
    let value = serde_json::to_value(cfg).expect("config serializes");
    let mut out = Map::new();
    let Value::Object(groups) = value else {
        return out;
    };
    for (group, inner) in groups {
        let Value::Object(fields) = inner else {
            continue;
        };
        for (field, v) in fields {
            out.insert(format!("{group}.{field}"), v);
        }
    }
    out
}

fn as_i64_loose(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        return Some(n);
    }
    if let Some(n) = v.as_u64() {
        return i64::try_from(n).ok();
    }
    if let Some(f) = v.as_f64() {
        if f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
            return Some(f as i64);
        }
    }
    None
}

fn as_f64_loose(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_i64().map(|n| n as f64))
}

fn parse_hhmm_minutes(s: &str) -> Option<i32> {
    if s.len() != 5 {
        return None;
    }
    let (h, m) = s.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let h: i32 = h.parse().ok()?;
    let m: i32 = m.parse().ok()?;
    if (0..24).contains(&h) && (0..60).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}

fn valid_http_year_url(s: &str) -> bool {
    (s.starts_with("https://") || s.starts_with("http://")) && s.contains("{year}")
}

pub fn validate_value(spec: &FieldSpec, v: &Value) -> Result<(), String> {
    let bad = |msg: String| Err(format!("{}：{msg}", spec.label));
    match spec.kind {
        "bool" => {
            if v.as_bool().is_some() {
                Ok(())
            } else {
                bad("需要布尔值".into())
            }
        }
        "int" => {
            let n = as_i64_loose(v).ok_or_else(|| format!("{}：需要整数", spec.label))?;
            if let Some(min) = spec.min {
                if (n as f64) < min {
                    return bad(format!("不能小于 {min}"));
                }
            }
            if let Some(max) = spec.max {
                if (n as f64) > max {
                    return bad(format!("不能大于 {max}"));
                }
            }
            Ok(())
        }
        "float" => {
            let n = as_f64_loose(v).ok_or_else(|| format!("{}：需要数字", spec.label))?;
            if let Some(min) = spec.min {
                if n < min {
                    return bad(format!("不能小于 {min}"));
                }
            }
            if let Some(max) = spec.max {
                if n > max {
                    return bad(format!("不能大于 {max}"));
                }
            }
            Ok(())
        }
        "enum" => {
            let s = v.as_str().ok_or_else(|| format!("{}：需要字符串", spec.label))?;
            if spec.options.contains(&s) {
                Ok(())
            } else {
                bad(format!("可选值为 {}", spec.options.join(" / ")))
            }
        }
        "ints" => {
            let arr = v.as_array().ok_or_else(|| format!("{}：需要数组", spec.label))?;
            if let Some(min) = spec.min_items {
                if arr.len() < min {
                    return bad(format!("至少 {min} 项"));
                }
            }
            if let Some(max) = spec.max_items {
                if arr.len() > max {
                    return bad(format!("最多 {max} 项"));
                }
            }
            for item in arr {
                let n = as_i64_loose(item).ok_or_else(|| format!("{}：每一项都要是整数", spec.label))?;
                if let Some(min) = spec.min {
                    if (n as f64) < min {
                        return bad(format!("每一项不能小于 {min}"));
                    }
                }
                if let Some(max) = spec.max {
                    if (n as f64) > max {
                        return bad(format!("每一项不能大于 {max}"));
                    }
                }
            }
            Ok(())
        }
        "time" => {
            let s = v.as_str().ok_or_else(|| format!("{}：需要 HH:MM", spec.label))?;
            let mins = parse_hhmm_minutes(s).ok_or_else(|| format!("{}：时间格式为 HH:MM", spec.label))?;
            if let Some(min) = spec.min {
                if (mins as f64) < min {
                    return bad("早于允许范围".into());
                }
            }
            if let Some(max) = spec.max {
                if (mins as f64) > max {
                    return bad("晚于允许范围".into());
                }
            }
            Ok(())
        }
        "string" => {
            let s = v.as_str().ok_or_else(|| format!("{}：需要字符串", spec.label))?;
            match spec.key {
                "daily.holiday_source" => {
                    if valid_http_year_url(s) {
                        Ok(())
                    } else {
                        bad("需要包含 {year} 的 http(s) 地址".into())
                    }
                }
                "daily.holiday_fallback_source" => {
                    if s.is_empty() || valid_http_year_url(s) {
                        Ok(())
                    } else {
                        bad("留空，或填写包含 {year} 的 http(s) 地址".into())
                    }
                }
                "daily.holiday_proxy" => {
                    if s.is_empty()
                        || s.starts_with("http://")
                        || s.starts_with("https://")
                        || s.starts_with("socks5://")
                    {
                        Ok(())
                    } else {
                        bad("留空，或使用 http(s):// / socks5://".into())
                    }
                }
                "general.hotkey_cancel" | "general.hotkey_main" | "general.hotkey_countdown" | "todo_overlay.hotkey" => {
                    if s.is_empty() || s.contains('+') {
                        Ok(())
                    } else {
                        bad("留空表示禁用，或使用带 + 的加速键".into())
                    }
                }
                "pet.skin" | "warning.sound_id" => {
                    if s.trim().is_empty() {
                        bad("不能为空".into())
                    } else {
                        Ok(())
                    }
                }
                _ => Ok(()),
            }
        }
        "color" => {
            let s = v.as_str().ok_or_else(|| format!("{}：需要 #RRGGBB", spec.label))?;
            let bytes = s.as_bytes();
            if bytes.len() == 7
                && bytes[0] == b'#'
                && bytes[1..].iter().all(|c| c.is_ascii_hexdigit())
            {
                Ok(())
            } else {
                bad("格式为 #RRGGBB".into())
            }
        }
        "position" => match v {
            Value::Null => Ok(()),
            Value::Object(map) => {
                let x = map.get("x").and_then(as_i64_loose);
                let y = map.get("y").and_then(as_i64_loose);
                if x.is_some() && y.is_some() {
                    Ok(())
                } else {
                    bad("需要 {x, y, monitor?}".into())
                }
            }
            _ => bad("需要 null 或坐标对象".into()),
        },
        other => bad(format!("未知类型 {other}")),
    }
}

pub fn spec_by_key(key: &str) -> Option<&'static FieldSpec> {
    field_specs().iter().find(|s| s.key == key)
}

pub fn validate_key(key: &str, value: &Value) -> Result<(), String> {
    let spec = spec_by_key(key).ok_or_else(|| format!("未知配置项 {key}"))?;
    validate_value(spec, value)
}

/// 用已保存的扁平键覆盖默认值。缺键补默认，非法值在加载时回退到默认，避免启动失败。
pub fn load_config(stored: &Map<String, Value>, dev: bool) -> AppConfig {
    let defaults = default_config(dev);
    let mut value = serde_json::to_value(&defaults).expect("defaults");
    if let Value::Object(root) = &mut value {
        for spec in field_specs() {
            let Some(raw) = stored.get(spec.key) else {
                continue;
            };
            if validate_value(spec, raw).is_err() {
                continue;
            }
            let Some((group, field)) = spec.key.split_once('.') else {
                continue;
            };
            if let Some(Value::Object(obj)) = root.get_mut(group) {
                obj.insert(field.to_string(), raw.clone());
            }
        }
    }
    let mut cfg: AppConfig = serde_json::from_value(value).unwrap_or(defaults);
    if cfg.general.config_version < 1 {
        cfg.general.config_version = 1;
    }
    cfg
}

pub fn reset_group(cfg: &mut AppConfig, group: &str, dev: bool) {
    let defaults = default_config(dev);
    match group {
        "shutdown" => cfg.shutdown = defaults.shutdown,
        "warning" => cfg.warning = defaults.warning,
        "daily" => cfg.daily = defaults.daily,
        "countdown" => cfg.countdown = defaults.countdown,
        "todo" => cfg.todo = defaults.todo,
        "pet" => cfg.pet = defaults.pet,
        "todo_overlay" => cfg.todo_overlay = defaults.todo_overlay,
        "general" => cfg.general = defaults.general,
        "data" => cfg.data = defaults.data,
        "all" => *cfg = defaults,
        _ => {}
    }
}

pub fn apply_values(cfg: &mut AppConfig, values: &Map<String, Value>) -> Result<(), String> {
    for (key, value) in values {
        validate_key(key, value)?;
    }
    let mut flat = flatten(cfg);
    for (key, value) in values {
        flat.insert(key.clone(), value.clone());
    }
    *cfg = load_config(&flat, false);
    // load_config(false) 会把「未出现的 dry_run」当成正式版默认。
    // 这里 flat 已经包含当前全部键，所以 dry_run 会被原样保留。
    Ok(())
}

pub fn resolved_action(cfg: &AppConfig, countdown: bool) -> PowerAction {
    if countdown {
        match cfg.countdown.action {
            CountdownAction::Inherit => cfg.shutdown.action,
            CountdownAction::Shutdown => PowerAction::Shutdown,
            CountdownAction::Restart => PowerAction::Restart,
            CountdownAction::Sleep => PowerAction::Sleep,
            CountdownAction::Hibernate => PowerAction::Hibernate,
            CountdownAction::Logout => PowerAction::Logout,
        }
    } else {
        cfg.shutdown.action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const REQUIRED: &[&str] = &[
        "shutdown.action",
        "shutdown.warn_offsets_sec",
        "shutdown.snooze_minutes",
        "shutdown.snooze_max_count",
        "shutdown.allow_cancel",
        "shutdown.cancel_confirm",
        "shutdown.lock_last_sec",
        "shutdown.force_close_apps",
        "shutdown.missed_grace_sec",
        "shutdown.wake_countdown_sec",
        "shutdown.min_uptime_min",
        "shutdown.dry_run",
        "warning.system_notification",
        "warning.popup_enabled",
        "warning.early_style",
        "warning.popup_position",
        "warning.popup_size",
        "warning.popup_always_on_top",
        "warning.popup_take_focus",
        "warning.fullscreen_mask",
        "warning.mask_opacity",
        "warning.sound_enabled",
        "warning.sound_id",
        "warning.sound_volume",
        "warning.final_tick_sound",
        "daily.workday_enabled",
        "daily.workday_time",
        "daily.restday_enabled",
        "daily.restday_time",
        "daily.judge_by",
        "daily.day_rollover_time",
        "daily.use_holiday_data",
        "daily.holiday_source",
        "daily.holiday_fallback_source",
        "daily.holiday_check_days",
        "daily.holiday_check_on_start",
        "daily.holiday_prefetch_next_year",
        "daily.holiday_timeout_sec",
        "daily.holiday_proxy",
        "countdown.quick_minutes",
        "countdown.default_minutes",
        "countdown.max_minutes",
        "countdown.action",
        "countdown.remember_last",
        "countdown.show_end_clock",
        "todo.remind_before_min",
        "todo.snooze_minutes",
        "todo.snooze_max_count",
        "todo.notify_style",
        "todo.list_in_warning",
        "todo.max_in_warning",
        "todo.missed_on_start",
        "todo.keep_done_days",
        "todo.default_sort",
        "pet.enabled",
        "pet.skin",
        "pet.scale",
        "pet.opacity",
        "pet.always_on_top",
        "pet.position",
        "pet.snap_to_edge",
        "pet.click_through",
        "pet.single_click",
        "pet.double_click",
        "pet.wander",
        "pet.wander_interval_sec",
        "pet.speak",
        "pet.chatter_level",
        "pet.bubble_seconds",
        "pet.sound_enabled",
        "pet.sound_volume",
        "pet.hide_on_fullscreen",
        "pet.sleepy_start_min",
        "pet.fps",
        "pet.drop_text_to_todo",
        "todo_overlay.enabled",
        "todo_overlay.opacity",
        "todo_overlay.show_completed",
        "todo_overlay.max_items",
        "todo_overlay.font_size",
        "todo_overlay.locked",
        "todo_overlay.hotkey",
        "todo_overlay.position",
        "todo_overlay.width",
        "todo_overlay.height",
        "general.language",
        "general.theme",
        "general.accent_color",
        "general.autostart",
        "general.start_minimized",
        "general.close_action",
        "general.tray_show_countdown",
        "general.time_format",
        "general.first_day_of_week",
        "general.hotkey_cancel",
        "general.hotkey_main",
        "general.hotkey_countdown",
        "general.check_update",
        "general.update_channel",
        "general.log_level",
        "general.log_keep_days",
        "general.onboarding_done",
        "general.config_version",
        "data.history_keep_days",
        "data.auto_backup",
        "data.auto_backup_keep",
    ];

    #[test]
    fn dev_build_defaults_dry_run_on() {
        assert!(default_config(true).shutdown.dry_run);
        assert!(!default_config(false).shutdown.dry_run);
        assert_eq!(default_config(false).shutdown.action, PowerAction::Shutdown);
        assert_eq!(default_config(false).shutdown.warn_offsets_sec, vec![60]);
        assert_eq!(default_config(false).daily.day_rollover_time, "04:00");
        assert_eq!(default_config(false).general.config_version, 1);
    }

    #[test]
    fn schema_covers_every_documented_key() {
        let flat = flatten(&default_config(false));
        let mut spec_keys: Vec<_> = field_specs().iter().map(|s| s.key).collect();
        spec_keys.sort_unstable();
        let mut flat_keys: Vec<_> = flat.keys().map(|s| s.as_str()).collect();
        flat_keys.sort_unstable();
        assert_eq!(spec_keys, flat_keys, "结构体字段和设置项不一致");
        for key in REQUIRED {
            assert!(flat.contains_key(*key), "缺少默认键 {key}");
            assert!(spec_by_key(key).is_some(), "缺少设置项 {key}");
        }
        assert_eq!(spec_keys.len(), REQUIRED.len());
    }

    #[test]
    fn migration_fills_missing_and_keeps_valid_values() {
        let mut stored = Map::new();
        stored.insert("shutdown.snooze_minutes".into(), json!(25));
        stored.insert("daily.workday_time".into(), json!("22:30"));
        let cfg = load_config(&stored, false);
        assert_eq!(cfg.shutdown.snooze_minutes, 25);
        assert_eq!(cfg.daily.workday_time, "22:30");
        assert_eq!(cfg.shutdown.action, PowerAction::Shutdown);
        assert_eq!(cfg.shutdown.warn_offsets_sec, vec![60]);
        assert!(!cfg.shutdown.dry_run);
        assert_eq!(cfg.pet.skin, "kitten");
        assert_eq!(cfg.general.config_version, 1);
    }

    #[test]
    fn migration_drops_invalid_values_back_to_default() {
        let mut stored = Map::new();
        stored.insert("shutdown.snooze_minutes".into(), json!(9999));
        stored.insert("shutdown.action".into(), json!("explode"));
        stored.insert("general.accent_color".into(), json!("blue"));
        let cfg = load_config(&stored, false);
        assert_eq!(cfg.shutdown.snooze_minutes, 10);
        assert_eq!(cfg.shutdown.action, PowerAction::Shutdown);
        assert_eq!(cfg.general.accent_color, "#4F5BD5");
    }

    #[test]
    fn dev_migration_defaults_dry_run_when_key_absent() {
        let cfg = load_config(&Map::new(), true);
        assert!(cfg.shutdown.dry_run);
        let mut stored = Map::new();
        stored.insert("shutdown.dry_run".into(), json!(false));
        let cfg = load_config(&stored, true);
        assert!(!cfg.shutdown.dry_run);
    }

    #[test]
    fn validate_rejects_out_of_range() {
        assert!(validate_key("shutdown.snooze_minutes", &json!(9999)).is_err());
        assert!(validate_key("shutdown.snooze_minutes", &json!(0)).is_err());
        assert!(validate_key("shutdown.snooze_minutes", &json!(10)).is_ok());
        assert!(validate_key("shutdown.warn_offsets_sec", &json!([5])).is_err());
        assert!(validate_key("shutdown.warn_offsets_sec", &json!([600, 60])).is_ok());
        assert!(validate_key("daily.day_rollover_time", &json!("07:00")).is_err());
        assert!(validate_key("daily.day_rollover_time", &json!("04:00")).is_ok());
        assert!(validate_key("nope.nope", &json!(1)).is_err());
    }

    #[test]
    fn reset_group_restores_only_that_group() {
        let mut cfg = default_config(false);
        cfg.shutdown.snooze_minutes = 25;
        cfg.pet.scale = 1.5;
        reset_group(&mut cfg, "shutdown", true);
        assert_eq!(cfg.shutdown.snooze_minutes, 10);
        assert!(cfg.shutdown.dry_run);
        assert_eq!(cfg.pet.scale, 1.5);
    }

    #[test]
    fn round_trip_preserves_position_and_lists() {
        let mut cfg = default_config(false);
        cfg.pet.position = Some(PetPos {
            x: 12,
            y: 34,
            monitor: Some("eDP-1".into()),
        });
        cfg.countdown.quick_minutes = vec![5, 10];
        let loaded = load_config(&flatten(&cfg), false);
        assert_eq!(loaded, cfg);
    }
}
