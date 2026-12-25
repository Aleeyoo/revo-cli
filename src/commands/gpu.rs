//! `revo gpu` — NVIDIA 功耗上限 / 模式切换 / 状态。

use serde_json::json;

use crate::commands::confirm;
use crate::hal::{gpu, gpumode};
use crate::output::{emit, fail, ok, Out};
use crate::state::AppState;

pub fn status(state: &AppState, json: bool) -> i32 {
    let g = state.gpu_cached();
    let (min, max, def) = gpu::power_limit_range().unwrap_or((0, 0, 0));
    let payload = json!({
        "present": g.present,
        "name": g.name,
        "temp_c": g.temp,
        "usage_pct": g.util,
        "power_w": g.power_w,
        "power_limit_w": g.power_limit_w,
        "power_limit_range": { "min": min, "max": max, "default": def },
        "prime_mode": gpu::prime_mode(),
        "envycontrol": gpumode::status_json(),
    });
    emit(Out::Json(payload), json);
    0
}

pub fn power_limit(state: &AppState, watts: u32, yes: bool, json: bool) -> i32 {
    if let Err(e) = confirm(yes, &format!("将 GPU 功耗上限设为 {watts}W，是否继续？")) {
        return fail(e, json);
    }
    match gpu::set_power_limit(watts) {
        Ok(()) => {
            state.invalidate_gpu();
            ok(format!("GPU 功耗上限已设为 {watts}W"), json);
            0
        }
        Err(e) => fail(e, json),
    }
}

pub fn mode(_state: &AppState, app_mode: &str, yes: bool, json: bool) -> i32 {
    if let Err(e) = confirm(yes, &format!("将显卡模式切换为 {app_mode}（envycontrol，重启生效），是否继续？")) {
        return fail(e, json);
    }
    match gpumode::set_mode(app_mode) {
        Ok(()) => {
            ok(format!("显卡模式已请求切换为 {app_mode}，重启后生效"), json);
            0
        }
        Err(e) => fail(e, json),
    }
}
