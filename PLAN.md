# revo-cli 计划书

> 版本：0.4
> 状态：阶段 0~6 主体已完成；只读、ACPI EC、单区灯效、强冷、外设开关（含触摸板 HID）已实机验证；T10 热键搁置、T11 安装卸载未测试
> 更新时间：2026-12-25

---

## 1. 目标

将机械革命 / 同方笔记本控制中心的 **Linux 硬件控制能力**实现为
**单一二进制、零 GUI 依赖**的 Rust CLI 工具，作为个人项目独立演进。

### 明确要做的

1. 只做命令行入口，删除全部 GUI 资产（前端、Slint 挂件、插件窗口、托盘、OSD）。
2. 覆盖可实现的硬件控制：遥测、功耗模式、CPU 功耗墙、电池阈值、屏幕、风扇、
   键盘灯、GPU 功耗上限、设备开关、裸 EC 读写与机型信息。
3. 单一静态二进制，安装简单（无 Node/GTK/WebKitGTK 运行时依赖）。

### 明确不做的

1. 不保留 React 前端、Tauri 窗口、Slint 挂件、插件 WebView。
2. 不实现上游本就缺失的存根：GPU 超频、外置水冷机 BLE、BIOS 高级菜单 / NVRAM、
   MiniLED 局域控光、屏幕 ICC 校色。
3. 不追求与上游命令契约对齐：CLI 是全新契约，无需与 233 条命令一一对应。

---

## 2. 范围与功能复现程度

基于对 Linux 移植版 236 条命令的分类评估：

| 类别 | 占比 | CLI 处置 |
| :--- | :--- | :--- |
| 可映射为 CLI 的硬件/系统命令 | ~80% | 转成子命令 |
| 纯 GUI（窗口/托盘/OSD/挂件/插件 WebView） | ~8% | 删除 |
| 存根（水冷/BIOS/Windows 电源/GPU 超频/OEM 服务） | ~12% | 不实现 |

**结论：命令级约 80% 可映射；按有效硬件功能衡量约 60~70% 可实现。**

### 功能矩阵

| 模块 | 可行性 | 子命令 | 依赖 / 说明 |
| :--- | :--- | :--- | :--- |
| 实时遥测 | ✅ 高 | `status` | hwmon + RAPL/amdgpu + nvidia-smi |
| 功耗模式 | ✅ 高 | `mode` | power-profiles-daemon / platform_profile |
| CPU 功耗墙 | ✅ 高 | `cpu` | Intel RAPL / AMD ryzenadj |
| 电池阈值 | ✅ 高 | `battery` | charge_control_end_threshold 或 EC（ACPI，待实测） |
| 屏幕亮度/刷新/翻转 | ✅ 高 | `display` | backlight + xrandr（刷新/翻转仅 X11） |
| 键盘 RGB 单区 | ✅ 高 | `rgb` | Uniwill EC（ACPI，实测）或 hidraw ITE 8291 |
| 设备开关 | ✅ 高 | `switch` | EC / HID report 7（触摸板）/ rfkill / xinput |
| 触摸板开关 | ✅ 高 | `switch set touchpad` | PixArt HID feature report 7（已实测） |
| 机型信息/预设 | ✅ 高 | `info` | models.json + dmi（GS5AG0O 暂无精确条目） |
| GPU 功耗上限 | ⚠️ 中 | `gpu power-limit` | sudo nvidia-smi；驱动须支持 `-pl`，本机不支持 |
| 风扇曲线 | ✅ 已实测 | `fan curve` | EC RAM 96 字节表；GS5AG0O 已验证，需 `OPENREVO_ALLOW_FAN_TABLE=1` |
| 键盘四分区 | ⚠️ 低 | `rgb four-zone` | 未实现（暂缓，仅四分区机型） |
| 显卡模式切换 | ⚠️ 中 | `gpu mode` | envycontrol，重启生效 |
| 全局热键 | ⏸ 搁置 | `daemon` | 仅 evdev 事件监听并打印动作名；动作待需求明确 |
| 模式切换按钮 | ✅ 已实现 | `revo daemon` | WMI 热键 `KEY_F14`（184）循环 office/balance/turbo；Q-Key LED 需 root |
| 裸 EC 读写 | ⚠️ 中 | `raw-ec` | acpi_call / ec_sys；危险，需 --yes 确认 |

---

## 3. 架构设计

