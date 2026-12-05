//! 各系统电源命令。真正执行前先看 dry_run；测试只检查命令行，不调用关机。

use crate::domain::PowerAction;
use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOs {
    Windows,
    Macos,
    Linux,
}

impl HostOs {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Macos
        } else {
            Self::Linux
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cmd {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PowerReport {
    pub result: String,
    pub detail: String,
    pub command: String,
}

pub fn supported_actions(os: HostOs) -> Vec<PowerAction> {
    match os {
        HostOs::Macos => vec![
            PowerAction::Shutdown,
            PowerAction::Restart,
            PowerAction::Sleep,
            PowerAction::Logout,
        ],
        _ => vec![
            PowerAction::Shutdown,
            PowerAction::Restart,
            PowerAction::Sleep,
            PowerAction::Hibernate,
            PowerAction::Logout,
        ],
    }
}

pub fn command_chain(
    os: HostOs,
    action: PowerAction,
    force: bool,
    session_id: Option<&str>,
) -> Result<Vec<Cmd>, String> {
    if !supported_actions(os).contains(&action) {
        return Err(format!(
            "当前系统不支持{}",
            action.label_zh()
        ));
    }
    let cmd = |program: &str, args: &[&str]| Cmd {
        program: program.to_string(),
        args: args.iter().map(|s| (*s).to_string()).collect(),
    };
    Ok(match (os, action) {
        (HostOs::Windows, PowerAction::Shutdown) => {
            let mut args = vec!["/s", "/t", "0"];
            if force {
                args.push("/f");
            }
            vec![cmd("shutdown", &args)]
        }
        (HostOs::Windows, PowerAction::Restart) => {
            let mut args = vec!["/r", "/t", "0"];
            if force {
                args.push("/f");
            }
            vec![cmd("shutdown", &args)]
        }
        (HostOs::Windows, PowerAction::Hibernate) => vec![cmd("shutdown", &["/h"])],
        (HostOs::Windows, PowerAction::Sleep) => {
            vec![cmd("rundll32", &["powrprof.dll,SetSuspendState", "0,1,0"])]
        }
        (HostOs::Windows, PowerAction::Logout) => vec![cmd("shutdown", &["/l"])],
        (HostOs::Macos, PowerAction::Shutdown) => vec![cmd(
            "osascript",
            &["-e", "tell application \"System Events\" to shut down"],
        )],
        (HostOs::Macos, PowerAction::Restart) => vec![cmd(
            "osascript",
            &["-e", "tell application \"System Events\" to restart"],
        )],
        (HostOs::Macos, PowerAction::Sleep) => vec![cmd(
            "osascript",
            &["-e", "tell application \"System Events\" to sleep"],
        )],
        (HostOs::Macos, PowerAction::Logout) => vec![cmd(
            "osascript",
            &["-e", "tell application \"System Events\" to log out"],
        )],
        (HostOs::Macos, PowerAction::Hibernate) => {
            return Err("macOS 没有独立的休眠命令，已隐藏该动作".into());
        }
        (HostOs::Linux, PowerAction::Shutdown) => vec![
            cmd("systemctl", &["poweroff"]),
            cmd("loginctl", &["poweroff"]),
        ],
        (HostOs::Linux, PowerAction::Restart) => vec![
            cmd("systemctl", &["reboot"]),
            cmd("loginctl", &["reboot"]),
        ],
        (HostOs::Linux, PowerAction::Sleep) => vec![
            cmd("systemctl", &["suspend"]),
            cmd("loginctl", &["suspend"]),
        ],
        (HostOs::Linux, PowerAction::Hibernate) => vec![
            cmd("systemctl", &["hibernate"]),
            cmd("loginctl", &["hibernate"]),
        ],
        (HostOs::Linux, PowerAction::Logout) => {
            let sid = session_id.filter(|s| !s.is_empty()).unwrap_or("");
            if sid.is_empty() {
                vec![cmd("loginctl", &["terminate-session"])]
            } else {
                vec![cmd("loginctl", &["terminate-session", sid])]
            }
        }
    })
}

pub fn abort_command(os: HostOs) -> Option<Cmd> {
    match os {
        HostOs::Windows => Some(Cmd {
            program: "shutdown".into(),
            args: vec!["/a".into()],
        }),
        // macOS / Linux 在真正调用电源命令之前取消，不需要系统级 abort。
        _ => None,
    }
}

fn format_cmd(cmd: &Cmd) -> String {
    if cmd.args.is_empty() {
        cmd.program.clone()
    } else {
        format!("{} {}", cmd.program, cmd.args.join(" "))
    }
}

pub fn execute(os: HostOs, action: PowerAction, dry_run: bool, force: bool) -> PowerReport {
    if dry_run || std::env::var("SA_FORCE_DRY_RUN").ok().as_deref() == Some("1") {
        let shown = command_chain(os, action, force, std::env::var("XDG_SESSION_ID").ok().as_deref())
            .map(|c| c.first().map(format_cmd).unwrap_or_default())
            .unwrap_or_else(|e| e);
        return PowerReport {
            result: "dry_run".into(),
            detail: format!("演习模式，未执行电源命令（将使用：{shown}）"),
            command: shown,
        };
    }
    let chain = match command_chain(
        os,
        action,
        force,
        std::env::var("XDG_SESSION_ID").ok().as_deref(),
    ) {
        Ok(c) => c,
        Err(e) => {
            return PowerReport {
                result: "failed".into(),
                detail: e,
                command: String::new(),
            };
        }
    };
    let mut errors = Vec::new();
    for cmd in &chain {
        match Command::new(&cmd.program).args(&cmd.args).output() {
            Ok(out) if out.status.success() => {
                return PowerReport {
                    result: "executed".into(),
                    detail: format!("已执行 {}", format_cmd(cmd)),
                    command: format_cmd(cmd),
                };
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                let stdout = String::from_utf8_lossy(&out.stdout);
                errors.push(format!(
                    "{} 退出码 {:?} {} {}",
                    format_cmd(cmd),
                    out.status.code(),
                    stderr.trim(),
                    stdout.trim()
                ));
            }
            Err(err) => errors.push(format!("{} 无法启动：{err}", format_cmd(cmd))),
        }
    }
    PowerReport {
        result: "failed".into(),
        detail: if errors.is_empty() {
            "没有可用的电源命令".into()
        } else {
            errors.join("；")
        },
        command: chain.first().map(format_cmd).unwrap_or_default(),
    }
}

/// 检查命令是否存在，以及 Linux 上 systemctl 的 --dry-run。不会真正关机。
pub fn test_action(os: HostOs, action: PowerAction) -> PowerReport {
    let chain = match command_chain(os, action, false, std::env::var("XDG_SESSION_ID").ok().as_deref()) {
        Ok(c) => c,
        Err(e) => {
            return PowerReport {
                result: "unsupported".into(),
                detail: e,
                command: String::new(),
            };
        }
    };
    let first = &chain[0];
    let lookup = if cfg!(windows) { "where" } else { "which" };
    let found = Command::new(lookup).arg(&first.program).output();
    match found {
        Ok(out) if out.status.success() => {}
        _ => {
            return PowerReport {
                result: "missing".into(),
                detail: format!("找不到命令 {}", first.program),
                command: format_cmd(first),
            };
        }
    }
    if os == HostOs::Linux && first.program == "systemctl" {
        let mut args = first.args.clone();
        args.push("--dry-run".into());
        match Command::new("systemctl").args(&args).output() {
            Ok(out) if out.status.success() => PowerReport {
                result: "ok".into(),
                detail: format!("systemctl --dry-run 通过：{}", String::from_utf8_lossy(&out.stdout).trim()),
                command: format!("systemctl {}", args.join(" ")),
            },
            Ok(out) => PowerReport {
                result: "denied".into(),
                detail: format!(
                    "命令存在，但 dry-run 未通过：{}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
                command: format_cmd(first),
            },
            Err(err) => PowerReport {
                result: "missing".into(),
                detail: err.to_string(),
                command: format_cmd(first),
            },
        }
    } else {
        PowerReport {
            result: "ok".into(),
            detail: format!("已找到 {}。真正执行前仍可能弹出系统授权。", first.program),
            command: format_cmd(first),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_shutdown_and_force_and_abort() {
        let chain = command_chain(HostOs::Windows, PowerAction::Shutdown, false, None).unwrap();
        assert_eq!(chain[0].program, "shutdown");
        assert_eq!(chain[0].args, vec!["/s", "/t", "0"]);
        let forced = command_chain(HostOs::Windows, PowerAction::Shutdown, true, None).unwrap();
        assert!(forced[0].args.iter().any(|a| a == "/f"));
        let abort = abort_command(HostOs::Windows).unwrap();
        assert_eq!(abort.args, vec!["/a"]);
    }

    #[test]
    fn windows_other_actions() {
        let restart = command_chain(HostOs::Windows, PowerAction::Restart, false, None).unwrap();
        assert_eq!(restart[0].args, vec!["/r", "/t", "0"]);
        let hib = command_chain(HostOs::Windows, PowerAction::Hibernate, false, None).unwrap();
        assert_eq!(hib[0].args, vec!["/h"]);
        let sleep = command_chain(HostOs::Windows, PowerAction::Sleep, false, None).unwrap();
        assert_eq!(sleep[0].program, "rundll32");
        assert!(sleep[0].args[0].contains("SetSuspendState"));
        let logout = command_chain(HostOs::Windows, PowerAction::Logout, false, None).unwrap();
        assert_eq!(logout[0].args, vec!["/l"]);
    }

    #[test]
    fn macos_uses_system_events_and_hides_hibernate() {
        let chain = command_chain(HostOs::Macos, PowerAction::Shutdown, false, None).unwrap();
        assert_eq!(chain[0].program, "osascript");
        let script = chain[0].args.join(" ");
        assert!(script.contains("System Events"));
        assert!(script.contains("shut down"));
        let restart = command_chain(HostOs::Macos, PowerAction::Restart, false, None).unwrap();
        assert!(restart[0].args.join(" ").contains("restart"));
        let sleep = command_chain(HostOs::Macos, PowerAction::Sleep, false, None).unwrap();
        assert!(sleep[0].args.join(" ").contains("sleep"));
        let logout = command_chain(HostOs::Macos, PowerAction::Logout, false, None).unwrap();
        assert!(logout[0].args.join(" ").contains("log out"));
        assert!(command_chain(HostOs::Macos, PowerAction::Hibernate, false, None).is_err());
        assert!(!supported_actions(HostOs::Macos).contains(&PowerAction::Hibernate));
    }

    #[test]
    fn linux_poweroff_has_a_fallback() {
        let chain = command_chain(HostOs::Linux, PowerAction::Shutdown, false, None).unwrap();
        assert_eq!(chain[0].program, "systemctl");
        assert_eq!(chain[0].args, vec!["poweroff"]);
        assert_eq!(chain[1].program, "loginctl");
        let logout = command_chain(HostOs::Linux, PowerAction::Logout, false, Some("7")).unwrap();
        assert_eq!(logout[0].args, vec!["terminate-session", "7"]);
    }

    #[test]
    fn dry_run_does_not_require_a_successful_command() {
        let report = execute(HostOs::Linux, PowerAction::Shutdown, true, false);
        assert_eq!(report.result, "dry_run");
        assert!(report.detail.contains("演习"));
        assert!(report.command.contains("systemctl"));
        assert!(report.command.contains("poweroff"));
    }
}
