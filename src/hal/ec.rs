//! EC（嵌入式控制器）RAM 直读直写通道。
//!
//! 支持两个后端，优先使用 `acpi_call`：
//!
//! 1. **ACPI 方法（推荐）**：`\_SB.INOU.ECRR` / `ECRW`，通过 `/proc/acpi/call` 直接访问
//!    16 位 EC 地址，不需要 bank 寄存器。需要加载 `acpi_call` 模块：
//!    ```text
//!    sudo modprobe acpi_call
//!    ```
//! 2. **ec_sys debugfs**：`/sys/kernel/debug/ec/ec0/io` 只有 256 字节窗口，扩展地址
//!    （如 `0x0740`）需要机型的 bank 选择寄存器才能映射：
//!
//!    ```text
//!    bank = addr >> 8 ; offset = addr & 0xFF
//!    OPENREVO_EC_BANK_REG=0x00   # 填入实测的 bank 寄存器偏移
//!    ```
//!
//! 可通过 `REVO_EC_BACKEND=acpi|ec_sys` 强制选择后端。

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

const CANDIDATES: [&str; 3] = [
    "/sys/kernel/debug/ec/ec0/io",
    "/sys/kernel/debug/ec/ec_sys",
    "/dev/ec",
];
const ACPI_CALL_PATH: &str = "/proc/acpi/call";
const ACPI_SETTLE: Duration = Duration::from_millis(6);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Backend {
    None,
    EcSys,
    Acpi,
}

pub struct EcDev {
    path: Option<PathBuf>,
    file: Option<File>,
    backend: Backend,
    writable: bool,
    bank_reg: Option<u8>,
    pub last_error: Option<String>,
}

impl EcDev {
    pub fn new() -> Self {
        let bank_reg = std::env::var("OPENREVO_EC_BANK_REG").ok().and_then(|s| {
            let t = s.trim().trim_start_matches("0x");
            u8::from_str_radix(t, 16).ok()
        });
        let mut dev = Self {
            path: None,
            file: None,
            backend: Backend::None,
            writable: false,
            bank_reg,
            last_error: None,
        };
        dev.probe();
        dev
    }

    /// 探测并打开 EC 节点：优先 acpi_call，其次 ec_sys。
    pub fn probe(&mut self) {
        self.path = None;
        self.file = None;
        self.backend = Backend::None;
        self.writable = false;

        let force = std::env::var("REVO_EC_BACKEND").ok().map(|s| s.trim().to_lowercase());
        let try_acpi = force.as_deref() != Some("ec_sys");
        let try_sys = force.as_deref() != Some("acpi");
        let mut errors = Vec::new();

        if try_acpi && std::path::Path::new(ACPI_CALL_PATH).exists() {
            match OpenOptions::new().read(true).write(true).open(ACPI_CALL_PATH) {
                Ok(f) => {
                    self.path = Some(ACPI_CALL_PATH.into());
                    self.file = Some(f);
                    self.backend = Backend::Acpi;
                    self.writable = true;
                    self.last_error = None;
                    return;
                }
                Err(e) => errors.push(format!("{ACPI_CALL_PATH}: {e}")),
            }
        }

        if try_sys {
            let mut last = None;
            for c in CANDIDATES {
                if !std::path::Path::new(c).exists() {
                    continue;
                }
                match OpenOptions::new().read(true).write(true).open(c) {
                    Ok(f) => {
                        self.path = Some(c.into());
                        self.file = Some(f);
                        self.backend = Backend::EcSys;
                        self.writable = true;
                        self.last_error = None;
                        return;
                    }
                    Err(e) => {
                        if let Ok(f) = OpenOptions::new().read(true).open(c) {
                            self.path = Some(c.into());
                            self.file = Some(f);
                            self.backend = Backend::EcSys;
                            self.writable = false;
                            self.last_error =
                                Some(format!("{c} 只读（需 write_support=1 与 root 权限）: {e}"));
                            return;
                        }
                        last = Some(format!("{c}: {e}"));
                    }
                }
            }
            if let Some(l) = last {
                errors.push(l);
            }
        }

        self.last_error = Some(if errors.is_empty() {
            "未找到 EC 访问通道：请加载 acpi_call（sudo modprobe acpi_call）或 ec_sys（sudo modprobe ec_sys write_support=1）".into()
        } else {
            errors.join("；")
        });
    }

    pub fn available(&self) -> bool {
        self.backend != Backend::None && self.file.is_some()
    }

    pub fn writable(&self) -> bool {
        self.writable
    }