```
revo-cli/
├── Cargo.toml
├── README.md
├── PLAN.md
└── src/
    ├── main.rs          # 入口：解析参数并分发子命令
    ├── cli.rs           # 命令行定义（clap derive）
    ├── state.rs         # AppState：配置持久化（XDG）+ 硬件句柄
    ├── output.rs        # 统一输出（人类可读 / JSON / 错误码）
    ├── hal/             # Linux 硬件抽象层（零 GUI / clap 依赖）
    │   ├── mod.rs
    │   ├── ec.rs        # acpi_call 优先（16 位地址）+ ec_sys/bank 后备
    │   ├── ec_rgb.rs    # EC 单区灯控
    │   ├── fan.rs       # EC RAM 风扇表
    │   ├── hwmon.rs     # 温度 / 风扇 / 频率 / RAPL 采样
    │   ├── sysfs.rs     # 电池 / 背光 / platform_profile
    │   ├── gpu.rs       # nvidia-smi 遥测与功耗
    │   ├── gpumode.rs   # envycontrol
    │   ├── hotkeys.rs   # evdev（daemon 全局热键）
    │   ├── display.rs   # 亮度 / 刷新率 / 翻转
    │   ├── registry.rs  # EC 寄存器表
    │   ├── modeldb.rs   # 机型库
    │   ├── rgb.rs       # ITE hidraw 灯控
    │   ├── touchpad.rs  # PixArt HID feature report 7 触摸板开关
    │   └── elevate.rs   # CLI 同步提权（sudo）
    └── commands/        # 子命令实现
        ├── mod.rs
        ├── status.rs
        ├── info.rs
        ├── mode.rs
        ├── cpu.rs
        ├── battery.rs
        ├── display.rs
        ├── fan.rs
        ├── rgb.rs
        ├── gpu.rs
        ├── switch.rs
        ├── raw_ec.rs
        ├── daemon.rs    # 周期遥测 + 热键守护
        └── completions.rs
```

### 设计原则

1. **hal 层只负责硬件**：不依赖 Tauri / clap，只做「读取 / 写入硬件 + 返回结果」，
   便于单测与复用。
2. **commands 层只做编排**：解析参数 → 调用 hal → 格式化输出 → 设置进程退出码。
3. **输出双格式**：默认人类可读；`--json` 输出机器可读 JSON，方便脚本调用。
4. **危险操作显式确认**：裸 EC 写、GPU 功耗上限等必须经 `--yes` 或交互确认。
5. **提权策略**：优先使用免密通道（sysfs 组权限）；必须 root 的操作通过 sudo 执行，
   并给出清晰的失败提示与 sudoers 建议。

---

## 4. 工作分解（WBS）

### 阶段 0：骨架与基建 ✅
- [x] `cargo init`、`clap` 依赖、目录骨架
- [x] `state.rs` 配置持久化（XDG，`~/.config/revo-cli/config.json`）
- [x] `output.rs` 统一输出与错误码约定
- [x] `hal/` 从 Linux 移植版提炼（零 Tauri 依赖）

### 阶段 1：只读能力优先 ✅
- [x] `status` 遥测总览（真机验证：温度/风扇/GPU/电池）
- [x] `info` 机型库 / 预设查询（真机验证：极光 Pro GS5AG0O）
- [x] `hal::hwmon`、`hal::sysfs`、`hal::gpu`（读路径）

### 阶段 2：常用写操作 ✅（mode / cpu / battery / display 已实测）
- [x] `mode` 功耗模式
- [x] `battery` 阈值
- [x] `display` 亮度 / 刷新率 / 翻转
- [x] `cpu` PL1/PL2（RAPL / ryzenadj 路由）
- [x] `fan boost`

### 阶段 3：灯效与风扇 ✅（RGB 单区 / fan boost / fan curve 均已实测）
- [x] `rgb single-zone`（EC / hidraw 双通道路由）
- [x] `fan curve`（EC 风扇表，含 bank 未配置时拒绝写入 + --dry-run）
- [ ] `rgb four-zone`（暂缓，仅四分区机型）

### 阶段 4：GPU 与高级 / 危险操作 ✅（switch / raw-ec 部分实测；gpu mode 命令已通、待重启；power-limit 驱动不支持）
- [x] `gpu power-limit`（sudo nvidia-smi，读回校验）
- [x] `gpu mode`（envycontrol）
- [x] `raw-ec read/write`（--yes 保护，已冒烟验证拒绝路径）
- [x] `switch`（Wi-Fi / 蓝牙 / 触控板 / Win 键 / 摄像头）

