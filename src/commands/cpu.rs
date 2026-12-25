//! `revo cpu` — CPU 功耗墙（Intel RAPL / AMD ryzenadj）。

use serde_json::json;

use crate::hal::sysfs;
use crate::output::{emit, fail, ok, Out};

fn rapl_write(idx: u8, watts: u16) -> bool {
    let base = "/sys/class/powercap/intel-rapl:0";
    let path = format!("{base}/constraint_{idx}_power_limit_uw");
    std::fs::write(&path, (watts as u64 * 1_000_000).to_string()).is_ok()
}

fn rapl_read(idx: u8) -> Option<u16> {
    let path = format!("/sys/class/powercap/intel-rapl:0/constraint_{idx}_power_limit_uw");
    let s = std::fs::read_to_string(path).ok()?;
    s.trim().parse::<u64>().ok().map(|v| (v / 1_000_000) as u16)
}

fn ryzenadj_write(pl1: Option<u16>, pl2: Option<u16>) -> bool {
    let mut args: Vec<String> = Vec::new();
    if let Some(v) = pl1 {
        let mw = v as u32 * 1000;
        args.push(format!("--stapm-limit={mw}"));
        args.push(format!("--slow-limit={mw}"));
    }
    if let Some(v) = pl2 {
        args.push(format!("--fast-limit={}", v as u32 * 1000));
    }
    if args.is_empty() {
        return false;
    }
    std::process::Command::new("ryzenadj")
        .args(&args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn cpu_power_write(pl1: Option<u16>, pl2: Option<u16>) -> bool {
    if sysfs::is_amd() {
        ryzenadj_write(pl1, pl2)
    } else {
        let mut ok = false;
        if let Some(v) = pl1 {
            ok |= rapl_write(0, v);
        }
        if let Some(v) = pl2 {
            ok |= rapl_write(1, v);
        }
        ok
    }
}

pub fn get(json: bool) -> i32 {
    let amd = sysfs::is_amd();
    let payload = json!({
        "platform": if amd { "amd" } else { "intel" },
        "pl1_w": rapl_read(0),
        "pl2_w": rapl_read(1),
        "note": if amd { "AMD 平台 RAPL 不可写，功耗墙需通过 ryzenadj 写入" } else { "Intel RAPL" },
    });
    emit(Out::Json(payload), json);
    0
}

pub fn set(pl1: u16, pl2: u16, json: bool) -> i32 {
    if !cpu_power_write(Some(pl1), Some(pl2)) {
        return fail(
            if sysfs::is_amd() {
                "AMD 平台功耗墙需要 ryzenadj（配合 ryzen_smu 内核模块）。安装：paru -S ryzenadj，并确认 `sudo modprobe ryzen_smu` 成功"
            } else {
                "RAPL 不可写（需要 root 权限或对应的 sysfs 放行）"
            },
            json,
        );
    }
    ok(format!("CPU 功耗墙已设置 PL1={pl1}W PL2={pl2}W"), json);
    0
}
