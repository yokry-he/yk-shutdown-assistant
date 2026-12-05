# 关机助手

跨平台桌面应用。按倒计时、指定时间，或工作日 / 休息日的每日时间关机；到点前用系统通知和置顶弹窗提醒，也可以把一只叫「晚晚」的小猫放在桌面上。

| 项目 | 值 |
| --- | --- |
| 用户可见名称 | 关机助手 |
| 项目 / 包 / crate | `yk-shutdown-assistant` |
| 包标识 | `com.yokry.yk-shutdown-assistant` |

产品、数据模型和调度规则见 **[设计文档](docs/设计文档.md)**。概念图在 [docs/images](docs/images/)。

界面文案是简体中文。Rust 负责调度和写 SQLite；前端只展示状态、发命令。开发构建第一次启动时 `shutdown.dry_run` 为开，走完整提醒流程，但不会真的调用关机命令。

## 环境

- Rust stable（仓库里的 `rust-toolchain.toml`）
- Node.js 22
- 系统依赖：
  - Linux：`libwebkit2gtk-4.1-dev`、`libayatana-appindicator3-dev`、`librsvg2-dev`、`patchelf`、`libssl-dev`、`libgtk-3-dev`
  - Windows：WebView2
  - macOS：Xcode 命令行工具

## 运行

```bash
npm install
npm run tauri dev
```

只看界面、不启动桌面壳：

```bash
npm run dev
```

这时没有 Rust 后端，按钮会调用失败。要看完整流程，用上面的 `tauri dev`。

演示数据（演习模式、一条 50 秒倒计时、几条待办、桌宠）：

```bash
SA_DEMO=1 SA_FORCE_DRY_RUN=1 npm run tauri dev
```

`SA_FORCE_DRY_RUN=1` 会强制演习，即使用户把设置里的演习模式关掉。

## 检查与打包

```bash
cd src-tauri && cargo test
cd .. && npm run typecheck && npm run build
npm run tauri build
```

`cargo test` 覆盖调度（跨 04:00、宽限、同一分钟的优先级）、日类型（手动覆盖 > 节假日 > 周末）和配置默认值 / 迁移。

GitHub Actions（`.github/workflows/ci.yml`）在 Ubuntu 22.04、Windows 和 macOS 上跑测试，并打对应安装包。推到 `main` 或打开 pull request 时触发。签名和公证没有配，产物是未签名测试包。

## 各系统权限

关机命令：

| 系统 | 关机 | 取消 | 其他 |
| --- | --- | --- | --- |
| Windows | `shutdown /s /t 0` | `shutdown /a` | 重启 `/r`，休眠 `/h`，睡眠 `rundll32 powrprof.dll,SetSuspendState 0,1,0`，注销 `shutdown /l`。强制结束未响应程序时加 `/f` |
| macOS | `osascript` 让 System Events `shut down` | 在调用前取消，没有对应的 `/a` | `restart` / `sleep` / `log out`。没有独立休眠，界面会藏掉 |
| Linux | `systemctl poweroff`，失败再试 `loginctl poweroff` | 在调用前取消 | `reboot` / `suspend` / `hibernate`；注销是 `loginctl terminate-session $XDG_SESSION_ID` |

权限：

- **macOS**：第一次关机会弹出「自动化」授权，要允许控制「系统事件」。`Info.plist` 里写了 `NSAppleEventsUsageDescription`，`entitlements.plist` 打开了 `com.apple.security.automation.apple-events`。透明桌宠用了 `macOSPrivateApi`，不能上架 Mac App Store，直接分发可以。通知和辅助功能（全局快捷键）也可能再要一次授权。
- **Linux**：本机图形会话里 polkit 通常直接放行 `systemctl poweroff`。SSH 或没有 seat 的会话可能会要密码。托盘需要 `libayatana-appindicator`；GNOME 还要 AppIndicator 扩展，否则托盘看不见。
- **Windows**：普通用户就能关机。不签名的安装包会触发 SmartScreen。

## 桌宠和 Wayland

桌宠是透明、无边框、置顶、不出现在任务栏上的窗口。点击穿透靠 Rust 轮询鼠标位置，再调用 `setIgnoreCursorEvents`。拖动、环形菜单和带按钮的气泡出现时会暂时关掉穿透。

Wayland 下置顶、定位和点击穿透经常不可用。有 `DISPLAY`（包括 XWayland）时仍会尝试；纯 Wayland 会话里如果窗口建不起来，提醒改由托盘和弹窗承担。全局快捷键在 Wayland 上也可能注册失败，设置页会看到相关说明。这些行为需要在真机上再确认。

## 这次实现里还没做完的部分

- 音效是占位，没有打包 OGG。
- 自动更新（updater）没有接，避免在没有签名密钥时生成空的更新配置。
- 桌宠动画是根据概念图做的占位精灵条（待机、走动、犯困、挥手、举牌、被拖起），不是 115 帧成稿。狐狸、企鹅、云朵只有概念图。
- 全屏检测在 Linux 的 X11 上做了基础实现；Windows / macOS 的系统 API 还没接上。
- Linux 的 `systemctl` 失败后会再试 `loginctl`。通过 zbus 直接调 logind 还没接。

Windows 的关机命令和 macOS 的 System Events 脚本没有在这台 Linux 环境里真正执行过。请在对应系统上用演习模式看一遍提醒，再关掉演习模式试一次真实命令。
