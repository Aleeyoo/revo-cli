//! daemon 全局热键动作分发。
//!
//! 热键事件来自 `hal::hotkeys`（evdev），动作结果写入 stderr，
//! 不污染 `revo --json daemon` 的 stdout JSON 遥测流。

use crate::commands::{fan, mode, rgb};
use crate::hal::gpumode;
use crate::state::AppState;

/// 处理一个热键动作；结果或错误打印到 stderr。
pub fn handle(action: &str) {
    let state = crate::commands::state();
    match dispatch(state, action) {
        Ok(msg) => eprintln!("[hotkey] {action}: {msg}"),
        Err(e) => eprintln!("[hotkey] {action} 失败: {e}"),
    }
}

fn dispatch(state: &AppState, action: &str) -> Result<String, String> {
    match action {
        "toggle_osd" => Err("CLI 已移除 OSD 功能".into()),
        "toggle_power_mode" => toggle_power_mode(state),
        "toggle_perf" => mode::set_mode(state, 3).map(|n| format!("功耗模式已切换为 {n}")),
        "toggle_office" => mode::set_mode(state, 1).map(|n| format!("功耗模式已切换为 {n}")),
        "toggle_fan_boost" => {
            let on = !state.get_bool("fan_boost", false);
            fan::apply_boost(state, on)
        }
        "toggle_lighting" => toggle_lighting(state),
        "toggle_gpu" => toggle_gpu(),
        other => Err(format!("未知热键动作 {other}")),
    }
}

pub(crate) fn next_power_mode(current: u8) -> u8 {
    match current {
        1 => 2,
        2 => 3,
        _ => 1,
    }
}

fn toggle_power_mode(state: &AppState) -> Result<String, String> {
    let current = state.get_u8("power_mode", 2);
    let next = next_power_mode(current);
    let name = mode::set_mode(state, next)?;
    Ok(format!("功耗模式已切换为 {name}"))
}

fn toggle_lighting(state: &AppState) -> Result<String, String> {
    let (enabled, color, brightness) = {
        let ls = state.lighting.lock();
        (ls.kb_enabled, ls.kb_color.clone(), ls.kb_brightness.clamp(1, 4))
    };
    if enabled {
        rgb::apply_off(state)
    } else {
        rgb::apply_single_zone(state, &color, brightness)
    }
}

pub(crate) fn next_gpu_mode(current: Option<&str>) -> &'static str {
    match current {
        Some("hybrid") => "dgpu",
        Some("dgpu") => "igpu",
        _ => "hybrid",
    }
}

fn toggle_gpu() -> Result<String, String> {
    let current = gpumode::current_mode();
    let next = next_gpu_mode(current.as_deref());
    gpumode::set_mode(next)?;
    Ok(format!("显卡模式已请求切换为 {next}（重启生效）"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_mode_cycles() {
        assert_eq!(next_power_mode(1), 2);
        assert_eq!(next_power_mode(2), 3);
        assert_eq!(next_power_mode(3), 1);
        assert_eq!(next_power_mode(4), 1);
    }

    #[test]
    fn gpu_mode_cycles() {
        assert_eq!(next_gpu_mode(Some("hybrid")), "dgpu");
        assert_eq!(next_gpu_mode(Some("dgpu")), "igpu");
        assert_eq!(next_gpu_mode(Some("igpu")), "hybrid");
        assert_eq!(next_gpu_mode(None), "hybrid");
    }
}
