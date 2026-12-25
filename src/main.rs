//! revo-cli 入口：解析命令行并分发到各子命令。

#![allow(dead_code)] // HAL 保留了 CLI 尚未启用的能力探测函数

mod cli;
mod commands;
mod hal;
mod output;
mod state;

use clap::Parser;

use cli::{Cli, Command};
use crate::commands::state as app_state;

/// 恢复默认 SIGPIPE 行为：管道消费方提前关闭时安静退出，
/// 避免 `revo daemon | head -1` 这类用法触发 println! panic。
fn reset_sigpipe() {
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

fn main() {
    reset_sigpipe();
    let cli = Cli::parse();
    let json = cli.json;
    let state = app_state();

    let code = match cli.command {
        Command::Status => commands::status::run(state, json),
        Command::Info => commands::info::run(state, json),
        Command::Mode { action } => match action {
            cli::ModeAction::Set { mode } => commands::mode::set(state, &mode, json),
            cli::ModeAction::Get => commands::mode::get(state, json),
        },
        Command::Cpu { action } => match action {
            cli::CpuAction::Get => commands::cpu::get(json),
            cli::CpuAction::Set { pl1, pl2 } => commands::cpu::set(pl1, pl2, json),
        },
        Command::Battery { action } => match action {
            cli::BatteryAction::Get => commands::battery::get(state, json),
            cli::BatteryAction::Limit { percent } => commands::battery::set_limit(state, percent, json),
        },
        Command::Display { action } => match action {
            cli::DisplayAction::Get => commands::display::get(json),
            cli::DisplayAction::Brightness { percent } => commands::display::set_brightness(percent, json),
            cli::DisplayAction::Refresh { hz } => commands::display::set_refresh(hz, json),
            cli::DisplayAction::Flip => commands::display::flip(json),
        },
        Command::Fan { action } => match action {
            cli::FanAction::Boost { state: s } => {
                let on = match commands::parse_on_off(&s) {
                    Ok(v) => v,
                    Err(e) => std::process::exit(output::fail(e, json)),
                };
                commands::fan::boost(state, on, json)
            }
            cli::FanAction::Curve { file, dry_run } => commands::fan::curve(state, &file, dry_run, json),
            cli::FanAction::Release => commands::fan::release(state, json),
            cli::FanAction::Status => commands::fan::status(state, json),
        },
        Command::Rgb { action } => match action {
            cli::RgbAction::SingleZone { color, brightness } => commands::rgb::single_zone(state, &color, brightness, json),
            cli::RgbAction::Rainbow { brightness } => commands::rgb::rainbow(state, brightness, json),
            cli::RgbAction::Off => commands::rgb::off(state, json),
            cli::RgbAction::Info => commands::rgb::info(json),
        },
        Command::Gpu { action } => match action {
            cli::GpuAction::PowerLimit { watts, yes } => commands::gpu::power_limit(state, watts, yes, json),
            cli::GpuAction::Mode { mode, yes } => commands::gpu::mode(state, &mode, yes, json),
            cli::GpuAction::Status => commands::gpu::status(state, json),
        },
        Command::Switch { action } => match action {
            cli::SwitchAction::Set { name, state: s } => {
                let on = match commands::parse_on_off(&s) {
                    Ok(v) => v,
                    Err(e) => std::process::exit(output::fail(e, json)),
                };
                commands::switch::set(state, &name, on, json)
            }
            cli::SwitchAction::Get => commands::switch::get(state, json),
        },
        Command::RawEc { action } => match action {
            cli::RawEcAction::Read { address } => commands::raw_ec::read(state, &address, json),
            cli::RawEcAction::Write { address, value, yes } => commands::raw_ec::write(state, &address, &value, yes, json),
        },
        Command::Daemon => commands::daemon::run(state, json),
        Command::Completions { shell } => commands::completions::run(&shell),
    };

    std::process::exit(code);
}
