//! NVIDIA 显卡遥测与功耗控制（nvidia-smi 后端）。
//!
//! 上游文档指明 Linux 下走 `libnvidia-ml.so` / NVML。这里用 `nvidia-smi`
//! 的机器可读查询实现，零额外链接依赖、免驱动版本绑定；无法启动时优雅降级。

use std::process::Command;

#[derive(Clone, Default, Debug)]
pub struct GpuInfo {
    pub present: bool,
    pub name: String,
    pub temp: u8,
    pub util: u8,
    pub core_mhz: u32,
    pub mem_mhz: u32,
    pub vram_mb: u32,
    pub vram_used_mb: u32,
    pub power_w: f64,
    pub power_limit_w: f64,
}

/// 笔记本 GPU 的合理瞬时功耗上限（远高于常见 140~250W 上限，低于异常尖峰）。
const MAX_PLAUSIBLE_POWER_W: f64 = 500.0;

/// 取 1 位小数并消除 f32 表示噪声（12.2 而不是 12.1999998）。
fn round1(v: f64) -> f64 {
    if v.is_finite() && v >= 0.0 && v <= MAX_PLAUSIBLE_POWER_W {
        format!("{v:.1}").parse::<f64>().unwrap_or(v)
    } else {
        0.0 // 异常读数（如 nvidia-smi 瞬时尖峰/无效值）归零
    }
}

fn run_smi(args: &[&str]) -> Option<String> {
    let out = Command::new("nvidia-smi").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

/// 查询一次完整显卡状态。失败时返回 present=false。
pub fn query() -> GpuInfo {
    let fields = "name,temperature.gpu,utilization.gpu,clocks.current.sm,clocks.current.memory,memory.total,memory.used,power.draw,power.limit";
    let raw = run_smi(&[
        &format!("--query-gpu={fields}"),
        "--format=csv,noheader,nounits",
    ]);
    let Some(raw) = raw else {
        return GpuInfo::default();
    };
    let line = raw.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        return GpuInfo::default();
    }
    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    let opt_num = |i: usize| -> Option<f64> {
        parts
            .get(i)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite())
    };
    let num = |i: usize| -> f64 { opt_num(i).unwrap_or(0.0) };
    // 某些驱动版本在 --query-gpu=power.limit 返回 [N/A]，
    // 此时回退到 `nvidia-smi -q -d POWER` 的 Current Power Limit。
    let power_limit_w = opt_num(8)
        .map(round1)
        .filter(|v| *v > 0.0)
        .or_else(|| read_power_limit_q().map(round1))
        .unwrap_or(0.0);
    GpuInfo {
        present: true,
        name: parts.first().copied().unwrap_or("NVIDIA GPU").to_string(),
        temp: num(1).clamp(0.0, 150.0) as u8,
        util: num(2).clamp(0.0, 100.0) as u8,
        core_mhz: num(3) as u32,
        mem_mhz: num(4) as u32,
        vram_mb: num(5) as u32,
        vram_used_mb: num(6) as u32,
        power_w: round1(num(7)),
        power_limit_w,
    }
}

/// 是否检测到 NVIDIA 独显。
pub fn present() -> bool {
    dev_present()
}

fn dev_present() -> bool {
    std::path::Path::new("/dev/nvidia0").exists()
        || std::path::Path::new("/proc/driver/nvidia/version").exists()
}

/// 设置 GPU 功耗上限（W）。
///
/// CLI 版为同步语义：有特权直接执行，否则返回带指引的错误。
/// 执行后优先读回 Requested Power Limit，其次读回 Current Power Limit 校验是否生效。
pub fn set_power_limit(watts: u32) -> Result<(), String> {
    let out = crate::hal::elevate::require_root_capture(
        &["nvidia-smi", "-i", "0", "-pl", &watts.to_string()],
        "echo \"$USER ALL=(root) NOPASSWD: /usr/bin/nvidia-smi -i 0 -pl *\" | sudo tee /etc/sudoers.d/revo-nvidia-smi",
    )?;
    if output_indicates_unsupported(&out) {
        return Err(format!("GPU 功耗上限设置不被支持：{}", out.trim()));
    }
    // 读回校验
    if let Some(cur) = read_requested_power_limit() {
        if cur == watts {
            Ok(())
        } else {
            Err(format!("已执行但读回值 {} W 与目标 {} W 不一致", cur, watts))
        }
    } else if let Some(cur) = read_current_power_limit() {
        if cur == watts {
            Ok(())
        } else {
            Err(format!(
                "已执行但当前 Current Power Limit 为 {} W（可能受 Dynamic Boost 影响），与目标 {} W 不一致",
                cur, watts
            ))
        }
    } else {
        Ok(()) // 命令成功但读回失败（极少见），按成功处理
    }
}

