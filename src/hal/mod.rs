//! revo-cli Linux 硬件抽象层。
//!
//! 从 GPL-3.0 的 open-revo Linux 移植版提炼而来，去除全部 Tauri 依赖，
//! 只保留纯硬件访问逻辑。每个子模块遵循「能力探测 + 优雅降级」：
//! 接口不存在时返回 None/Err，而不是 panic 或写坏硬件。

pub mod display;
pub mod ec;
pub mod ec_rgb;
pub mod elevate;
pub mod fan;
pub mod gpu;
pub mod gpumode;
pub mod hotkeys;
pub mod hwmon;
pub mod modeldb;
pub mod registry;
pub mod rgb;
pub mod sysfs;
pub mod touchpad;
