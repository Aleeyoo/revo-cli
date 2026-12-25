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

pub fn boost(state: &AppState, on: bool, json: bool) -> i32 {
    let mut applied = false;
    {
        let mut ec = state.ec.lock();
        if ec.available() {
            if let Some(a) = registry::addr("ADDR_FAN_BOOST_CLAMP") {
                let mask = registry::mask("FAN_BOOST_CLAMP_BIT").unwrap_or(0x40) as u8;
                if let Some(cur) = ec.read(a) {
                    let next = if on { cur | mask } else { cur & !mask };
                    applied |= ec.write(a, next);
                }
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
        ok(format!("一键强冷已{}", if on { "开启" } else { "关闭" }), json);
        0
    } else {
        fail("无法控制风扇（需要 EC 写权限（acpi_call/ec_sys）或 hwmon pwm 可写）", json)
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
    if ec.backend_name() == "acpi"
        && std::env::var("OPENREVO_ALLOW_FAN_TABLE").ok().as_deref() != Some("1")
    {
        return fail("检测到 acpi_call EC 后端：本机 RAM 风扇表协议尚未验证；如确认要写入，请设置 OPENREVO_ALLOW_FAN_TABLE=1", json);
    }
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
    if ec.backend_name() == "acpi"
        && std::env::var("OPENREVO_ALLOW_FAN_TABLE").ok().as_deref() != Some("1")
    {
        return fail("检测到 acpi_call EC 后端：本机 RAM 风扇表协议尚未验证；如确认要释放风扇表，请设置 OPENREVO_ALLOW_FAN_TABLE=1", json);
    }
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
