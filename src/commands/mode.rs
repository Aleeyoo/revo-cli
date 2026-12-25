//! `revo mode` — 功耗模式切换。

use serde_json::json;

use crate::hal::{registry, sysfs};
use crate::output::{emit, fail, ok, Out};
use crate::state::AppState;

fn mode_to_num(mode: &str) -> Result<u8, String> {
    match mode.to_lowercase().as_str() {
        "office" | "low-power" | "power-saver" => Ok(1),
        "balance" | "balanced" => Ok(2),
        "turbo" | "performance" => Ok(3),
        "custom" => Ok(4),
        other => Err(format!("未知模式 {other}（可选 office/balance/turbo/custom）")),
    }
}

fn num_to_name(mode: u8) -> &'static str {
    match mode {
        1 => "office",
        2 => "balance",
        3 => "turbo",
        _ => "custom",
    }
}

fn apply(state: &AppState, mode: u8) -> Result<(), String> {
    let profile = match mode {
        1 => "low-power",
        2 => "balanced",
        _ => "performance",
    };
    let ppd = match mode {
        1 => "power-saver",
        2 => "balanced",
        _ => "performance",
    };
    let mut applied = false;

    // 1) power-profiles-daemon
    if std::process::Command::new("powerprofilesctl")
        .args(["set", ppd])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        applied = true;
    }
    // 2) 内核 platform_profile
    let choices = sysfs::platform_profile_options();
    if choices.iter().any(|c| c == profile) && sysfs::platform_profile_set(profile) {
        applied = true;
    }
    // 3) EC 模式索引
    {
        let mut ec = state.ec.lock();
        if ec.available() {
            if let Some(a) = registry::addr("ADDR_MODE_INDEX") {
                if ec.write(a, mode) {
                    applied = true;
                }
            }
        }
    }
    if applied {
        Ok(())
    } else {
        Err("没有可用的功耗模式通道：请安装 power-profiles-daemon，或以具备 EC 权限的用户运行".into())
    }
}

pub fn get(state: &AppState, json: bool) -> i32 {
    let stored = state.get_u8("power_mode", 2);
    let payload = json!({
        "configured_mode": num_to_name(stored),
        "platform_profile": sysfs::platform_profile_get(),
        "available_choices": sysfs::platform_profile_options(),
    });
    emit(Out::Json(payload), json);
    0
}

pub(crate) fn next_mode(current: u8) -> u8 {
    match current {
        1 => 2,
        2 => 3,
        _ => 1,
    }
}

/// 应用并持久化功耗模式，返回模式名。
pub(crate) fn set_mode(state: &AppState, mode: u8) -> Result<&'static str, String> {
    let n = mode.clamp(1, 4);
    apply(state, n)?;
    state.set("power_mode", json!(n));
    if sysfs::ac_online() {
        state.set("power_mode_ac", json!(n));
    } else {
        state.set("power_mode_battery", json!(n));
    }
    Ok(num_to_name(n))
}

/// 模式按钮动作：office → balance → turbo → office。
pub(crate) fn cycle_mode(state: &AppState) -> Result<String, String> {
    let current = state.get_u8("power_mode", 2);
    let next = next_mode(current);
    let name = set_mode(state, next)?;
    Ok(format!("功耗模式已切换为 {name}"))
}

pub fn set(state: &AppState, mode: &str, json: bool) -> i32 {
    let n = match mode_to_num(mode) {
        Ok(n) => n,
        Err(e) => return fail(e, json),
    };
    let n = n.clamp(1, 4);
    match set_mode(state, n) {
        Ok(name) => {
            ok(format!("功耗模式已切换为 {name}"), json);
            0
        }
        Err(e) => fail(e, json),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_cycle_order() {
        assert_eq!(next_mode(1), 2);
        assert_eq!(next_mode(2), 3);
        assert_eq!(next_mode(3), 1);
        assert_eq!(next_mode(4), 1);
    }
}
