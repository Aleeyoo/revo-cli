//! 命令行定义（clap derive）。

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "revo",
    version,
    about = "机械革命 / 同方笔记本 Linux 命令行控制工具",
    disable_help_subcommand = false
)]
pub struct Cli {
    /// 输出机器可读 JSON
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// 实时遥测总览（温度/频率/功耗/风扇/电池/显卡）
    Status,

    /// 机型与能力信息
    Info,

    /// 功耗模式切换
    Mode {
        #[command(subcommand)]
        action: ModeAction,
    },

    /// CPU 功耗墙（Intel RAPL / AMD ryzenadj）
    Cpu {
        #[command(subcommand)]
        action: CpuAction,
    },

    /// 电池充电阈值
    Battery {
        #[command(subcommand)]
        action: BatteryAction,
    },

    /// 屏幕亮度 / 刷新率 / 翻转
    Display {
        #[command(subcommand)]
        action: DisplayAction,
    },

    /// 风扇 Boost 与自定义曲线
    Fan {
        #[command(subcommand)]
        action: FanAction,
    },

    /// 键盘 RGB 灯效
    Rgb {
        #[command(subcommand)]
        action: RgbAction,
    },

    /// NVIDIA 显卡功耗上限 / 模式切换
    Gpu {
        #[command(subcommand)]
        action: GpuAction,
    },

    /// 外设开关（Wi-Fi / 蓝牙 / 触控板 / Win 键 / 摄像头）
    Switch {
        #[command(subcommand)]
        action: SwitchAction,
    },

    /// 裸 EC 寄存器读写（危险，需 --yes）
    RawEc {
        #[command(subcommand)]
        action: RawEcAction,
    },

    /// 后台常驻：周期遥测 + evdev 全局热键
    Daemon,

    /// 生成 shell 补全脚本（bash / zsh / fish）
    Completions {
        /// 目标 shell
        shell: String,
    },
}

#[derive(Subcommand)]
pub enum ModeAction {
    /// 设置为指定模式
    Set {
        /// office / balance / turbo / custom
        mode: String,
    },
    /// 查询当前模式
    Get,
}

#[derive(Subcommand)]
pub enum CpuAction {
    /// 读取当前 PL1/PL2
    Get,
    /// 设置功耗墙（瓦）
    Set {
        /// 长时功耗 PL1（瓦）
        pl1: u16,
        /// 短时功耗 PL2（瓦）
        pl2: u16,
    },
}

#[derive(Subcommand)]
pub enum BatteryAction {
    /// 读取当前电量与充电阈值
    Get,
    /// 设置充电上限（%）
    Limit { percent: u8 },
}

#[derive(Subcommand)]
pub enum DisplayAction {
    /// 读取亮度 / 显示器 / 刷新率
    Get,
    /// 设置亮度（%）
    Brightness { percent: u8 },
    /// 切换刷新率（Hz，仅 X11）
    Refresh { hz: u32 },
    /// 180° 屏幕翻转（仅 X11）
    Flip,
}

#[derive(Subcommand)]
pub enum FanAction {
    /// 一键强冷开关
    Boost {
        /// on / off
        state: String,
    },
    /// 应用自定义风扇曲线（JSON 文件）
    Curve {
        /// 曲线 JSON 文件路径
        file: String,
        /// 仅查看校验结果，不真正写入
        #[arg(long)]
        dry_run: bool,
    },
    /// 交还 EC 固件默认曲线
    Release,
    /// 风扇表可访问性诊断
    Status,
}

#[derive(Subcommand)]
pub enum RgbAction {
    /// 单区常亮
    SingleZone {
        /// 颜色 #RRGGBB
        color: String,
        /// 亮度档位 1-4
        #[arg(long, default_value_t = 3)]
        brightness: u8,
    },
    /// 彩虹循环
    Rainbow {
        /// 亮度档位 1-4
        #[arg(long, default_value_t = 3)]
        brightness: u8,
    },
    /// 关闭键盘灯
    Off,
    /// 查询灯控设备信息
    Info,
}

#[derive(Subcommand)]
pub enum GpuAction {
    /// 设置功耗上限（瓦，需 root）
    PowerLimit {
        watts: u32,
        /// 跳过确认
        #[arg(long)]
        yes: bool,
    },
    /// 显卡模式切换（envycontrol，重启生效）
    Mode {
        /// dgpu / hybrid / igpu
        mode: String,
        /// 跳过确认
        #[arg(long)]
        yes: bool,
    },
    /// 查询显卡状态
    Status,
}

#[derive(Subcommand)]
pub enum SwitchAction {
    /// 设置开关
    Set {
        /// wifi / bluetooth / touchpad / win-key / camera
        name: String,
        /// on / off
        state: String,
    },
    /// 查询所有开关状态
    Get,
}

#[derive(Subcommand)]
pub enum RawEcAction {
    /// 读取寄存器
    Read {
        /// 十六进制或十进制地址，如 0x4F
        address: String,
    },
    /// 写入寄存器（危险）
    Write {
        address: String,
        /// 十六进制或十进制值 0-255
        value: String,
        /// 确认执行危险写入
        #[arg(long)]
        yes: bool,
    },
}
