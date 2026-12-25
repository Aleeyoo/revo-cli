# revo-cli

机械革命 / 同方（MECHREVO / TongFang）笔记本的 **Linux 命令行控制工具**。

本项目将原本运行在 Tauri + React 中的笔记本控制中心收敛为一个 **单一 Rust 二进制、零 GUI 依赖** 的 CLI，通过子命令提供实时遥测、功耗模式、CPU 功耗墙、电池阈值、显示控制、键盘灯、风扇曲线、GPU 功耗上限、外设开关与裸 EC 读写。

> **当前状态**：核心功能已实现。只读功能、ACPI EC、单区键盘灯、一键强冷、风扇曲线写入/释放、摄像头 / Win 键、触摸板 HID、电池阈值、屏幕亮度、物理模式切换按钮与 Q-Key LED 已在真机验证；Custom 模式仅完成切换与 LED，GPU 功耗上限受驱动限制。

---

## 定位

- **纯命令行**：`revo status`、`revo mode set turbo`、`revo battery limit 80`……
- **单一二进制**：Rust + clap，无 Node/pnpm/WebView/GTK/WebKitGTK 依赖。
- **独立仓库**：全新 git 历史，不指向任何上游 remote，作为个人项目独立演进。
- **保留真实硬件能力**：直接使用 Linux 硬件访问路径（acpi_call / ec_sys / sysfs / hwmon /
  hidraw / evdev / nvidia-smi / ryzenadj / envycontrol），不做 GUI 包装。

---

## 功能总览

| 模块 | 子命令 | 说明 |
| :--- | :--- | :--- |
| 实时遥测 | `revo status` | CPU/GPU 温度、频率、功耗、占用、风扇、电池、显示器 |
| 机型能力 | `revo info` | 机型库匹配、EC 寄存器数、各硬件通道可用性 |
| 功耗模式 | `revo mode get/set` | office / balance / turbo / custom |
| CPU 功耗墙 | `revo cpu get/set` | Intel 走 RAPL，AMD 走 ryzenadj |
| 电池 | `revo battery get/limit` | 电量、充电状态、充电上限 |
| 显示 | `revo display get/brightness/refresh/flip` | 亮度、刷新率（X11）、180° 翻转 |
| 风扇 | `revo fan boost/curve/release/status` | 强冷、EC 曲线、交还固件、诊断 |
| 键盘灯 | `revo rgb single-zone/rainbow/off/info` | EC 或 hidraw 双通道路由 |
| GPU | `revo gpu power-limit/mode/status` | 功耗上限（sudo）、PRIME 切换、状态 |
| 外设开关 | `revo switch get/set` | Wi-Fi / 蓝牙 / 触控板 / Win 键 / 摄像头 |
| 裸 EC | `revo raw-ec read/write` | 危险，需 `--yes` 确认 |
| 守护进程 | `revo daemon` | 周期遥测流 + evdev 热键事件（动作待定义） |
| 补全 | `revo completions bash/zsh/fish` | 生成 shell 补全脚本 |

---

## 命令参考

除 `completions` 外，所有子命令支持全局 `--json` 输出机器可读 JSON，便于脚本调用。

### 只读

```bash
revo status                # 遥测总览
revo info                  # 机型与能力
revo battery get           # 电池状态
revo cpu get               # 当前 PL1/PL2
revo mode get              # 当前功耗模式
revo display get           # 亮度 / 刷新率 / 显示器
revo fan status            # 风扇表可访问性诊断
revo rgb info              # 灯控设备信息
revo switch get            # 外设开关状态
revo gpu status            # GPU 遥测 + 功耗范围 + envycontrol
```

### 写操作

