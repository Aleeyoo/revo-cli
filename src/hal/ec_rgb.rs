//! EC 单区 RGB 灯控后端（Uniwill / Tongfang 原生通道）。
//!
//! 协议来自 `uni-4-linux` 对同款 Uniwill EC 的实机验证（GM5AG0O，EC 指纹与
//! 本机 GS5AG0O 一致：project_id=0x10、keyboard_id=0x01、support=0x94）。
//!
//! 关键寄存器：
//! - `0x0769/0x076A/0x076B` RGB，值域 0..50
//! - `0x0767` 提交/效果：bit 0x20 提交颜色，bit 0x80 固件彩虹
//! - `0x078C` 亮度/电源：bit 5..7 亮度 0..4，bit 4 apply，bit 1 总电源关
//! - `0x07C5` 电源准备：开关电源前重写原值

use crate::hal::ec::EcDev;
use crate::hal::registry;

/// RGB 通道刻度上限（实机确认，非 255）
const RGB_MAX: u32 = 50;

fn addr(name: &str) -> Result<u32, String> {
    registry::addr(name).ok_or_else(|| format!("寄存器表缺少 {name}"))
}

/// 0..255 输入映射到 EC 的 0..50 量化值（与 uni-4-linux 一致）。
fn scale_channel(v: u8) -> u8 {
    (((v as u32) + 4) / 5).min(RGB_MAX) as u8
}

fn parse_hex(color: &str) -> (u8, u8, u8) {
    let t = color.trim().trim_start_matches('#');
    if t.len() >= 6 {
        let r = u8::from_str_radix(&t[0..2], 16).unwrap_or(255);
        let g = u8::from_str_radix(&t[2..4], 16).unwrap_or(255);
        let b = u8::from_str_radix(&t[4..6], 16).unwrap_or(255);
        (r, g, b)
    } else {
        (255, 255, 255)
    }
}

fn read(ec: &mut EcDev, a: u32) -> Result<u8, String> {
    ec.read(a).ok_or_else(|| format!("EC 读取失败 @0x{a:04X}"))
}

fn write(ec: &mut EcDev, a: u32, v: u8) -> Result<(), String> {
    if ec.write(a, v) {
        Ok(())
    } else {
        Err(format!("EC 写入失败 @0x{a:04X}"))
    }
}

fn update(ec: &mut EcDev, a: u32, mask: u8, value: u8) -> Result<(), String> {
    let cur = read(ec, a)?;
    write(ec, a, (cur & !mask) | (value & mask))
}

fn rewrite(ec: &mut EcDev, a: u32) -> Result<(), String> {
    let cur = read(ec, a)?;
    write(ec, a, cur)
}

fn set_power(ec: &mut EcDev, on: bool) -> Result<(), String> {
    let trigger = addr("ADDR_TRIGGER_BYTE")?;
    let prep = addr("ADDR_FAN_ISOLATED")?; // 0x07C5：KbPowerPrep
    let enable = addr("ADDR_BACKLIGHT_WHITE")?; // 0x078C
    if on {
        update(ec, enable, 0x02, 0x00)?;
        rewrite(ec, trigger)?;
        rewrite(ec, prep)?;
        let red = addr("ADDR_RGB_RED")?;
        let green = addr("ADDR_RGB_GREEN")?;
        let blue = addr("ADDR_RGB_BLUE")?;
        let r = read(ec, red)?;
        let g = read(ec, green)?;
        let b = read(ec, blue)?;
        write(ec, red, r)?;
        write(ec, green, g)?;
        write(ec, blue, b)?;
        update(ec, trigger, 0x20, 0x20)
    } else {
        rewrite(ec, trigger)?;
        rewrite(ec, prep)?;
        update(ec, enable, 0x02, 0x02)
    }
}

fn set_levels(ec: &mut EcDev, r: u8, g: u8, b: u8) -> Result<(), String> {
    write(ec, addr("ADDR_RGB_RED")?, r)?;
    write(ec, addr("ADDR_RGB_GREEN")?, g)?;
    write(ec, addr("ADDR_RGB_BLUE")?, b)?;
    // 清除彩虹位并提交颜色
    update(ec, addr("ADDR_TRIGGER_BYTE")?, 0xA0, 0x20)
}

fn set_brightness(ec: &mut EcDev, level: u8) -> Result<(), String> {
    let level = level.min(4);
    // bits 5..7 = 亮度，bit 4 = apply
    update(
        ec,
        addr("ADDR_BACKLIGHT_WHITE")?,
        0xF0,
        (level << 5) | 0x10,
    )
}

fn set_effect(ec: &mut EcDev, rainbow: bool) -> Result<(), String> {
    update(
        ec,
        addr("ADDR_TRIGGER_BYTE")?,
        0x80,
        if rainbow { 0x80 } else { 0x00 },
    )
}

/// 应用单区 RGB。`effect`：2 = 彩虹循环，其余 = 单色常亮。
pub fn apply_single_zone(
    ec: &mut EcDev,
    enabled: bool,
    brightness_idx: u8,
    effect: u8,
    color_hex: &str,
) -> Result<(), String> {
    if !ec.available() {
        return Err("EC 不可用（需要 acpi_call 或 ec_sys）".into());
    }
    if !ec.writable() {
        return Err("EC 只读（需要 root 权限与 acpi_call 或 ec_sys write_support=1）".into());
    }
    if !enabled || brightness_idx == 0 {
        return set_power(ec, false);
    }

    let enable = addr("ADDR_BACKLIGHT_WHITE")?;
    if (read(ec, enable)? & 0x02) != 0 {
        set_power(ec, true)?;
    }
    set_brightness(ec, brightness_idx)?;

    let (r, g, b) = parse_hex(color_hex);
    set_levels(ec, scale_channel(r), scale_channel(g), scale_channel(b))?;
    if effect == 2 {
        set_effect(ec, true)?;
    }
    Ok(())
}

/// 关灯（供退出 / 休眠使用）。
pub fn all_off(ec: &mut EcDev) -> Result<(), String> {
    apply_single_zone(ec, false, 0, 0, "#000000")
}