fn output_indicates_unsupported(out: &str) -> bool {
    let s = out.to_lowercase();
    s.contains("not supported") || s.contains("unsupported")
}

fn parse_first_number(raw: &str) -> Option<f64> {
    raw.lines()
        .next()?
        .split(',')
        .filter_map(|s| s.trim().parse::<f64>().ok())
        .find(|v| v.is_finite())
}

fn read_requested_power_limit() -> Option<u32> {
    let raw = run_smi(&[
        "--query-gpu=power.limit",
        "--format=csv,noheader,nounits",
    ])?;
    parse_first_number(&raw).filter(|v| *v >= 0.0).map(|v| v.round() as u32)
}

fn read_current_power_limit() -> Option<u32> {
    if let Some(v) = run_smi(&[
        "--query-gpu=gpu.power.current_limit",
        "--format=csv,noheader,nounits",
    ])
    .and_then(|raw| parse_first_number(&raw))
    {
        if v >= 0.0 {
            return Some(v.round() as u32);
        }
    }
    read_power_limit_q().map(|v| v.round() as u32)
}

fn parse_current_power_limit_q(raw: &str) -> Option<f64> {
    for line in raw.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Current Power Limit") {
            let Some((_, val)) = rest.split_once(':') else {
                continue;
            };
            let val = val.trim();
            let val = val.strip_suffix('W').unwrap_or(val).trim();
            if let Ok(v) = val.parse::<f64>() {
                if v.is_finite() && v >= 0.0 {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn read_power_limit_q() -> Option<f64> {
    let raw = run_smi(&["-q", "-d", "POWER"])?;
    parse_current_power_limit_q(&raw)
}

/// 支持的功耗上限范围 (min, max, default)。
pub fn power_limit_range() -> Option<(u32, u32, u32)> {
    let raw = run_smi(&[
        "--query-gpu=power.min_limit,power.max_limit,power.default_limit",
        "--format=csv,noheader,nounits",
    ])?;
    let line = raw.lines().next()?;
    let v: Vec<f32> = line
        .split(',')
        .filter_map(|s| s.trim().parse::<f32>().ok())
        .collect();
    if v.len() >= 3 {
        Some((v[0] as u32, v[1] as u32, v[2] as u32))
    } else {
        None
    }
}

/// 是否处于 NVIDIA PRIME 渲染卸载 / 独显直连模式（简化判断）。
pub fn prime_mode() -> String {
    // nvidia-smi 能看到 GPU 且 /dev/dri 有 Intel/AMD 卡 → hybrid
    let has_igpu = std::fs::read_dir("/dev/dri")
        .map(|rd| {
            rd.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                n.starts_with("card") && !n.contains("render")
            })
        })
        .unwrap_or(false);
    if present() && has_igpu {
        "hybrid".into()
    } else if present() {
        "dgpu".into()
    } else {
        "igpu".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round1_rejects_implausible_power() {
        assert_eq!(round1(12.34), 12.3);
        assert_eq!(round1(752.7), 0.0);
        assert_eq!(round1(2000.0), 0.0);
        assert_eq!(round1(-1.0), 0.0);
        assert_eq!(round1(f64::NAN), 0.0);
    }

    #[test]
    fn parses_current_power_limit_from_q() {
        let sample = "    GPU Power Readings\n        GPU Ceiling Power Limit\n            Current Power Limit                        : 115.00 W\n            Requested Power Limit                      : N/A\n";
        assert_eq!(parse_current_power_limit_q(sample), Some(115.0));
        assert_eq!(parse_current_power_limit_q("Current Power Limit : N/A\n"), None);
    }

    #[test]
    fn detects_unsupported_power_limit_output() {
        let sample = "Changing power management limit is not supported in current scope for GPU: 00000000:01:00.0.\nAll done.\n";
        assert!(output_indicates_unsupported(sample));
        assert!(!output_indicates_unsupported("All done.\n"));
    }
}