```bash
revo mode set balance                  # office|balance|turbo|custom
revo cpu set 45 75                     # PL1=45W PL2=75W
revo battery limit 80                  # 充电上限 80%
revo display brightness 50             # 亮度 50%
revo display refresh 144               # 刷新率 144Hz（仅 X11）
revo display flip                      # 屏幕 180° 翻转（仅 X11）
revo fan boost on|off                  # 一键强冷
revo fan curve curve.json              # 应用 EC 风扇曲线（需先设 OPENREVO_ALLOW_FAN_TABLE=1）
revo fan curve curve.json --dry-run    # 仅校验并打印表快照
revo fan release                       # 交还 EC 固件默认曲线
revo rgb single-zone ff2d55            # 单区常亮（#RRGGBB）
revo rgb single-zone ff2d55 --brightness 4   # 亮度档 1-4
revo rgb rainbow                       # 彩虹循环
revo rgb off                           # 关灯
revo gpu power-limit 120 --yes         # GPU 功耗上限 120W（需 root）
revo gpu mode hybrid --yes             # PRIME 切换（envycontrol，重启生效）
revo switch set win-key off            # 锁定 Win 键
revo switch set wifi on                # Wi-Fi 开关
revo switch set touchpad off           # 关闭触摸板（PixArt HID，需要 root）
revo switch set camera off             # 关闭摄像头（EC）
revo raw-ec read 0x4F                  # 读寄存器
revo raw-ec write 0x4F 01 --yes        # 写寄存器（危险）
```

### 守护进程

```bash
revo daemon             # 每 2 秒一行遥测摘要，Ctrl+C 退出
revo --json daemon      # 每 2 秒一行 JSON（seq/ts_ms/hardware）
```

### 模式切换按钮

本机物理模式切换按钮通过 `Uniwill WMI hotkeys` 上报为 `KEY_F14`（keycode `184`），
`revo daemon` 监听 AT 键盘与 WMI 热键设备后即可处理，无需额外映射。
如果其他机型在 `dmesg` 中显示为 `atkbd ... Unknown key ... code 0xf8`（扫描码 `e078`），
可运行下面的脚本将其映射为 `KEY_PROG4`（`daemon` 同样处理）：

```bash
./scripts/setup-mode-button.sh
# 或手动：
# sudo install -Dm644 packaging/99-revo-mode-button.hwdb /etc/udev/hwdb.d/
# sudo systemd-hwdb update
# sudo setkeycodes e078 203
```

启动 `revo daemon` 后，按模式按钮会循环切换 `office → balance → turbo → office`，
并在 stderr 输出 `[hotkey] toggle_power_mode: 功耗模式已切换为 ...`（或 `mode_cycle`）。
`daemon` 读取 `/dev/input/event*` 需要当前用户加入 `input` 组并重新登录。
模式切换的 Q-Key 按钮 LED 通过 EC 写入（Office 低亮 / Balance 中亮 / Turbo 高亮），
需要 root 权限（`sudo revo daemon`）才能随按钮变化。
当前按钮循环只包含 office / balance / turbo，不包含 Custom（Custom 可用 `revo mode set custom` 进入）。

### shell 补全

```bash
revo completions bash > ~/.bash_completion.d/revo   # 或追加到 ~/.bashrc
revo completions zsh  > ~/.zsh/completions/_revo
revo completions fish > ~/.config/fish/completions/revo.fish
```

风扇曲线 JSON 格式：

```json
{
  "cpu": [{"temp": 40, "duty": 20}, {"temp": 60, "duty": 45}, {"temp": 90, "duty": 100}],
  "gpu": [{"temp": 40, "duty": 20}, {"temp": 60, "duty": 45}, {"temp": 90, "duty": 100}]
}
```

---

## 与既有项目的关系（合规声明）

