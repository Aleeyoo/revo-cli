//! `revo mode` — 功耗模式切换。

use serde_json::json;

use crate::hal::ec::EcDev;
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
            if apply_ec_mode(&mut ec, mode).is_ok() {
                applied = true;
            }
        }
    }
    if applied {
        Ok(())
    } else {
        Err("没有可用的功耗模式通道：请安装 power-profiles-daemon，或以具备 EC 权限的用户运行".into())
    }
}

/// 按 Uniwill/OpenRevo 协议写入功耗模式与 Q-Key LED。
fn apply_ec_mode(ec: &mut EcDev, mode: u8) -> Result<(), String> {
    let addr = |name: &str| registry::addr(name).ok_or_else(|| format!("寄存器表缺少 {name}"));

    // 声明 AP 活跃（保留其它位）
    let ap = addr("ADDR_AP_OEM_BYTE")?;
    if let Some(v) = ec.read(ap) {
        if (v & 0x01) == 0 {
            let _ = ec.write(ap, v | 0x01);
        }
    }

    // 清除 / 设置白色 Q-Key LED 覆盖位（Custom 模式使用白色）
    let white_ac = registry::mask("MASK_QKEY_WHITE_AC_RECOVERY").unwrap_or(0x80) as u8;
    let white_cam = registry::mask("MASK_QKEY_WHITE_CAMERA_CUTOFF").unwrap_or(0x40) as u8;
    for (name, mask) in [
        ("ADDR_AC_RECOVERY", white_ac),
        ("ADDR_CAMERA_CUTOFF", white_cam),
    ] {
        if let Some(a) = registry::addr(name) {
            if let Some(v) = ec.read(a) {
                let next = if mode == 4 { v | mask } else { v & !mask };
                let _ = ec.write(a, next);
            }
        }
    }

    // MODE_INDEX：保留 logo 亮度 bits 7..5 与 support bit 0
    let mode_index = addr("ADDR_MODE_INDEX")?;
    let cur_mode = ec.read(mode_index).ok_or("无法读取 ADDR_MODE_INDEX")?;
    let mode_code = match mode {
        1 | 2 => 0x00u8,
        3 | 4 => 0x10u8,
        _ => 0x00,
    };
    let new_mode = (cur_mode & 0xE0) | (mode_code & 0x1E) | (cur_mode & 0x01);
    if !ec.write(mode_index, new_mode) {
        return Err("无法写入 ADDR_MODE_INDEX".into());
    }

    // Q-Key LED 基础值 + 保留 Fan Boost bit 0x40
    let clamp = addr("ADDR_FAN_BOOST_CLAMP")?;
    let cur_clamp = ec.read(clamp).unwrap_or(0);
    let boost = cur_clamp & 0x40;
    let base = match mode {
        1 => 0xA0u8, // Office：低亮白/绿
        2 => 0x00u8, // Balance：中亮白/蓝
        3 => 0x10u8, // Turbo：高亮白/红
        _ => cur_clamp & !(0x40 | 0x10),
    };
    if !ec.write(clamp, base | boost) {
        return Err("无法写入 Q-Key LED 寄存器".into());
    }

    // 触发字节：保留 bit 0x10（USB 充电）
    let trig = addr("ADDR_TRIGGER_BYTE")?;
    let cur_trig = ec.read(trig).unwrap_or(0);
    let next_trig = match mode {
        1 => (cur_trig & 0x10) | 0x28,
        _ => (cur_trig & 0x10) | 0x20,
    };
    let _ = ec.write(trig, next_trig);

    // Silent 状态位：Office 置 1，其余清 0
    if let Some(a) = registry::addr("ADDR_TURBO_TRIGGER") {
        let _ = ec.write(a, if mode == 1 { 1 } else { 0 });
    }
    Ok(())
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
