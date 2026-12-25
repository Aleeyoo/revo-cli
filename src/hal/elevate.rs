//! 提权通道（CLI 版）。
//!
//! CLI 本身就跑在终端里，所以不需要像 GUI 版那样「拉起一个终端窗口」。
//! 三条路径：
//! 1. 已是 root → 直接执行
//! 2. 配置了免密 sudo（`sudo -n true` 成功）→ 直接 `sudo -n` 执行
//! 3. 否则 → 返回带指引的错误，让用户自己决定如何提权
//!    （例如 `sudo revo ...` 或配置窄作用域 sudoers 规则）

use std::process::Command;

pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// `sudo -n` 是否可用（免密）。
pub fn sudo_passwordless() -> bool {
    Command::new("sudo")
        .args(["-n", "true"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// 是否具备执行特权命令的能力。
pub fn has_privilege() -> bool {
    is_root() || sudo_passwordless()
}

/// 以最高可用权限执行一条命令（同步、等待完成）。
///
/// `argv` 是整个命令（含程序名）。返回成功与否；stderr 会合并进错误信息。
pub fn run_root(argv: &[&str]) -> Result<(), String> {
    run_root_capture(argv).map(|_| ())
}

/// 同 `run_root`，但返回命令的 stdout/stderr 合并文本，供调用方检查输出。
pub fn run_root_capture(argv: &[&str]) -> Result<String, String> {
    let (prog, args) = argv.split_first().ok_or("空命令")?;
    let out = if is_root() {
        Command::new(prog).args(args).output()
    } else {
        let mut c = Command::new("sudo");
        c.arg("-n").arg(prog).args(args);
        c.output()
    }
    .map_err(|e| format!("{prog} 启动失败: {e}"))?;

    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        let mut text = stdout;
        if !stderr.is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&stderr);
        }
        Ok(text)
    } else {
        if !stderr.is_empty() {
            Err(stderr)
        } else if !stdout.is_empty() {
            Err(stdout)
        } else {
            Err(format!("{prog} 执行失败（退出码 {:?}）", out.status.code()))
        }
    }
}

/// 需要 root 的操作入口：有特权就直接执行，否则给出清晰的提权指引。
pub fn require_root(argv: &[&str], hint: &str) -> Result<(), String> {
    require_root_capture(argv, hint).map(|_| ())
}

/// 同 `require_root`，但返回命令输出文本。
pub fn require_root_capture(argv: &[&str], hint: &str) -> Result<String, String> {
    if !has_privilege() {
        return Err(format!(
            "需要 root 权限。请用 `sudo revo ...` 运行，或配置免密：{hint}"
        ));
    }
    run_root_capture(argv)
}