本项目的硬件访问层思路来源于 GPL-3.0 开源项目
[open-revo](https://github.com/faintonce/open-revo) 及其
[Linux 移植版](https://github.com/hene908/open-revo-archlinux)。

- **工程与发布独立**：本仓库使用全新 git 历史，不配置 upstream remote，不与上游同步。
- **保留许可义务**：由于复用了 GPL-3.0 代码，本项目同样以 **GPL-3.0-or-later** 开源，并保留原作者的版权声明与许可文件。
- **形态重写**：移除前端、Slint 挂件、插件窗口、托盘等全部 GUI 资产，仅保留 Linux 硬件访问层，并以 CLI 为中心重新组织。

这里的「独立」指工程与发布上的独立，不表示抹除版权或规避 GPL 义务。

---

## 技术栈

| 层 | 选型 |
| :--- | :--- |
| 语言 | Rust（edition 2021） |
| CLI 解析 | clap（derive） |
| 硬件访问 | acpi_call（EC ACPI 方法）、ec_sys（后备）、sysfs、hwmon、hidraw、evdev、nvidia-smi、ryzenadj、envycontrol |
| 数据 | serde / serde_json（EC 寄存器表、机型库） |
| 并发 | parking_lot（配置与硬件句柄的细粒度锁） |

---

## 快速上手

```bash
cargo build --release --locked
./target/release/revo status          # 实时遥测总览
./target/release/revo info            # 机型与能力
./target/release/revo battery get     # 电池状态
./target/release/revo --json status   # 机器可读 JSON
./target/release/revo daemon          # 后台遥测流（Ctrl+C 退出）
```

---

## 安装与卸载

### 方式 A：安装脚本（到 /usr/local）

```bash
./scripts/install-arch.sh
```

脚本会编译 release，安装到 `/usr/local`：

- 二进制：`/usr/local/bin/revo`
- 文档：`/usr/local/share/revo-cli/`
- man：`/usr/local/share/man/man1/revo.1`
- 补全：bash / zsh / fish 标准补全目录

可用环境变量覆盖前缀或提权方式（例如免 sudo 沙箱测试）：

```bash
PREFIX=/tmp/revo-prefix SUDO= SKIP_BUILD=1 ./scripts/install-arch.sh
PREFIX=/tmp/revo-prefix SUDO= ./scripts/uninstall-arch.sh
```

可选变量：`PREFIX`（默认 `/usr/local`）、`SUDO`（默认 `sudo`）、`SKIP_BUILD=1`（跳过 `cargo build`）。

### 方式 B：pacman 包

```bash
mkdir build && cp -r Cargo.toml Cargo.lock src config packaging/PKGBUILD build/
cd build
makepkg -si
```

### 卸载

```bash
./scripts/uninstall-arch.sh
```

默认删除系统安装文件并保留用户配置；加 `--purge` 同时删除 `~/.config/revo-cli`、`~/.local/share/revo-cli` 与旧模式按钮 hwdb 文件。若通过 pacman 安装：`sudo pacman -Rns revo-cli`。

---

## 硬件通道前置条件

只读命令通常无需额外配置；以下写操作按需启用对应通道与权限。

| 功能 | 需要 | 命令 |
| :--- | :--- | :--- |
| 功耗模式 | power-profiles-daemon | `sudo pacman -S power-profiles-daemon` |
| EC 读写 | acpi_call（推荐，直接 16 位地址）或 ec_sys + bank | `sudo modprobe acpi_call` |
| 风扇曲线 | EC 通道 + 协议验证；ACPI 后端需显式门控 | `OPENREVO_ALLOW_FAN_TABLE=1 revo fan curve ...` |
| AMD 功耗墙 | ryzenadj | `paru -S ryzenadj && sudo modprobe ryzen_smu` |
| GPU 功耗上限 | nvidia-utils | `sudo pacman -S nvidia-utils` |
| 显卡模式切换 | envycontrol | `paru -S envycontrol` |
| 刷新率/翻转 | xrandr（仅 X11） | `sudo pacman -S xorg-xrandr` |
| 触摸板开关 | hidraw 访问权限（PixArt HID feature report 7） | `sudo revo switch set touchpad off` |
| 全局热键 | input 组权限（T10 搁置：仅事件监听，动作待定义） | `sudo usermod -aG input "$USER"` |

> 注：在 Intel 平台上，`revo status` 的 `cpu.power_w` 依赖
> `/sys/class/powercap/intel-rapl:0/energy_uj`；该文件通常仅 root 可读，
> 非 root 运行时该字段可能显示 `0.0`。
>
> GPU 功耗上限还要求 NVIDIA 驱动支持 `nvidia-smi -pl`；不支持时（如部分笔记本驱动返回
> `not supported in current scope`）命令会明确报错并保持原值不变。
>
> EC 后端默认优先使用 `acpi_call`（`\_SB.INOU.ECRR/ECRW`），无需 `OPENREVO_EC_BANK_REG`；
> 仍可用 `REVO_EC_BACKEND=ec_sys` 强制走 ec_sys + bank 后备。

---

## 安全设计

- 危险操作（`raw-ec write`、`gpu power-limit`、`gpu mode`）必须显式确认（`--yes` 或终端交互）。
- ec_sys 后端的扩展地址（>0xFF）在未配置 `OPENREVO_EC_BANK_REG` 时**一律拒绝写入**；ACPI 后端通过 `\_SB.INOU.ECRR/ECRW` 直接支持 16 位地址。
- ACPI 后端下 RAM 风扇表写入默认拒绝，需要显式设置 `OPENREVO_ALLOW_FAN_TABLE=1` 才允许执行。
- 风扇曲线下发前执行完整安全校验：Step 0 必须为 0、温度阈值单调、控制字不为 0。
- 老模具（GTX 10/16、RTX 20）自动拒绝写入 RAM 风扇表，保护固件风扇状态机。
- GPU 功耗读数带物理合理性钳制（0~500 W），异常尖峰自动归零。

---

## 已知限制

- **键盘灯**：仅支持单区常亮、彩虹与关灯；四分区 RGB、呼吸灯、逐键灯效未实现。
- **Custom 模式**：当前仅实现模式切换、EC `MODE_INDEX` 与白色 Q-Key LED；自定义 PL1/PL2/PL4、GPU TGP/OC 与风扇曲线尚未迁移到 CLI。
- **全局热键（T10）**：需求未明确，已搁置；`daemon` 目前只把 `[hotkey] <action>` 打印到 stderr，不执行动作。
- **电脑模式切换按钮**：通过 WMI 热键 `KEY_F14` 上报，运行 `revo daemon`（需 `input` 组权限）即可；按钮 LED 随模式变化需要 root/EC 权限。若机型以 `e078` 上报，可运行 `./scripts/setup-mode-button.sh` 作为后备映射。
- **风扇 RAM 表**：`fan curve` / `fan release` 已在 GS5AG0O 上实测（表写入、寄存器回读与锁存释放均通过）；为降低误操作风险，ACPI 后端仍要求显式设置 `OPENREVO_ALLOW_FAN_TABLE=1`。
- **GPU**：`gpu power-limit` 需要驱动支持 `nvidia-smi -pl`（本机驱动返回 not supported）；`gpu mode` 已安装 `envycontrol`，`gpu mode hybrid --yes` 命令已通过，实际 PRIME 模式需重启后确认。
- **显示刷新 / 翻转**：仅支持 X11/xrandr，Wayland 下不可用。
- **机型数据**：`config/models.json` 暂无 `GS5AG0O` 精确条目，目前回退匹配 `JIAOLONG Series-X6xR55xK-B2`；本机 EC 指纹实际与 GM5AG0O 一致（project `0x10` / keyboard `0x01` / support `0x94`）。
- **权限**：非 root 无法访问 EC（acpi_call / ec_sys）、hidraw、背光与 RAPL，`switch get` 和 `cpu.power_w` 会回退到配置值或显示 `0.0`。
- **安装 / 卸载（T11）**：`scripts/install-arch.sh` 与 `scripts/uninstall-arch.sh` 已实现，并使用临时 `PREFIX` 完成沙箱安装/卸载验证；实际 `/usr/local` 安装需 root 手动执行。

---

## 测试

```bash
cargo build --release --locked
cargo test                            # 单元测试
./target/release/revo status          # 只读冒烟检查
./target/release/revo --json status | python3 -m json.tool
```

完整测试清单见 [docs/SMOKE.md](docs/SMOKE.md)，手动测试步骤见 [docs/TESTING.md](docs/TESTING.md)，实机记录见 [docs/TEST-REPORT-2026-12-25.md](docs/TEST-REPORT-2026-12-25.md)。

---

## 文档

- [PLAN.md](PLAN.md)：计划书 —— 目标、范围、可行性、架构、工作分解、里程碑与风险。
- [docs/SMOKE.md](docs/SMOKE.md)：冒烟测试清单与实机验证记录。
- [docs/TESTING.md](docs/TESTING.md)：手动测试手册（逐命令预期与判定）。
- [docs/TEST-REPORT-2026-12-25.md](docs/TEST-REPORT-2026-12-25.md)：按 TESTING 手册执行的测试报告。
- [docs/ROOT-TESTS.md](docs/ROOT-TESTS.md)：需要 root / input 组的手动测试清单（命令与预期结果）。
- [docs/CLI-API.md](docs/CLI-API.md)：CLI 接口文档（命令、JSON 字段、退出码、环境变量与配置格式，供脚本/二次开发使用）。
- [man/revo.1](man/revo.1)：man page（安装后 `man revo` 查看）。
