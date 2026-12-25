//! `revo rgb` — 键盘灯效（EC 单区 / hidraw）。

use serde_json::json;

use crate::hal::{ec_rgb, rgb};
use crate::output::{emit, fail, ok, Out};
use crate::state::AppState;

fn choose_backend(state: &AppState) -> Result<(), String> {
    // 有 hidraw 设备走 hidraw，否则走 EC 寄存器
    if rgb::find_device().is_some() {
        Ok(())
    } else if state.ec.lock().available() {
        Ok(())
    } else {
        Err("未找到灯控通道（无 hidraw 设备且 EC 不可用）".into())
    }
}

pub(crate) fn apply_single_zone(state: &AppState, color: &str, brightness: u8) -> Result<String, String> {
    choose_backend(state)?;
    let brightness = brightness.clamp(1, 4);
    if rgb::find_device().is_some() {
        let mut ls = state.lighting.lock();
        ls.kb_enabled = true;
        ls.kb_brightness = brightness;
        ls.kb_color = color.to_string();
        ls.kb_effect = 1;
        rgb::apply_keyboard(&ls)?;
        drop(ls);
        persist_lighting(state);
        Ok(format!("键盘灯已设为 {color}（hidraw 通道）"))
    } else {
        let mut ec = state.ec.lock();
        ec_rgb::apply_single_zone(&mut *ec, true, brightness, 1, color)?;
        drop(ec);
        {
            let mut ls = state.lighting.lock();
            ls.kb_enabled = true;
            ls.kb_brightness = brightness;
            ls.kb_color = color.to_string();
            ls.kb_effect = 1;
        }
        persist_lighting(state);
        Ok(format!("键盘灯已设为 {color}（EC 通道）"))
    }
}

pub fn single_zone(state: &AppState, color: &str, brightness: u8, json: bool) -> i32 {
    match apply_single_zone(state, color, brightness) {
        Ok(msg) => {
            ok(msg, json);
            0
        }
        Err(e) => fail(e, json),
    }
}

pub fn rainbow(state: &AppState, brightness: u8, json: bool) -> i32 {
    if let Err(e) = choose_backend(state) {
        return fail(e, json);
    }
    if rgb::find_device().is_some() {
        let mut ls = state.lighting.lock();
        ls.kb_enabled = true;
        ls.kb_brightness = brightness.clamp(1, 4);
        ls.kb_effect = 2;
        match rgb::apply_keyboard(&ls) {
            Ok(()) => {
                drop(ls);
                persist_lighting(state);
                ok("键盘灯已切换为彩虹循环（hidraw 通道）", json);
                0
            }
            Err(e) => fail(e, json),
        }
    } else {
        let mut ec = state.ec.lock();
        match ec_rgb::apply_single_zone(&mut *ec, true, brightness.clamp(1, 4), 2, "#ff2d55") {
            Ok(()) => {
                ok("键盘灯已切换为彩虹循环（EC 通道）", json);
                0
            }
            Err(e) => fail(e, json),
        }
    }
}

pub(crate) fn apply_off(state: &AppState) -> Result<String, String> {
    if rgb::find_device().is_some() {
        let mut ls = state.lighting.lock();
        ls.kb_enabled = false;
        ls.kb_brightness = 0;
        rgb::apply_keyboard(&ls)?;
        drop(ls);
        persist_lighting(state);
        Ok("键盘灯已关闭".into())
    } else if state.ec.lock().available() {
        let mut ec = state.ec.lock();
        ec_rgb::all_off(&mut *ec)?;
        drop(ec);
        {
            let mut ls = state.lighting.lock();
            ls.kb_enabled = false;
            ls.kb_brightness = 0;
        }
        persist_lighting(state);
        Ok("键盘灯已关闭".into())
    } else {
        Err("未找到灯控通道".into())
    }
}

pub fn off(state: &AppState, json: bool) -> i32 {
    match apply_off(state) {
        Ok(msg) => {
            ok(msg, json);
            0
        }
        Err(e) => fail(e, json),
    }
}

pub fn info(json: bool) -> i32 {
    let payload = json!({
        "hid_device": rgb::device_info(),
        "ec_available": crate::state::AppState::new().ec.lock().available(),
    });
    emit(Out::Json(payload), json);
    0
}


/// 把当前照明状态写回配置文件，保证下次启动还原。
fn persist_lighting(state: &AppState) {
    let ls = state.lighting.lock();
    state.set("lighting", json!(*ls));
}
