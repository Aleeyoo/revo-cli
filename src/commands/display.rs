//! `revo display` — 亮度 / 刷新率 / 翻转。

use serde_json::json;

use crate::hal::display;
use crate::output::{emit, fail, ok, Out};

pub fn get(json: bool) -> i32 {
    let mons = display::monitors();
    let primary = mons.iter().find(|m| m.is_primary).or_else(|| mons.first());
    let payload = json!({
        "brightness_pct": display::brightness(),
        "refresh_hz": primary.map(|m| m.current_hz).unwrap_or(0),
        "monitors": mons,
    });
    emit(Out::Json(payload), json);
    0
}

pub fn set_brightness(percent: u8, json: bool) -> i32 {
    match display::set_brightness(percent) {
        Ok(()) => {
            ok(format!("亮度已设置为 {percent}%"), json);
            0
        }
        Err(e) => fail(e, json),
    }
}

pub fn set_refresh(hz: u32, json: bool) -> i32 {
    match display::set_refresh_rate(hz) {
        Ok(()) => {
            ok(format!("刷新率已切换到 {hz}Hz"), json);
            0
        }
        Err(e) => fail(e, json),
    }
}

pub fn flip(json: bool) -> i32 {
    let out = std::process::Command::new("xrandr").arg("--query").output();
    let text = match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(e) => return fail(format!("xrandr 调用失败: {e}"), json),
    };
    let output = text
        .lines()
        .find(|l| l.contains(" connected") && (l.contains("eDP") || l.contains("LVDS")))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or("eDP-1")
        .to_string();
    let flipped = text.contains("(normal left inverted right x axis y axis)") && text.contains(" inverted ");
    let rot = if flipped { "normal" } else { "inverted" };
    let ok_cmd = std::process::Command::new("xrandr")
        .args(["--output", output.as_str(), "--rotate", rot])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok_cmd {
        ok(format!("屏幕已翻转为 {}", if rot == "inverted" { "180°" } else { "正常" }), json);
        0
    } else {
        fail("Wayland 或未安装 xrandr，无法旋转屏幕", json)
    }
}
