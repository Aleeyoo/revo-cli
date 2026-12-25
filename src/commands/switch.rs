//! `revo switch` — 外设开关（Wi-Fi / 蓝牙 / 触控板 / Win 键 / 摄像头）。

use serde_json::json;

use crate::hal::registry;
use crate::output::{emit, fail, ok, Out};
use crate::state::AppState;

fn rfkill_state(kind: &str) -> bool {
    if let Ok(rd) = std::fs::read_dir("/sys/class/rfkill") {
        for e in rd.flatten() {
            let p = e.path();
            let t = std::fs::read_to_string(p.join("type")).unwrap_or_default();
            if t.trim() == kind {
                let soft = std::fs::read_to_string(p.join("soft")).unwrap_or_default();
                return soft.trim() == "0";
            }
        }
    }
    false
}

fn set_rfkill(kind: &str, enable: bool) -> bool {
    if let Ok(rd) = std::fs::read_dir("/sys/class/rfkill") {
        for e in rd.flatten() {
            let p = e.path();
            let t = std::fs::read_to_string(p.join("type")).unwrap_or_default();
            if t.trim() == kind {
                return std::fs::write(p.join("soft"), if enable { "0" } else { "1" }).is_ok();
            }
        }
    }
    false
}

fn set_touchpad(state: &AppState, enable: bool) -> bool {
    if crate::hal::touchpad::set_enabled(enable).is_ok() {
        state.set("touchpad_enabled", json!(enable));
        return true;
    }
    // X11 下的 xinput 回退
    let out = std::process::Command::new("xinput")
        .args(["list", "--short"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let mut any = false;
    for line in out.lines() {
        if line.to_lowercase().contains("touchpad") {
            if let Some(id) = line.split_whitespace().nth(1) {
                any |= std::process::Command::new("xinput")
                    .args([if enable { "enable" } else { "disable" }, id])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
            }
        }
    }
    if any {
        state.set("touchpad_enabled", json!(enable));
    }
    any
}

fn set_win_key(state: &AppState, enable: bool) -> bool {
    let ok = {
        let mut ec = state.ec.lock();
        let trigger_bit = registry::mask("TRIGGER_WINLOCK").unwrap_or(0x01) as u8;
        let status_bit = registry::mask("STATUS_WINLOCK").unwrap_or(0x01) as u8;
        let want_locked = !enable;
        match (
            registry::addr("ADDR_TRIGGER_BYTE"),
            registry::addr("ADDR_STATUS_BYTE"),
        ) {
            (Some(trigger), Some(status)) => {
                let locked = ec
                    .read(status)
                    .map(|v| (v & status_bit) != 0)
                    .unwrap_or(false);
                if locked == want_locked {
                    true
                } else {
                    let cur = ec.read(trigger).unwrap_or(0);
                    ec.write(trigger, cur | trigger_bit)
                }
            }
            _ => false,
        }
    };
    if ok {
        state.set("win_key_locked", json!(!enable));
    }
    ok
}

fn set_camera(state: &AppState, enable: bool) -> bool {
    let ok = {
        let mut ec = state.ec.lock();
        let mask = registry::mask("CAMERA_CUTOFF_BITMASK").unwrap_or(0x08) as u8;
        match registry::addr("ADDR_CAMERA_CUTOFF") {
            Some(a) => ec
                .read(a)
                .map(|cur| {
                    let next = if enable { cur & !mask } else { cur | mask };
                    ec.write(a, next)
                })
                .unwrap_or(false),
            None => false,
        }
    };
    if ok {
        state.set("camera_enabled", json!(enable));
    }
    ok
}

pub fn get(state: &AppState, json: bool) -> i32 {
    let touchpad = crate::hal::touchpad::is_enabled()
        .unwrap_or_else(|| state.get_bool("touchpad_enabled", true));
    let camera_fallback = state.get_bool("camera_enabled", true);
    let win_key_fallback = !state.get_bool("win_key_locked", false);
    let (camera, win_key) = {
        let mut ec = state.ec.lock();
        let camera_mask = registry::mask("CAMERA_CUTOFF_BITMASK").unwrap_or(0x08) as u8;
        let win_mask = registry::mask("STATUS_WINLOCK").unwrap_or(0x01) as u8;
        let camera = registry::addr("ADDR_CAMERA_CUTOFF")
            .and_then(|a| ec.read(a))
            .map(|v| (v & camera_mask) == 0)
            .unwrap_or(camera_fallback);
        let win_key = registry::addr("ADDR_STATUS_BYTE")
            .and_then(|a| ec.read(a))
            .map(|v| (v & win_mask) == 0)
            .unwrap_or(win_key_fallback);
        (camera, win_key)
    };
    let payload = json!({
        "wifi": rfkill_state("wlan"),
        "bluetooth": rfkill_state("bluetooth"),
        "touchpad": touchpad,
        "camera": camera,
        "win_key": win_key,
    });
    emit(Out::Json(payload), json);
    0
}

pub fn set(state: &AppState, name: &str, enable: bool, json: bool) -> i32 {
    let applied = match name.to_lowercase().as_str() {
        "wifi" | "wlan" => set_rfkill("wlan", enable),
        "bluetooth" | "bt" => set_rfkill("bluetooth", enable),
        "touchpad" => set_touchpad(state, enable),
        "win-key" | "winkey" | "win_key" => set_win_key(state, enable),
        "camera" => set_camera(state, enable),
        other => return fail(format!("未知开关 {other}（可选 wifi/bluetooth/touchpad/win-key/camera）"), json),
    };
    if applied {
        ok(format!("{} 已{}", name, if enable { "开启" } else { "关闭" }), json);
        0
    } else {
        fail(format!("无法切换 {name}（可能缺少对应硬件通道或权限）"), json)
    }
}
