# revo-cli 冒烟测试清单

> 用于在真机或新环境快速验证功能是否可用。每个命令标注了预期结果与所需条件。

## 前置检查

```bash
# 工具链
cargo build --release --locked

# 环境信息（反馈问题时也附上这些）
uname -r
cat /sys/class/dmi/id/product_name
cat /sys/class/dmi/id/board_name
```

## 1. 只读（无需特殊权限，全部应能直接运行）

| 命令 | 预期 | 说明 |
| :--- | :--- | :--- |
| `revo status` | 输出 CPU/GPU/风扇/电池/显示器读数 | CPU 功耗前两次采样间有 220ms 等待 |
| `revo info` | 输出机型库匹配、EC 寄存器数、`ec_backend` / 通道可用性 | 非 root 或未加载 acpi_call/ec_sys 时 `ec_available: false` 属正常 |
| `revo battery get` | 电量、状态、AC 在线、充电上限 | 无阈值节点时 `charge_limit` 回退到配置值 |
| `revo cpu get` | Intel 显示 RAPL PL1/PL2；AMD 显示提示 | 本机实测 PL1=PL2=95W |
| `revo mode get` | 配置模式 + platform_profile + 可用选择 | 未装 power-profiles-daemon 时 choices 为空 |
| `revo display get` | 亮度、刷新率、显示器列表 | Wayland 下刷新率仅显示 60 |
| `revo gpu status` | NVIDIA 名称/温度/功耗/功耗范围 + envycontrol | 无独显时 `present: false` |
| `revo fan status` | EC 可用性、`ec_backend`、表可访问性 | ACPI 后端或 ec_sys/bank 可用时能读取寄存器 |
| `revo rgb info` | hidraw 检测 + EC 可用性 | 多数同方模具走 EC 通道 |
| `revo switch get` | Wi-Fi/蓝牙/触控板/Win 键/摄像头状态 | 读取无权限要求 |

## 2. 写操作（部分需权限/通道）

| 命令 | 所需条件 | 预期 |
| :--- | :--- | :--- |
| `revo mode set balance` | power-profiles-daemon 或 platform_profile 或 EC | 切到均衡模式 |
| `revo battery limit 80` | 内核 charge_control_end_threshold 或 EC | 充电上限设为 80% |
| `revo display brightness 50` | backlight 节点可写 | 亮度调到 50% |
| `revo cpu set 45 75` | Intel: root+RAPL 可写；AMD: ryzenadj | PL1=45W PL2=75W |
| `revo fan boost on` | root + acpi_call/ec_sys 或 hwmon pwm 可写 | 强冷开启（EC `0x0751` bit `0x40`） |
| `revo fan curve dry.json --dry-run` | 无（仅校验） | 打印 16 档表快照 |
| `revo fan curve dry.json` | root + EC；ACPI 后端需 `OPENREVO_ALLOW_FAN_TABLE=1` | 写入风扇表（协议待验证） |
| `revo rgb single-zone ff2d55` | root + acpi_call/ec_sys 或 hidraw | 键盘灯变红 |
| `revo gpu power-limit 120 --yes` | root/sudo + nvidia-smi，驱动须支持 `-pl` | 功耗上限 120W；不支持时明确报错 |
| `revo gpu mode hybrid --yes` | envycontrol + root | 请求切混合模式（重启生效） |
| `revo switch set win-key off` | EC 可写 | 锁定 Win 键 |
| `revo switch set touchpad off` | /dev/hidraw root 权限 | 触摸板关闭（HID report 7） |
| `revo switch set camera off` | EC 可写（ACPI） | 摄像头关闭 |
| `revo raw-ec read 0x0740` | root + acpi_call 或 ec_sys/bank | 读回寄存器值（GS5AG0O 期望 0x10） |
| `revo raw-ec write 0x4F 1 --yes` | root + acpi_call 或 ec_sys write_support=1 | 写入寄存器 |

## 3. 安全拒绝路径（必须验证）

| 命令 | 预期 |
| :--- | :--- |
| `revo raw-ec write 0x4F 1`（无 `--yes`） | 交互询问，输入 n 后退出码 1，提示「已取消」 |
| `revo raw-ec read 0x4F`（无 EC 权限 / acpi_call 不可用） | 退出码 1，明确提示需 acpi_call 或 ec_sys/bank |
| `revo fan curve curve.json`（无 EC 权限或未设门控） | 退出码 1，明确拒绝写入，不盲写 |
| `revo gpu power-limit 120`（无 root） | 退出码 1，给出 sudo 指引 |

## 3.5 daemon 模式

