//! `revo fan` — 一键强冷 / 自定义曲线 / 释放 / 诊断。

use serde_json::json;

use crate::hal::{fan, registry};
use crate::output::{emit, fail, ok, Out};
use crate::state::AppState;

fn curve_points(v: &serde_json::Value) -> Vec<(u8, u8)> {
    v.as_array()
        .map(|arr| {
            let mut out: Vec<(u8, u8)> = arr
                .iter()
                .filter_map(|p| {
                    let t = p.get("temp")?.as_u64()? as u8;
                    let d = p.get("duty")?.as_u64()? as u8;
                    Some((t, d.min(100)))
                })
                .collect();
            out.sort_by_key(|(t, _)| *t);
            out
        })
        .unwrap_or_default()
}

pub(crate) fn apply_boost(state: &AppState, on: bool) -> Result<String, String> {
    let mut applied = false;
    {
        let mut ec = state.ec.lock();
        if ec.available() {
            if let Some(a) = registry::addr("ADDR_FAN_BOOST_CLAMP") {
                applied |= ec.write(a, if on { 1 } else { 0 });
            }
            if let Some(a) = registry::addr("ADDR_TURBO_TRIGGER") {
                applied |= ec.write(a, if on { 0x01 } else { 0x00 });
            }
        }
    }
    // hwmon PWM 兜底
    if !applied {
        for d in std::fs::read_dir("/sys/class/hwmon").into_iter().flatten().flatten() {
            let p = d.path().join("pwm1");
            if p.exists() {
                let max = std::fs::read_to_string(d.path().join("pwm1_max"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u32>().ok())
                    .unwrap_or(255);
                let val = if on { max } else { max / 2 };
                applied |= std::fs::write(&p, val.to_string()).is_ok();
            }
        }
    }
    if applied {
        state.set("fan_boost", json!(on));
        Ok(format!("一键强冷已{}", if on { "开启" } else { "关闭" }))
    } else {
        Err("无法控制风扇（需要 ec_sys 写权限或 hwmon pwm 可写）".into())
    }
}

pub fn boost(state: &AppState, on: bool, json: bool) -> i32 {
    match apply_boost(state, on) {
        Ok(msg) => {
            ok(msg, json);
            0
        }
        Err(e) => fail(e, json),
    }
}

pub fn curve(state: &AppState, file: &str, dry_run: bool, json: bool) -> i32 {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => return fail(format!("读取 {file} 失败: {e}"), json),
    };
    let v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return fail(format!("解析 {file} 失败: {e}"), json),
    };
    let cpu = v.get("cpu").cloned().unwrap_or(serde_json::Value::Null);
    let gpu = v.get("gpu").cloned().unwrap_or(serde_json::Value::Null);
    let table = match fan::build_from_curve(&curve_points(&cpu), &curve_points(&gpu)) {
        Ok(t) => t,
        Err(e) => return fail(format!("曲线校验失败: {e}"), json),
    };
    if dry_run {
        emit(Out::Json(fan::snapshot_json(&table)), json);
        return 0;
    }
    let gpu_name = state.gpu_cached().name;
    if fan::is_legacy_gpu(&gpu_name) {
        return fail(format!("{gpu_name} 属 Legacy Pascal/Turing，EC 固件自带曲线更安全，已拒绝写入"), json);
    }
    let mut ec = state.ec.lock();
    match fan::apply_to_ec(&mut *ec, &table) {
        Ok(()) => {
            ok("风扇曲线已写入 EC", json);
            0
        }
        Err(e) => fail(e, json),
    }
}

pub fn release(state: &AppState, json: bool) -> i32 {
    let mut ec = state.ec.lock();
    match fan::release(&mut *ec) {
        Ok(()) => {
            ok("已交还 EC 固件默认风扇曲线", json);
            0
        }
        Err(e) => fail(e, json),
    }
}

pub fn status(state: &AppState, json: bool) -> i32 {
    let gpu_name = state.gpu_cached().name;
    let mut ec = state.ec.lock();
    let ec_available = ec.available();
    let ec_writable = ec.writable();
    let accessible = fan::table_accessible(&mut *ec);
    let table = if accessible {
        fan::read_from_ec(&mut *ec).ok().map(|t| fan::snapshot_json(&t))
    } else {
        None
    };
    drop(ec);
    let payload = json!({
        "ec_available": ec_available,
        "ec_writable": ec_writable,
        "bank_configured": std::env::var("OPENREVO_EC_BANK_REG").is_ok(),
        "table_accessible": accessible,
        "legacy_gpu": fan::is_legacy_gpu(&gpu_name),
        "gpu_name": gpu_name,
        "table": table,
    });
    emit(Out::Json(payload), json);
    0
}
