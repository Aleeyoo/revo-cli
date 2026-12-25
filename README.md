# revo-cli

机械革命 / 同方（MECHREVO / TongFang）笔记本的 **Linux 命令行控制工具**。

一个独立的个人项目：把原本跑在 Tauri + React 里的笔记本控制中心，收敛成一个
**零 GUI 依赖、单一 Rust 二进制**的 CLI，用子命令完成遥测、功耗模式、CPU 功耗墙、
电池阈值、屏幕、键盘灯、风扇曲线、GPU 功耗上限与裸 EC 读写。

> **当前状态：已实现 CLI 骨架与核心子命令。** 纯只读功能可在真机运行；写操作（EC / 风扇曲线 / 灯效 / GPU 功耗）依赖对应硬件通道与权限，尚未实机验证。

---

## 定位

- **纯命令行**：`revo status`、`revo mode set turbo`、`revo battery limit 80`……
- **单一二进制**：Rust + clap，无 Node/pnpm/WebView/GTK/WebKitGTK 依赖。
- **独立仓库**：全新 git 历史，不指向任何上游 remote，作为个人项目独立演进。
- **保留真正的硬件能力**：复用 Linux 硬件访问层的思路（ec_sys / sysfs / hwmon /
  hidraw / evdev / nvidia-smi / ryzenadj / envycontrol），不做 GUI 包装。

---

## 计划中的子命令（预览）

```
revo status                          # 实时遥测总览（温度/频率/功耗/风扇/电池/显卡）
revo mode set <office|balance|turbo|custom>
revo cpu pl1 <W> pl2 <W>             # Intel 走 RAPL，AMD 走 ryzenadj
revo battery limit <0-100>
revo display [brightness <0-100>|refresh <Hz>|flip]
revo fan [boost on|off] [curve apply <file.json>]
revo rgb single-zone <RRGGBB> [--brightness <0-100>]
revo gpu power-limit <W> [--yes]
revo switch <touchpad|win-key> on|off
revo raw-ec read <addr> [--yes]      # 危险操作，需显式确认
revo info                            # 机型库 / 出厂功耗预设 / 键盘与显卡能力
revo daemon                          # 后台常驻：周期遥测 + evdev 全局热键
```

---

## 与既有项目的关系（合规声明）

本项目的硬件访问层思路来源于 GPL-3.0 的开源项目
[open-revo](https://github.com/faintonce/open-revo) 及其
[Linux 移植版](https://github.com/hene908/open-revo-archlinux)。

- **组织上完全独立**：本仓库是全新 git 历史、无 upstream remote，不与上游同步；
- **法律上仍需遵守 GPL-3.0**：因为复用了 GPL-3.0 代码，本项目同样以
  **GPL-3.0-or-later** 开源，并保留原作者的版权声明与许可文件；
- **形态上重写**：删除前端、Slint 挂件、插件窗口、托盘等全部 GUI 资产，仅保留
  Linux 硬件访问层，并以 CLI 为中心重新组织。

「与上游切断」指**工程与发布上的独立**，不意味着抹除版权或规避开源义务。

---

## 技术栈

| 层 | 选型 |
| :--- | :--- |
| 语言 | Rust（edition 2021） |
| CLI 解析 | clap（derive） |
| 硬件访问 | ec_sys、sysfs、hwmon、hidraw、evdev、nvidia-smi、ryzenadj、envycontrol |
| 数据 | serde / serde_json（EC 寄存器表、机型库） |
| 并发 | parking_lot（配置与硬件句柄的细粒度锁） |

---

## 快速上手

```bash
cargo build --release
./target/release/revo status          # 实时遥测总览
./target/release/revo info            # 机型与能力
./target/release/revo battery get     # 电池状态
./target/release/revo --json status   # 机器可读 JSON
./target/release/revo daemon          # 后台遥测流（Ctrl+C 退出）
```

## 文档

- [PLAN.md](PLAN.md)：计划书 —— 目标、范围、可行性、架构、工作分解、里程碑与风险。

---

## 安装与卸载

### 方式 A：安装脚本（到 /usr/local）

```bash
./scripts/install-arch.sh
```

### 方式 B：pacman 包

```bash
mkdir build && cp -r Cargo.toml Cargo.lock src config packaging/PKGBUILD build/
cd build
makepkg -si
```

### 卸载

```bash
sudo rm -f /usr/local/bin/revo
sudo rm -rf /usr/local/share/revo-cli
rm -rf ~/.config/revo-cli
```

---

## 硬件通道前置条件

| 功能 | 需要 | 命令 |
| :--- | :--- | :--- |
| 功耗模式 | power-profiles-daemon | `sudo pacman -S power-profiles-daemon` |
| EC 读写 | ec_sys 写支持 | `sudo modprobe ec_sys write_support=1` |
| 风扇曲线 | EC bank 寄存器偏移 | `OPENREVO_EC_BANK_REG=0x?? revo ...` |
| AMD 功耗墙 | ryzenadj | `paru -S ryzenadj && sudo modprobe ryzen_smu` |
| GPU 功耗上限 | nvidia-utils | `sudo pacman -S nvidia-utils` |
| 显卡模式切换 | envycontrol | `paru -S envycontrol` |
| 刷新率/翻转 | xrandr（仅 X11） | `sudo pacman -S xorg-xrandr` |

---

## 安全设计

- 危险操作（`raw-ec write`、`gpu power-limit`、`gpu mode`）默认要求 `--yes` 或交互确认。
- EC 扩展地址（>0xFF）在未配置 `OPENREVO_EC_BANK_REG` 时**一律拒绝写入**，不会盲写未知寄存器。
- 风扇曲线下发前做完整安全校验（Step 0 必须为 0、温度阈值单调、控制字不为 0）。
- 老模具（GTX 10/16、RTX 20）自动拒绝写 RAM 风扇表，保护其固件风扇状态机。

---

## 测试

```bash
cargo build --release --locked
./target/release/revo status          # 冒烟
./target/release/revo --json status | python3 -m json.tool
```

完整清单见 [docs/SMOKE.md](docs/SMOKE.md)。