    pub fn backend_name(&self) -> &'static str {
        match self.backend {
            Backend::None => "none",
            Backend::EcSys => "ec_sys",
            Backend::Acpi => "acpi",
        }
    }

    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    fn raw_read(&mut self, off: u8) -> Option<u8> {
        let f = self.file.as_mut()?;
        f.seek(SeekFrom::Start(off as u64)).ok()?;
        let mut b = [0u8; 1];
        f.read_exact(&mut b).ok()?;
        Some(b[0])
    }

    fn raw_write(&mut self, off: u8, val: u8) -> bool {
        if !self.writable {
            return false;
        }
        let Some(f) = self.file.as_mut() else {
            return false;
        };
        if f.seek(SeekFrom::Start(off as u64)).is_err() {
            return false;
        }
        f.write_all(&[val]).is_ok()
    }

    fn acpi_send(&mut self, command: &str) -> bool {
        let Some(f) = self.file.as_mut() else {
            return false;
        };
        if f.seek(SeekFrom::Start(0)).is_err() {
            return false;
        }
        f.write_all(command.as_bytes()).is_ok()
    }

    fn acpi_read(&mut self, addr: u32) -> Option<u8> {
        if addr > 0xFFFF {
            return None;
        }
        let cmd = format!("\\_SB.INOU.ECRR 0x{addr:x}\n");
        if !self.acpi_send(&cmd) {
            return None;
        }
        thread::sleep(ACPI_SETTLE);
        let f = self.file.as_mut()?;
        f.seek(SeekFrom::Start(0)).ok()?;
        let mut buf = [0u8; 128];
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        parse_acpi_value(&String::from_utf8_lossy(&buf[..n]))
    }

    fn acpi_write(&mut self, addr: u32, val: u8) -> bool {
        if addr > 0xFFFF {
            return false;
        }
        let cmd = format!("\\_SB.INOU.ECRW 0x{addr:x} 0x{val:x}\n");
        if !self.acpi_send(&cmd) {
            return false;
        }
        thread::sleep(ACPI_SETTLE);
        true
    }

    /// 读取寄存器。ACPI 后端支持完整 16 位地址；ec_sys 后端按 bank 映射。
    pub fn read(&mut self, addr: u32) -> Option<u8> {
        if self.backend == Backend::Acpi {
            return self.acpi_read(addr);
        }
        if self.backend != Backend::EcSys {
            return None;
        }
        if addr <= 0xFF {
            return self.raw_read(addr as u8);
        }
        let bank = ((addr >> 8) & 0xFF) as u8;
        let off = (addr & 0xFF) as u8;
        let reg = self.bank_reg?;
        self.raw_write(reg, bank);
        self.raw_read(off)
    }

    /// 写入寄存器。ec_sys 后端下扩展地址在未配置 bank 寄存器时直接拒绝。
    pub fn write(&mut self, addr: u32, val: u8) -> bool {
        if !self.writable {
            return false;
        }
        if self.backend == Backend::Acpi {
            return self.acpi_write(addr, val);
        }
        if self.backend != Backend::EcSys {
            return false;
        }
        if addr <= 0xFF {
            return self.raw_write(addr as u8, val);
        }
        let bank = ((addr >> 8) & 0xFF) as u8;
        let off = (addr & 0xFF) as u8;
        let Some(reg) = self.bank_reg else {
            return false;
        };
        if !self.raw_write(reg, bank) {
            return false;
        }
        self.raw_write(off, val)
    }

    /// 读取 16 位小端寄存器对（PL1/PL2 等）。
    pub fn read_u16(&mut self, low: u32) -> Option<u16> {
        let lo = self.read(low)? as u16;
        let hi = self.read(low + 1)? as u16;
        Some(lo | (hi << 8))
    }

    pub fn write_u16(&mut self, low: u32, val: u16) -> bool {
        self.write(low, (val & 0xFF) as u8) && self.write(low + 1, (val >> 8) as u8)
    }
}

fn parse_acpi_value(text: &str) -> Option<u8> {
    let t = text.split('\0').next().unwrap_or("").trim();
    if t.is_empty() || t.contains("Error") || t.contains("not supported") {
        return None;
    }
    let (radix, digits) = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        (16, h)
    } else {
        (10, t)
    };
    u8::from_str_radix(digits.trim(), radix).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_acpi_call_values() {
        assert_eq!(parse_acpi_value("0x10\n"), Some(0x10));
        assert_eq!(parse_acpi_value("0x1"), Some(1));
        assert_eq!(parse_acpi_value("50\0"), Some(50));
        assert_eq!(parse_acpi_value("Error: invalid"), None);
        assert_eq!(parse_acpi_value("not supported"), None);
        assert_eq!(parse_acpi_value("\n"), None);
    }
}
