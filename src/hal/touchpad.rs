//! PixArt / Uniwill 触摸板开关（HID feature report）。
//!
//! 协议来自 `uni-4-linux`：PixArt `093A:0255` / `UNIW0001` 触摸板不通过 EC 控制，
//! 而是标准 HID feature report ID 7：
//! - Byte 0: report ID (7)
//! - Byte 1: bit0 = 1 启用 / 0 禁用（禁用时控制器自动点亮 LED）
//!
//! `/dev/hidraw*` 通常为 root-only，因此写操作需要 root 权限。

use std::fs::{File, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::PathBuf;

const REPORT_ID: u8 = 7;
const REPORT_LEN: usize = 2;
const HIDIOCSFEATURE: u8 = 0x06;
const HIDIOCGFEATURE: u8 = 0x07;

fn find_device() -> Option<PathBuf> {
    let rd = std::fs::read_dir("/sys/class/hidraw").ok()?;
    for e in rd.flatten() {
        let uevent = std::fs::read_to_string(e.path().join("device/uevent")).ok()?;
        let up = uevent.to_uppercase();
        if up.contains("093A") && up.contains("0255") {
            let name = e.file_name().to_string_lossy().to_string();
            return Some(PathBuf::from(format!("/dev/{name}")));
        }
    }
    None
}

/// _IOC(_IOC_WRITE|_IOC_READ, 'H', nr, len)
fn hidraw_request(nr: u8, len: usize) -> libc::c_ulong {
    const IOC_WRITE: u32 = 1;
    const IOC_READ: u32 = 2;
    const DIRSHIFT: u32 = 30;
    const TYPESHIFT: u32 = 8;
    const SIZESHIFT: u32 = 16;
    (((IOC_WRITE | IOC_READ) << DIRSHIFT)
        | ((b'H' as u32) << TYPESHIFT)
        | (nr as u32)
        | ((len as u32) << SIZESHIFT)) as libc::c_ulong
}

fn open_device() -> Result<File, String> {
    let path = find_device().ok_or_else(|| "未找到 Uniwill 触摸板 HID 设备（093A:0255）".to_string())?;
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| format!("打开 {} 失败: {e}（需要 root 权限）", path.display()))
}

pub fn set_enabled(enable: bool) -> Result<(), String> {
    let dev = open_device()?;
    let mut buf = [REPORT_ID, if enable { 1 } else { 0 }];
    let ret = unsafe {
        libc::ioctl(
            dev.as_raw_fd(),
            hidraw_request(HIDIOCSFEATURE, REPORT_LEN),
            buf.as_mut_ptr(),
        )
    };
    if ret < 0 {
        Err(format!(
            "HIDIOCSFEATURE 失败: {}",
            std::io::Error::last_os_error()
        ))
    } else {
        Ok(())
    }
}

pub fn is_enabled() -> Option<bool> {
    let dev = open_device().ok()?;
    let mut buf = [REPORT_ID, 0u8];
    let ret = unsafe {
        libc::ioctl(
            dev.as_raw_fd(),
            hidraw_request(HIDIOCGFEATURE, REPORT_LEN),
            buf.as_mut_ptr(),
        )
    };
    if ret < 0 {
        None
    } else {
        Some((buf[1] & 0x01) != 0)
    }
}
