//! CLI 命令实现：解析参数 → 调用 hal → 格式化输出。

pub mod battery;
pub mod completions;
pub mod cpu;
pub mod daemon;
pub mod display;
pub mod fan;
pub mod gpu;
pub mod hotkey;
pub mod info;
pub mod mode;
pub mod raw_ec;
pub mod rgb;
pub mod status;
pub mod switch;

use crate::state::AppState;

/// 解析十六进制或十进制数（支持 0x 前缀）。
pub fn parse_num(s: &str) -> Result<u64, String> {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|e| format!("无法解析十六进制 {s}: {e}"))
    } else {
        t.parse::<u64>().map_err(|e| format!("无法解析数字 {s}: {e}"))
    }
}

/// 解析 on/off 布尔开关。
pub fn parse_on_off(s: &str) -> Result<bool, String> {
    match s.trim().to_lowercase().as_str() {
        "on" | "true" | "1" | "enable" | "enabled" => Ok(true),
        "off" | "false" | "0" | "disable" | "disabled" => Ok(false),
        other => Err(format!("期望 on/off，得到 {other}")),
    }
}

/// 危险操作确认：--yes 已给则通过，否则交互询问；非交互终端默认拒绝。
pub fn confirm(yes: bool, prompt: &str) -> Result<(), String> {
    if yes {
        return Ok(());
    }
    print!("{prompt} [y/N] ");
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return Err("无法读取确认输入，请加 --yes 显式确认".into());
    }
    if matches!(line.trim().to_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err("已取消".into())
    }
}

/// 应用状态单例（每次 CLI 进程只有一次）。
pub fn state() -> &'static AppState {
    static STATE: std::sync::OnceLock<AppState> = std::sync::OnceLock::new();
    STATE.get_or_init(AppState::new)
}
