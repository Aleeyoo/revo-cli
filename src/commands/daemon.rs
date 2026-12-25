//! `revo daemon` — 后台常驻：周期遥测输出 + evdev 全局热键。
//!
//! 简单可靠的守护：前台运行，周期性打印遥测，Ctrl+C 或 SIGTERM 退出
//! 交给 systemd 或用户自行管理。
//!
//! - `--json`：每 2 秒向 stdout 输出一行遥测 JSON
//! - 文本：每 2 秒打印一行紧凑摘要
//!
//! 全局热键（evdev）命中时打印到 stderr。

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::hal::hotkeys;
use crate::state::AppState;

/// 热键线程回调：目前仅模式按钮执行动作，其余热键只打印。
fn handle_hotkey(action: &str) {
    if matches!(action, "mode_cycle" | "toggle_power_mode") {
        let state = crate::commands::state();
        match crate::commands::mode::cycle_mode(state) {
            Ok(msg) => eprintln!("[hotkey] {action}: {msg}"),
            Err(e) => eprintln!("[hotkey] {action} 失败: {e}"),
        }
    } else {
        eprintln!("[hotkey] {action}");
    }
}

pub fn run(state: &AppState, json: bool) -> i32 {
    let stop = Arc::new(AtomicBool::new(false));

    // evdev 全局热键线程（找不到键盘则静默退出，不影响遥测）
    hotkeys::spawn_listener(stop.clone(), handle_hotkey);

    let mut line = 0u64;
    loop {
        let payload = build_snapshot(state);
        if json {
            let mut obj = serde_json::Map::new();
            obj.insert("seq".into(), serde_json::Value::from(line));
            obj.insert("ts_ms".into(), serde_json::Value::from(now_ms()));
            obj.insert("hardware".into(), payload);
            println!("{}", serde_json::Value::Object(obj));
        } else {
            println!(
                "seq={line} cpu={}°C fan={}rpm gpu={}°C gpu_w={:.1}",
                payload.get("cpu_temp").and_then(|v| v.as_u64()).unwrap_or(0),
                payload.get("cpu_fan_rpm").and_then(|v| v.as_u64()).unwrap_or(0),
                payload.get("gpu_temp").and_then(|v| v.as_u64()).unwrap_or(0),
                payload.get("gpu_power_w").and_then(|v| v.as_f64()).unwrap_or(0.0),
            );
        }
        line += 1;

        // 2 秒一帧；进程由终端 Ctrl+C / systemd SIGTERM 终止
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

/// 复用 status 的采样，返回紧凑 JSON（供守护循环打印）。
fn build_snapshot(state: &AppState) -> serde_json::Value {
    let (usage, cpu_w) = {
        state.cpu.lock().sample();
        std::thread::sleep(std::time::Duration::from_millis(220));
        state.cpu.lock().sample()
    };
    let gpu = state.gpu_cached();
    let fans = crate::hal::hwmon::fans();
    serde_json::json!({
        "cpu_temp": crate::hal::hwmon::cpu_temp(),
        "cpu_usage_pct": ((usage * 10.0).round() / 10.0),
        "cpu_freq_mhz": crate::hal::hwmon::cpu_freq_mhz(),
        "cpu_power_w": ((cpu_w * 10.0).round() / 10.0),
        "gpu_temp": gpu.temp,
        "gpu_usage_pct": gpu.util,
        "gpu_power_w": gpu.power_w,
        "cpu_fan_rpm": fans.cpu,
        "gpu_fan_rpm": fans.gpu,
        "battery_percent": crate::hal::sysfs::battery_percent(),
        "ac_online": crate::hal::sysfs::ac_online(),
    })
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
