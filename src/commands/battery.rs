//! `revo battery` — 电量与充电阈值。

use serde_json::json;

use crate::hal::{registry, sysfs};
use crate::output::{emit, fail, ok, Out};
use crate::state::AppState;

pub fn get(state: &AppState, json: bool) -> i32 {
    let ec_limit = {
        let mut ec = state.ec.lock();
        if ec.available() {
            registry::addr("ADDR_BATTERY_LIMIT_UP")
                .and_then(|a| ec.read(a))
                .map(|v| v & 0x7F)
                .filter(|v| *v > 0 && *v <= 100)
        } else {
            None
        }
    };
    let charge_limit = sysfs::get_charge_threshold()
        .or(ec_limit)
        .unwrap_or_else(|| state.get_u8("battery_limit", 100));
    let payload = json!({
        "percent": sysfs::battery_percent(),
        "status": sysfs::battery_status(),
        "ac_online": sysfs::ac_online(),
        "charge_limit": charge_limit,
    });
    emit(Out::Json(payload), json);
    0
}

pub fn set_limit(state: &AppState, percent: u8, json: bool) -> i32 {
    let limit = percent.clamp(20, 100);
    let sys_ok = sysfs::set_charge_threshold(limit);
    let ec_ok = {
        let mut ec = state.ec.lock();
        if !ec.available() {
            false
        } else {
            // limit >= 95 时恢复平台覆盖
            if limit >= 95 {
                if let (Some(real), Some(over)) = (
                    registry::addr("ADDR_PLATFORM_REAL_ID"),
                    registry::addr("ADDR_BATTERY_PLATFORM_OVERRIDE"),
                ) {
                    if let Some(cur) = ec.read(real) {
                        let target = if cur == 0x04 || cur == 0x05 { 0x07 } else { cur };
                        if target != cur {
                            let _ = ec.write(real, target);
                        }
                    }
                    let reset = registry::mask("BATTERY_OVERRIDE_RESET_VALUE").unwrap_or(0xFF) as u8;
                    let _ = ec.write(over, reset);
                }
            }
            let mut threshold_ok = false;
            if let (Some(up), Some(down), Some(mode)) = (
                registry::addr("ADDR_BATTERY_LIMIT_UP"),
                registry::addr("ADDR_BATTERY_LIMIT_DOWN"),
                registry::addr("ADDR_BATTERY_PROTECTION_MODE"),
            ) {
                let down_limit = if limit > 5 { limit - 5 } else { limit };
                let mode_code = if limit >= 95 {
                    registry::mask("BATTERY_MODE_LONGLIFE").unwrap_or(0x01) as u8
                } else if limit <= 65 {
                    registry::mask("BATTERY_MODE_STATION").unwrap_or(0x21) as u8
                } else {
                    registry::mask("BATTERY_MODE_BALANCE").unwrap_or(0x11) as u8
                };
                threshold_ok |= ec.write(up, limit);
                threshold_ok |= ec.write(down, down_limit);
                let tp_mask = registry::mask("TOUCHPAD_BITMASK").unwrap_or(0x08) as u8;
                let next_mode = ec
                    .read(mode)
                    .map(|cur| mode_code | (cur & tp_mask))
                    .unwrap_or(mode_code);
                threshold_ok |= ec.write(mode, next_mode);
            } else if let Some(up) = registry::addr("ADDR_BATTERY_LIMIT_UP") {
                threshold_ok |= ec.write(up, limit);
            }
            threshold_ok
        }
    };
    if sys_ok || ec_ok {
        state.set("battery_limit", json!(limit));
        ok(format!("电池充电上限已设置为 {limit}%"), json);
        0
    } else {
        fail("无法写入充电阈值（内核未暴露 charge_control_end_threshold，且 EC 不可写）", json)
    }
}
