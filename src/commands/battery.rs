//! `revo battery` — 电量与充电阈值。

use serde_json::json;

use crate::hal::{registry, sysfs};
use crate::output::{emit, fail, ok, Out};
use crate::state::AppState;

pub fn get(state: &AppState, json: bool) -> i32 {
    let payload = json!({
        "percent": sysfs::battery_percent(),
        "status": sysfs::battery_status(),
        "ac_online": sysfs::ac_online(),
        "charge_limit": sysfs::get_charge_threshold().unwrap_or_else(|| state.get_u8("battery_limit", 100)),
    });
    emit(Out::Json(payload), json);
    0
}

pub fn set_limit(state: &AppState, percent: u8, json: bool) -> i32 {
    let limit = percent.clamp(20, 100);
    let sys_ok = sysfs::set_charge_threshold(limit);
    let mut ec_ok = false;
    {
        let mut ec = state.ec.lock();
        if ec.available() {
            if let Some(a) = registry::addr("ADDR_BATTERY_LIMIT_UP") {
                ec_ok = ec.write(a, limit);
            }
        }
    }
    if sys_ok || ec_ok {
        state.set("battery_limit", json!(limit));
        ok(format!("电池充电上限已设置为 {limit}%"), json);
        0
    } else {
        fail("无法写入充电阈值（内核未暴露 charge_control_end_threshold，且 EC 不可写）", json)
    }
}
