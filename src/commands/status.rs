//! `revo status` — 实时遥测总览。

use serde_json::json;

use crate::hal::{hwmon, sysfs};
use crate::output::{emit, Out};
use crate::state::AppState;

pub fn run(state: &AppState, json: bool) -> i32 {
    // 第一次采样建立基线，第二次才得到可信的 CPU 占用/功耗差分
    let (usage, cpu_w) = {
        state.cpu.lock().sample();
        std::thread::sleep(std::time::Duration::from_millis(220));
        state.cpu.lock().sample()
    };
    let gpu = state.gpu_cached();
    let fans = hwmon::fans();
    let monitors = crate::hal::display::monitors();
    let primary = monitors.iter().find(|m| m.is_primary).or_else(|| monitors.first());

    let payload = json!({
        "cpu": {
            "model": sysfs::cpu_model(),
            "temp_c": hwmon::cpu_temp(),
            "usage_pct": ((usage * 10.0).round() / 10.0),
            "freq_mhz": hwmon::cpu_freq_mhz(),
            "power_w": ((cpu_w * 10.0).round() / 10.0),
        },
        "gpu": {
            "present": gpu.present,
            "name": if gpu.present { gpu.name.clone() } else { "未检测到独显".into() },
            "temp_c": gpu.temp,
            "usage_pct": gpu.util,
            "core_mhz": gpu.core_mhz,
            "mem_mhz": gpu.mem_mhz,
            "power_w": gpu.power_w,
            "power_limit_w": gpu.power_limit_w,
            "vram_mb": gpu.vram_mb,
            "vram_used_mb": gpu.vram_used_mb,
        },
        "fan": {
            "cpu_rpm": fans.cpu,
            "gpu_rpm": fans.gpu,
        },
        "battery": {
            "percent": sysfs::battery_percent(),
            "status": sysfs::battery_status(),
            "ac_online": sysfs::ac_online(),
        },
        "display": {
            "brightness_pct": crate::hal::display::brightness(),
            "refresh_hz": primary.map(|m| m.current_hz).unwrap_or(0),
            "monitor": primary.map(|m| m.device_name.clone()).unwrap_or_default(),
        },
        "platform": {
            "product": sysfs::product_name(),
            "board": sysfs::board_name(),
            "vendor": sysfs::sys_vendor(),
            "power_profile": sysfs::platform_profile_get(),
        },
    });

    emit(Out::Json(payload), json);
    0
}