| 命令 | 预期 |
| :--- | :--- |
| `timeout 4 revo daemon` | 每 2 秒一行遥测摘要，4 秒后超时退出 |
| `timeout 4 revo --json daemon` | 每 2 秒一行 JSON，可用 `head -1 \| python3 -m json.tool` 解析 |

## 4. JSON 模式

```bash
revo --json status | python3 -m json.tool   # 应能成功解析
revo --json info | python3 -m json.tool
```

## 已实机验证（2026-12-25）

设备：机械革命 极光 Pro GS5AG0O（Intel i5-12450H + RTX 3060 Laptop）
- ✅ 全部只读命令返回真实数据（CPU 温度/占用、风扇 RPM、GPU 遥测、RAPL PL1/PL2=95W、机型库匹配）
- ✅ 危险操作 `--yes`/交互确认路径（三种失败场景退出码均为 1）
- ✅ `daemon` 文本与 `--json` 流式输出正常，JSON 可被 `python3 -m json.tool` 解析
- ✅ GPU 功耗字段 f64 取整 + 物理钳制后读数稳定（12.3~12.4W，异常尖峰归零）
- ⏳ 写操作（EC/风扇/灯效/GPU 功耗）因缺 ec_sys 权限未验证

### 按 docs/TESTING.md 复测（2026-12-25）

完整记录见 [TEST-REPORT-2026-12-25.md](TEST-REPORT-2026-12-25.md)。

- ✅ 帮助/版本、只读 10 项、JSON 输出与安全拒绝路径全部通过
- ✅ `mode set` 经 power-profiles-daemon 实际切换成功（balance ↔ office），测试后已恢复
- ✅ `fan curve --dry-run` 校验并输出 16 档表快照
- ⚠️ `daemon | head -1` 时触发 broken pipe panic（首行 JSON 仍可解析）
- ⚠️ 观察到 GPU `power_w` 偶发 752.7W 读数（随后恢复 12.2~12.4W）；`battery limit` 失败后仍把配置值写成 80
- ⏳ 其余写操作（亮度/CPU/GPU 功耗/灯效/raw-ec/风扇写入）因缺少 root、EC、hidraw 与 envycontrol 权限/通道，仅验证了安全拒绝路径
- 后续修复与复验见 [TEST-REPORT-2026-12-25.md](TEST-REPORT-2026-12-25.md) 第 12 节：broken pipe、CPU 浮点噪声、battery 配置副作用、GPU 功耗钳制与 `power_limit_w` 回退

### ACPI EC 后端与键盘灯验证（2026-12-25）

- ✅ `acpi_call` 可用；`revo info` 报告 `ec_backend: acpi`、`ec_available: true`、`ec_writable: true`
- ✅ EC 指纹与 GM5AG0O 一致：`0x0740=0x10`、`0x073C=0x01`、`0x0766=0x94`
- ✅ `rgb single-zone ff2d55 --brightness 3`、`rgb rainbow`、`rgb off` 在 GS5AG0O 上实测生效
- ✅ `fan boost on/off` 实测切换 `0x0751` 的 bit `0x40`（`0xA0 ↔ 0xE0`）
- ✅ `switch set camera off/on`、`switch set win-key off/on` 经 EC 实测成功
- ✅ 触摸板切换已改用 PixArt HID feature report 7（`src/hal/touchpad.rs`），待 root 实测
- ✅ 模式切换按钮经 `Uniwill WMI hotkeys` 上报 `KEY_F14 (184)`，循环 office/balance/turbo 生效；Q-Key LED 随模式变化（需 root）
- ✅ `battery limit`：80% → EC `0x07B9=0x50 / 0x07D0=0x4B / 0x07A6=0x11`，恢复 100% → `0x64 / 0x5F / 0x01`，`0x0770=0xFF`
- ✅ `display brightness 50`：`brightness_pct: 50`（背光 48000），已恢复 100%
- ✅ `mode set custom`：EC `0x07AB=0x10`、`0x0726=0x80`、`0x0727=0x40`（白色 Q-Key LED 覆盖），已恢复 office
- ✅ `gpu mode hybrid --yes`：envycontrol 已安装，命令成功；`gpu status` 显示 `current_mode: hybrid`（需重启生效）
- ✅ `fan curve` 真实写入：`0x0F5F=0xC8`、`0x0F00=0x00`、`0x0F01=0x1E`、`0x0F20=0x00`、`0x0F21=0x28`；`fan release` 后 `0x07C6=0x00`
- 详见 [TEST-REPORT-2026-12-25.md](TEST-REPORT-2026-12-25.md) 第 15 节
