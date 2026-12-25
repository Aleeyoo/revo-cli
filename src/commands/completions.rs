//! `revo completions` — 生成 shell 补全脚本。

use clap::CommandFactory;
use clap_complete::{generate, Shell};

use crate::cli::Cli;

pub fn run(shell: &str) -> i32 {
    let shell = match shell.to_lowercase().as_str() {
        "bash" => Shell::Bash,
        "zsh" => Shell::Zsh,
        "fish" => Shell::Fish,
        "elvish" => Shell::Elvish,
        "powershell" => Shell::PowerShell,
        other => {
            eprintln!("错误: 不支持的 shell {other}（可选 bash / zsh / fish）");
            return 1;
        }
    };

    let mut cmd = Cli::command();
    let bin = "revo";
    generate(shell, &mut cmd, bin, &mut std::io::stdout());
    0
}
