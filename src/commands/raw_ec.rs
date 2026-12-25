//! `revo raw-ec` — 裸 EC 寄存器读写（危险）。

use serde_json::json;

use crate::commands::{confirm, parse_num};
use crate::output::{emit, fail, ok, Out};
use crate::state::AppState;

pub fn read(state: &AppState, address: &str, json: bool) -> i32 {
    let addr = match parse_num(address) {
        Ok(a) if a <= 0xFFFF => a as u32,
        Ok(_) => return fail("地址超出 16 位范围（0x0000-0xFFFF）", json),
        Err(e) => return fail(e, json),
    };
    let mut ec = state.ec.lock();
    match ec.read(addr) {
        Some(v) => {
            let payload = json!({
                "address": format!("0x{addr:04X}"),
                "value": v,
                "value_hex": format!("0x{v:02X}"),
            });
            emit(Out::Json(payload), json);
            0
        }
        None => fail(format!("EC 读取失败 @0x{addr:04X}（需 root + acpi_call 或 ec_sys/bank 配置）"), json),
    }
}

pub fn write(state: &AppState, address: &str, value: &str, yes: bool, json: bool) -> i32 {
    let addr = match parse_num(address) {
        Ok(a) if a <= 0xFFFF => a as u32,
        Ok(_) => return fail("地址超出 16 位范围（0x0000-0xFFFF）", json),
        Err(e) => return fail(e, json),
    };
    let val = match parse_num(value) {
        Ok(v) if v <= 0xFF => v as u8,
        Ok(_) => return fail("值超出 8 位范围（0-255）", json),
        Err(e) => return fail(e, json),
    };
    if let Err(e) = confirm(yes, &format!("危险操作：将 0x{val:02X} 写入 EC 寄存器 0x{addr:04X}，是否继续？")) {
        return fail(e, json);
    }
    let mut ec = state.ec.lock();
    if ec.write(addr, val) {
        ok(format!("已写入 0x{val:02X} -> 0x{addr:04X}"), json);
        0
    } else {
        fail(format!("EC 写入失败 @0x{addr:04X}（需 root + acpi_call 或 ec_sys write_support=1；ec_sys 扩展地址需 bank 配置）"), json)
    }
}