### 阶段 5：打磨与发布 ✅（主体完成）
- [x] `--json` 输出全覆盖
- [x] `daemon` 模式（遥测推送 + evdev 全局热键）
- [x] 安装脚本 + Arch PKGBUILD（简化为单二进制，无前端构建）
- [x] README 用法文档、`--help` 完善
- [x] 冒烟测试清单与实机验证记录（docs/SMOKE.md）
- [x] man page（man/revo.1）+ shell 补全（`revo completions`，基于 clap_complete）

### 阶段 6：ACPI EC 后端与 Uniwill 协议适配 ✅（2026-12-25）
- [x] 确认 GS5AG0O EC 指纹与 GM5AG0O 一致：`0x0740=0x10`、`0x073C=0x01`、`0x0766=0x94`
- [x] 新增 `acpi_call` EC 后端（`\_SB.INOU.ECRR/ECRW`），无需 bank 寄存器
- [x] 按 uni-4-linux 协议重写单区 RGB 灯控（实测生效）
- [x] `fan boost` 改为 `0x0751` bit `0x40` 读-改-写（实测 `0xA0 ↔ 0xE0`）
- [x] 触摸板改用 PixArt HID feature report 7（实测生效）
- [x] 摄像头 / Win 键 EC 开关（实测生效）
- [x] 模式切换按钮：`e078 → KEY_PROG4` 映射 + `daemon` 的 `mode_cycle` 动作
- [x] `fan curve` 写入/释放与 `battery limit` 的 EC 实测
- [ ] T10 全局热键动作（需求未明确，搁置）

---

## 5. 里程碑

| 里程碑 | 交付物 | 验收标准 |
| :--- | :--- | :--- |
| M1 | 骨架 + 只读命令 | `revo status`、`revo info` 可运行，能输出真实读数 |
| M2 | 常用写命令 | `mode/battery/display/cpu` 可运行，错误处理清晰 |
| M3 | 灯效 + 风扇 | `rgb`/`fan` 可运行，EC 不可用或协议未验证时安全拒绝 |
| M4 | GPU + 裸 EC | `gpu`/`raw-ec` 可运行，危险操作有 --yes 保护 |
| M5 | 发布就绪 ✅ | 单二进制（约 1.3 MB）、--json 覆盖、PKGBUILD、文档齐全 |

---

## 6. 风险与对策

| 风险 | 等级 | 对策 |
| :--- | :--- | :--- |
| 剩余未验证写路径（fan curve / battery limit / GPU mode） | 中 | 读路径优先验证；写操作默认安全拒绝，并保留清晰报错与回退 |
| EC 写错寄存器导致硬件损坏 | 高 | 寄存器范围断言 + 黑名单 + `--yes` 确认 + 只读探测 |
| 风扇 RAM 表协议机型相关 | 中 | 已在 GS5AG0O 验证；仍保留 `OPENREVO_ALLOW_FAN_TABLE=1` 显式门控 |
| EC 协议跨机型差异 | 中 | 以 EC 指纹确认兼容；acpi_call 需 root；保留 ec_sys/bank 后备与安全拒绝 |
| 提权体验（sudo 缓存 / 终端） | 中 | CLI 运行于终端，失败时给出清晰的 sudo 与 sudoers 指引 |
| 与上游的协议与许可边界 | 中 | 保留 GPL-3.0 与版权声明；README 明示来源与独立性 |
| 屏幕刷新 / 翻转仅支持 X11 | 低 | 检测会话类型，Wayland 下明确提示「不可用」 |

---

## 7. 决策记录

- **2026-12-25**：立项。定位为独立个人项目，与上游在工程与发布上切断；技术栈选用
  clap + Rust；删除全部 GUI 资产；按「只读优先」分阶段推进。
- **2026-12-25**：完成实现。HAL 从 Linux 移植版提炼（零 Tauri 依赖），新增 daemon
  模式；GPU 功耗字段改为 f64 并做物理合理性钳制；灯效状态持久化。
- **2026-12-25**：发布准备。提交 Cargo.lock（支持 `--locked` 可复现构建）、PKGBUILD、
  安装脚本与冒烟清单；写路径实机验证列为后续任务。
- **2026-12-25**：完成 root 实测与 ACPI EC 后端接入。确认 GS5AG0O 的 EC 指纹与 GM5AG0O
  一致（project `0x10`、keyboard `0x01`、support `0x94`），改用 `acpi_call` 的
  `\_SB.INOU.ECRR/ECRW` 访问 16 位地址；单区灯效、fan boost、触摸板 HID、摄像头/Win 键实测通过。
  本机 GPU 驱动不支持 `nvidia-smi -pl`；T10 热键搁置，T11 安装卸载未测试。
