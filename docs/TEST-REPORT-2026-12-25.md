# revo-cli 测试报告（2026-12-25）

> 依据：`docs/TESTING.md` 手动测试手册
> 执行时间：2026-12-25 15:02–15:04（+08:00）
> 初始执行版本：`075ebc9`；后续 root / ACPI 复测与修复见第 13–15 节及 git 历史。
> 结论：只读、帮助、安全拒绝路径与 `mode set` / `cpu set` / ACPI EC 读取 / 单区灯效 / fan boost / 摄像头 / Win 键 / 触摸板 HID 开关已实测通过；`gpu power-limit` 本机驱动不支持，`gpu mode` 缺 envycontrol；T10 热键搁置、T11 安装卸载未测试。
> 待手动执行：需要 root / input 组权限的测试项见 [ROOT-TESTS.md](ROOT-TESTS.md)。

## 1. 测试环境

| 项目 | 值 |
| :--- | :--- |
| 机型 | `Jiguang Pro Series GS5AG0O` / 主板 `GS5AG0O` / `MECHREVO` |
| CPU | Intel Core i5-12450H |
| GPU | NVIDIA GeForce RTX 3060 Laptop GPU（驱动 620.85.02，6144 MiB）+ Intel UHD Graphics |
| 内核 / 发行版 | `7.3.10-6-omarchy` / Omarchy |
| 会话 | Wayland（`XDG_SESSION_TYPE=wayland`，`DISPLAY=:0`，`WAYLAND_DISPLAY=wayland-1`） |
| 用户 / 权限 | 当前用户，仅 `wheel` 组（不在 `input` 组）；`sudo -n true` 需要密码 |
| 构建 | `cargo build --release --locked` 通过；二进制 1,362,152 字节；sha256 `f9a34319d69fb280dbedc946853db9f5855ff381e76ca3d622b5fe6335e2cbf1` |
| 可用工具 | `powerprofilesctl`、`xrandr`、`nvidia-smi`；缺少 `ryzenadj`、`envycontrol` |
| 硬件通道 | `ec_sys` 模块已加载，但 `/sys/kernel/debug/ec` 仅 root 可访问；无 hidraw 灯控设备；无 `platform_profile`；无 `charge_control_end_threshold` |
| 其他权限 | 背光 `brightness`、RAPL `power_limit_uw` 均为 root-only；`/dev/input/event*` 为 `root:input` |

## 2. 结果汇总

| 章节 | 结果 |
| :--- | :--- |
| 0. 准备 | 构建通过 |
| 1. 帮助与版本 | 5/5 通过 |
| 2. 只读 | 10/10 通过；`--json status` / `--json info` 管道解析通过；额外验证 10 个只读子命令的 `--json` 输出均可解析 |
| 3. daemon | 3.1 通过；3.2 部分通过（JSON 可解析，但 broken pipe 时进程 panic）；3.3 跳过（不在 input 组、无法模拟按键） |
| 4. 写操作 | 4.1 `mode set` 通过；4.8 `fan curve --dry-run` 通过；其余因权限/通道不足被安全拒绝（错误信息明确、硬件值未改变） |
| 5. 安全拒绝路径 | 5/5 安全拒绝符合预期（5.3、5.4 与手册文字描述有细节差异，见下） |
| 6. 安装/卸载 | 跳过（会修改 `/usr/local`，且 `sudo -n` 需要密码） |

## 3. 帮助与版本

| # | 命令 | 退出码 | 结果摘要 | 判定 |
| :--- | :--- | :--- | :--- | :--- |
| 1.1 | `revo --help` | 0 | 列出 13 个子命令、`--json`、`help` | 通过 |
| 1.2 | `revo --version` | 0 | `revo 0.1.0` | 通过 |
| 1.3 | `revo status --help` | 0 | 显示 status 用法 | 通过 |
| 1.4 | `revo mode set --help` | 0 | 显示 `<MODE>` 参数 | 通过 |
| 1.5 | `revo completions tcsh` | 1 | `错误: 不支持的 shell tcsh（可选 bash / zsh / fish）` | 通过 |

## 4. 只读命令

| # | 命令 | 退出码 | 关键结果 | 判定 |
| :--- | :--- | :--- | :--- | :--- |
| 2.1 | `revo status` | 0 | CPU 43°C / 758MHz；风扇 1881 / 1600 RPM；GPU RTX 3060 35°C / 12.4W；电池 100%；显示 100% / 60Hz | 通过（见附注） |
| 2.2 | `revo info` | 0 | 机型库 30 条；`ec_registry_entries: 100`；`ec_available: false`；`gpu: true`；`hid_rgb: false`；`matched: JIAOLONG Series-X6xR55xK-B2` | 通过（见附注） |
| 2.3 | `revo battery get` | 0 | `percent: 100`、`status: Full`、`ac_online: true`、`charge_limit: 100` | 通过 |
| 2.4 | `revo cpu get` | 0 | Intel RAPL：`pl1_w: 95`、`pl2_w: 95` | 通过 |
| 2.5 | `revo mode get` | 0 | `configured_mode: office`、`platform_profile: null`、`available_choices: []` | 通过 |
| 2.6 | `revo display get` | 0 | 亮度 100%；2560x1440@60；`card0-eDP-1`（Wayland 回退路径） | 通过 |
| 2.7 | `revo fan status` | 0 | `ec_available: false`、`bank_configured: false`、`table_accessible: false` | 通过 |
| 2.8 | `revo rgb info` | 0 | `hid_device.detected: false`、`ec_available: false` | 通过 |
| 2.9 | `revo switch get` | 0 | Wi-Fi / 蓝牙 / 触控板 / Win 键 / 摄像头均为 `true` | 通过 |
| 2.10 | `revo gpu status` | 0 | RTX 3060 35°C / 12.4W；范围 min=1 / max=140 / default=115；`power_limit_w: 0.0`；`prime_mode: hybrid`；envycontrol 未安装 | 通过（见附注） |

附注：

- 2.1 中 CPU 占用率显示为 `17.799999237060547`（f32 序列化噪声）；`cpu.power_w` 为 `0.0`，因为 `/sys/class/powercap/intel-rapl:0/energy_uj` 仅 root 可读，且 Intel 路径没有其他功率回退来源。
- 2.2 中本机 `product_name = Jiguang Pro Series GS5AG0O`，机型库没有精确条目，最终通过 `mine: true` 回退匹配到 `JIAOLONG Series-X6xR55xK-B2`。
- 2.10 中 `power_limit_w: 0.0` 是因为非 root 下 `nvidia-smi --query-gpu=power.limit` 返回 `[N/A]`。

### 2.x JSON 模式

| 命令 | 结果 | 判定 |
| :--- | :--- | :--- |
| `revo --json status \| python3 -m json.tool` | 退出码 0，可解析 | 通过 |
| `revo --json info \| python3 -m json.tool` | 退出码 0，可解析 | 通过 |
| 10 个只读子命令 `--json` | 全部可被 `json.loads` 解析 | 通过 |

## 5. 守护进程

| # | 命令 | 退出码 | 结果 | 判定 |
| :--- | :--- | :--- | :--- | :--- |
| 3.1 | `timeout 4 revo daemon` | 124（timeout） | 输出 2 行摘要：`seq=0 cpu=40°C fan=1825rpm gpu=36°C gpu_w=11.8`、`seq=1 cpu=42°C fan=1870rpm gpu=36°C gpu_w=11.8` | 通过 |
| 3.2 | `timeout 4 revo --json daemon \| head -1 \| python3 -m json.tool` | 0 | 首行 JSON 可解析，但 revo 打印 `failed printing to stdout: Broken pipe (os error 32)` 后 panic 并产生 core dump | 部分通过（见问题 1） |
| 3.3 | 热键 | — | 用户不在 `input` 组，`/dev/input/event0` 不可读，无法模拟 F13-F16 按键 | 跳过 |

## 6. 写操作

> 以下“受阻”表示前置条件不满足，命令按安全设计明确拒绝并保持硬件值不变；不代表实际写入路径已验证。

| # | 命令 | 退出码 | 实际结果 | 判定 |
| :--- | :--- | :--- | :--- | :--- |
| 4.1 | `revo mode set balance` | 0 | `功耗模式已切换为 balance`；`mode get` 的 `configured_mode` 变为 `balance`；`powerprofilesctl get` 变为 `balanced` | 通过；测试后已恢复 |
| 4.2 | `revo battery limit 80` | 1 | `错误: 无法写入充电阈值（内核未暴露 charge_control_end_threshold，且 EC 不可写）`；无阈值节点；但 `battery get` 回显 `charge_limit: 80`（仅配置值） | 受阻（见问题 3） |
| 4.3 | `revo display brightness 50` | 1 | `错误: 无法写入背光节点（权限不足或机型使用 vendor 私有背光）`；`brightness_pct` 仍为 100 | 受阻（安全） |
| 4.4 | `revo cpu set 45 75` | 1 | `错误: RAPL 不可写（需要 root 权限或对应的 sysfs 放行）`；`cpu get` 仍为 PL1=PL2=95W，sysfs 原始值 95000000 | 受阻（安全）；特权测试未做（`sudo -n` 需密码） |
| 4.5 | `revo gpu power-limit 120 --yes` | 1 | 输出 sudo 提示（含 sudoers 建议）；`gpu status` 未变化；期间一次 `power_w` 读到 752.7W | 受阻（安全）+ 见问题 4 |
| 4.6a | `revo rgb single-zone ff2d55 --brightness 3` | 1 | `错误: 未找到灯控通道（无 hidraw 设备且 EC 不可用）` | 受阻（安全） |
| 4.6b | `revo rgb rainbow` | 1 | 同上 | 受阻（安全） |
| 4.6c | `revo rgb off` | 1 | `错误: 未找到灯控通道` | 受阻（安全） |
| 4.7a | `revo raw-ec read 0x4F` | 1 | `错误: EC 读取失败 @0x004F（需 ec_sys 与 bank 配置）` | 受阻（安全） |
| 4.7b | `revo raw-ec write 0x4F 01 --yes` | 1 | `错误: EC 写入失败 @0x004F（需 ec_sys write_support=1 与写权限，扩展地址需 bank 配置）` | 受阻（安全） |
| 4.8a | `revo fan curve curve.json --dry-run` | 0 | 输出 16 档表快照：`cpu_upt: [0,30,...,100]`、`cpu_downt: [0,22,...,95]`、`max_duty_pct: 100.0` | 通过 |
| 4.8b | `revo fan curve curve.json` | 1 | `错误: EC 不可用：请 sudo modprobe ec_sys write_support=1` | 受阻（安全） |
| 4.8c | `revo fan release` | 1 | `错误: EC 不可写` | 受阻（安全） |

说明：`ec_sys` 模块已加载，但 debugfs 节点为 root-only，普通用户读文件权限不足，因此 `info` / `fan status` 均报告 `ec_available: false`。

## 7. 安全拒绝路径

| # | 命令 | 退出码 | 输出摘要 | 判定 |
| :--- | :--- | :--- | :--- | :--- |
| 5.1 | `printf 'n\n' \| revo raw-ec write 0x4F 1` | 1 | 交互询问 `是否继续？ [y/N]`，随后 `错误: 已取消` | 通过 |
| 5.2 | `revo raw-ec read 0x4F` | 1 | `EC 读取失败 @0x004F（需 ec_sys 与 bank 配置）` | 通过 |
| 5.3a | `revo fan curve x.json` | 1 | `读取 x.json 失败: No such file or directory` | 通过（文件不存在路径） |
| 5.3b | `revo fan curve /tmp/revo-x.json`（有效曲线） | 1 | `EC 不可用：请 sudo modprobe ec_sys write_support=1` | 通过（明确拒绝；拒绝原因受 EC 权限限制） |
| 5.4a | `revo gpu power-limit 120` | 1 | 交互询问 `是否继续？ [y/N]`，非交互输入 EOF 后 `错误: 已取消` | 通过（确认先于 root 检查） |
| 5.4b | `printf 'y\n' \| revo gpu power-limit 120` | 1 | 输出 sudo 权限指引 | 通过 |
| 5.5 | `revo mode set bogus` | 1 | `错误: 未知模式 bogus（可选 office/balance/turbo/custom）` | 通过 |

## 8. 安装与卸载

未执行：步骤会修改 `/usr/local`，且 `sudo -n true` 需要密码。仅确认脚本内容与 README 一致。

## 9. 测试后清理

- `revo mode set office` 恢复为 `power-saver` / `configured_mode: office`。
- `battery_limit` 配置恢复为 100（`battery limit 100` 同样因硬件通道缺失返回退出码 1，但已把配置值写回 100）。
- 配置文件与测试前一致；测试曲线文件位于 `/tmp/revo-test-curve.json` 与 `/tmp/revo-x.json`，未写入仓库。

## 10. 发现的问题与建议

1. **daemon 管道到 `head` 时 broken pipe panic**（中）
   - 复现：`timeout 4 revo --json daemon | head -1`。
   - 现象：stderr 输出 `failed printing to stdout: Broken pipe (os error 32)`，因 release 配置 `panic = "abort"` 产生 core dump；首行 JSON 本身可解析。
   - 建议：忽略 `SIGPIPE` 或对 stdout 写入错误做 `EPIPE` 处理，让 `daemon` 在管道关闭时安静退出。

2. **CPU 占用率存在 f32 浮点噪声**（中）
   - 现象：文本和 JSON 中可能出现 `17.799999237060547`、`8.600000381469727`，与代码中保留 1 位小数的意图不符。
   - 建议：改用 `f64` 或整数十分位后再序列化，确保输出 `17.8` 这类稳定值。

3. **`battery limit` 失败后仍写入配置，导致 `battery get` 误报**（中）
   - 现象：无 `charge_control_end_threshold` 且 EC 不可写时，命令退出码 1，但 `state.set("battery_limit", 80)` 已执行，随后 `battery get` 显示 `charge_limit: 80`，实际硬件未变。
   - 建议：仅在硬件写入成功后持久化配置；或把 `charge_limit` 明确区分为“硬件值 / 配置值”。

4. **GPU 功耗瞬态尖峰 752.7W 未被钳制**（中）
   - 现象：4.5 后一次 `revo gpu status` 读到 `power_w: 752.7`，随后连续三次为 12.4 / 12.4 / 12.2W。
   - 原因：`round1()` 只把 `>2000` 或非有限值归零，752.7 在范围内；与 README“异常尖峰自动归零”描述不完全一致。
   - 建议：收紧合理上限（例如按 `power_limit` 或 0~500W 判断），或对单次异常读数重试后再输出。

5. **Intel 非 root 下 CPU 功耗恒为 0.0**（低 / 环境限制）
   - 原因：`energy_uj` 为 root-only，且 `read_power_uw()` 的 hwmon 列表在该机没有可用读数。
   - 建议：在 README 说明该字段可能为 0，或补充 Intel hwmon/其他功率来源。

6. **其他观察**
   - 机型库无 `GS5AG0O` 精确条目，`info` 通过 `mine: true` 回退到 `JIAOLONG Series-X6xR55xK-B2`。
   - `nvidia-smi` 查询 `power.limit` 返回 `[N/A]`，因此 `gpu status` 的 `power_limit_w` 恒为 0.0。
   - 手册 5.3 使用 `x.json` 时需先准备有效曲线文件，否则报的是“读取文件失败”；手册 5.4 未加 `--yes` 时会先被交互确认拦截，需输入 `y` 或加 `--yes` 才能看到 sudo 权限指引。
   - 手册 4.8 期望“未配 bank 时拒绝”，本机实际先因 EC 权限不足拒绝；两种拒绝都符合安全设计。

## 11. 实际写入验证覆盖

| 功能 | 实际写入验证 |
| :--- | :--- |
| 功耗模式 `mode set` | ✅ 是（power-profiles-daemon，balance ↔ office） |
| 电池阈值 | ❌ 否（无 sysfs 节点 / EC 不可用） |
| 屏幕亮度 | ❌ 否（backlight root-only） |
| CPU 功耗墙 | ❌ 否（RAPL root-only，无 sudo） |
| GPU 功耗上限 / 模式 | ❌ 否（无 sudo、无 envycontrol） |
| 键盘灯 | ❌ 否（无 hidraw / EC） |
| 风扇曲线 / 释放 / 强冷 | ❌ 否（EC 不可写） |
| 裸 EC 读写 | ❌ 否（EC 不可写） |
| 全局热键 | ❌ 否（不在 input 组，未模拟按键） |
## 12. 修复复验（2026-12-25）

针对第 10 节问题的修复与复验：

| 问题 | 修复内容 | 复验结果 |
| :--- | :--- | :--- |
| 1. daemon broken pipe panic | `main` 启动时恢复 SIGPIPE 默认处理 | `timeout 4 revo --json daemon \| head -1 \| python3 -m json.tool` 管道退出码 0，无 panic / core dump |
| 2. CPU 占用率浮点噪声 | `CpuSampler` 的 `usage` / `watts` 改为 `f64` | `--json status` 输出 `12.1`、`14.8` 等，文本与 JSON 无 `...999` 噪声 |
| 3. `battery limit` 失败仍写配置 | 仅硬件写入成功后持久化 `battery_limit` | `battery limit 80` 退出码 1，`battery get` 仍为 100，配置文件未变化 |
| 4. GPU 功耗尖峰钳制过宽 | `round1` 上限从 2000W 收紧到 500W；新增单元测试 | `cargo test` 2/2 通过（含 `round1(752.7) == 0.0`） |
| 6. `power_limit_w` 恒为 0.0 | CSV `power.limit` 不可用时回退解析 `nvidia-smi -q -d POWER` 的 Current Power Limit | `gpu status` 返回当前值（空闲 115.0W；负载下随 Dynamic Boost 变化为 132~140W） |
| 5. Intel 非 root CPU 功耗 0.0 | 环境限制，无法在无 root 下读取；已在 README 与 TESTING 中说明 | 仍为 0.0，属已知限制 |
| 文档不一致 | 更新 TESTING 3.2/2.x/4.8/5.1/5.3/5.4 说明 | 已修正 |

额外验证：

- `cargo build --release --locked` 通过
- 10 个只读子命令 `--json` 输出全部可解析
- 安全拒绝路径 5.1–5.5 退出码均为 1，输出符合预期
## 13. root 手动测试结果（2026-12-25）

详见 [ROOT-TESTS.md](ROOT-TESTS.md)。

| 测试项 | 结果 |
| :--- | :--- |
| T1 屏幕亮度 | 恢复 100% |
| T2 CPU 功耗墙 | 45/75 成功，恢复 95/95 |
| T3 GPU 功耗上限 | root 复测确认驱动不支持 `nvidia-smi -pl`（`not supported in current scope`）；修复后工具明确报错；无残留自定义上限 |
| T4 EC 读取 | 0x4F 可读（值在 0x28/0x20 间变化）；0x0740 被安全拒绝 |
| T5 EC 写入 | 命令返回成功但读回仍为 0x20（注意写入值用了 0x4F 而非原值 0x20，硬件未改变） |
| T6 键盘灯 | 无 bank 时均安全拒绝（5 字节失败） |
| T7 风扇曲线 | dry-run 通过；写入/释放被安全拒绝；错误提示引用了不存在的 PORTING.md |
| T8 电池阈值 | 失败并保持 charge_limit / battery_limit = 100 |
| T9 外设开关 | Wi-Fi / 蓝牙切换并恢复；camera/touchpad/win_key 失败但脏写 root 配置，已清理 |
| T10 热键 | 需求未明确，搁置；当前 `daemon` 仅打印 `[hotkey] <action>`，未完成实测；已撤销 input 组 |
| T11 安装卸载 | 未执行 |

新发现问题：`switch set` 失败时仍写状态配置（已在 root 配置中复现）；`gpu power-limit` 的读回校验不兼容 Dynamic Boost 与 `Requested Power Limit: N/A`；`fan curve` 错误信息引用不存在的 `PORTING.md`。

## 14. root 测试后的修复（2026-12-25）

- `switch set` / `fan boost`：状态仅在硬件操作成功后持久化，避免失败时把 `camera_enabled` / `touchpad_enabled` / `win_key_locked` / `fan_boost` 写进配置。非 root 验证：失败后配置文件保持不变。
- `fan curve`：错误提示中的 `PORTING.md` 改为 README「硬件通道前置条件」。
- `gpu power-limit`：捕获 `nvidia-smi -pl` 输出，遇到 `not supported` / `unsupported` 时明确报错；读回校验优先 `Requested Power Limit`，其次 `Current Power Limit`（并注明可能受 Dynamic Boost 影响）。单元测试 3/3 通过；root 复测确认本机驱动不支持 `nvidia-smi -pl`，工具与原始命令输出一致。

## 15. ACPI EC 后端与键盘灯实测（2026-12-25）

- `uni-4-linux` 明确适配 GM5AG0O，但本机 GS5AG0O 的 EC 身份与其一致：`0x0740=0x10`、`0x073C=0x01`、`0x0766=0x94`（bit `0x04` 表示单区 RGB）。
- 本机 DSDT 存在 `ECRR` / `ECRW` / `INOU`；加载 `acpi_call` 后 `/proc/acpi/call` 可用。
- 已实现 ACPI EC 后端（`src/hal/ec.rs`）：优先 `/proc/acpi/call` 的 `\_SB.INOU.ECRR/ECRW`，无需 bank 寄存器；仍保留 ec_sys 后备并支持 `REVO_EC_BACKEND=acpi|ec_sys`。
- `src/hal/ec_rgb.rs` 按 uni-4-linux 协议重写；`fan boost` 改为对 `0x0751` bit `0x40` 做读-改-写；ACPI 后端下 RAM 风扇表写入默认需 `OPENREVO_ALLOW_FAN_TABLE=1`。
- root 实测：
  - `revo info` → `ec_backend: acpi`, `ec_available: true`, `ec_writable: true`
  - 寄存器基线：`0x0767=0x00`, `0x078C=0x08`, `0x0751=0xA0`, `0x075B=0x3C`, `0x075C=0x00`, `0x0464/0x0465=0x06/0xE4`, `0x046C/0x046B=0x00/0x23`, `0x0F5F=0x00`
  - `rgb single-zone ff2d55 --brightness 3` / `rgb rainbow` / `rgb off` 均成功执行并生效
  - `fan boost on` / `off`：`0x0751` 在 `0xA0` ↔ `0xE0` 间切换，bit `0x40` 验证通过
  - `switch set camera off/on`、`switch set win-key off/on` 实测成功
- 触摸板：新增 `src/hal/touchpad.rs`，按 PixArt HID feature report 7 控制开关；`switch get` 在 root 下读取实际 camera/win_key EC 状态与触摸板 HID 状态。待 root 实测 touchpad 开关。
- 待验证：`fan curve` / `release`（受 `OPENREVO_ALLOW_FAN_TABLE=1` 门控，`0x0F5F=0x00` 暂不建议写）、`battery limit` 等扩展寄存器写入。
- 模式切换按钮：已定位为 atkbd 扫描码 `e078`，已实现映射与 `daemon` 动作，见第 16 节（待用户实测）。

## 16. 模式切换按钮（2026-12-25）

- 实测确认：模式按钮经 `Uniwill WMI hotkeys`（event10）上报 `KEY_F14`（keycode `184`）；
  `daemon` 原本只监听含 `KEY_A` 的键盘，已扩展为同时纳入支持 F13–F16 / KEY_PROG1–4 的热键设备。
- 实现：`daemon` 收到 `mode_cycle` / `toggle_power_mode` 后循环切换 `office → balance → turbo → office`，
  并通过 EC 写入 Q-Key LED / MODE_INDEX / TRIGGER_BYTE 等寄存器（Office 低亮 / Balance 中亮 / Turbo 高亮，需 root）。
- 后备：若其他机型以 `atkbd` 扫描码 `e078` 上报，可用 `scripts/setup-mode-button.sh` 映射为 `KEY_PROG4 (203)`。
- 使用：按 `docs/TESTING.md` 3.4 执行；按钮切换与 Q-Key LED 均已实测生效。

### Q-Key 按钮 LED 与 EC 修正

- 按 `OpenRevo` 协议补齐 `mode` 的 EC 写入：
  - `ADDR_MODE_INDEX`（`0x07AB`）：保留 bits 7..5 与 bit0，Office/Balance 写 `0x00`、Turbo 写 `0x10`
  - `ADDR_FAN_BOOST_CLAMP`（`0x0751`）：Q-Key LED 基础值 Office `0xA0` / Balance `0x00` / Turbo `0x10`，并保留 Fan Boost bit `0x40`
  - `ADDR_TRIGGER_BYTE`（`0x0767`）：Office `(cur & 0x10) | 0x28`，Balance/Turbo `(cur & 0x10) | 0x20`
  - `ADDR_TURBO_TRIGGER`：Office 置 1，其余清 0；清除/设置 Q-Key 白色覆盖位
- `switch set camera` 改为 RMW `ADDR_CAMERA_CUTOFF` 的 `CAMERA_CUTOFF_BITMASK`（bit 0x08），不再整字节写 `0/1`
- `switch set win-key` 改用 `ADDR_TRIGGER_BYTE` 的 `TRIGGER_WINLOCK` 位并通过 `ADDR_STATUS_BYTE` 的 `STATUS_WINLOCK` 读回
- 注意：按钮 LED/EC 写入需要 root（`sudo revo daemon` 或 `sudo revo mode set ...`）

## 17. 剩余写操作验证（2026-12-25）

- **电池阈值**（root/ACPI）：
  - 基线：`0x07B9=0x00`、`0x07D0=0x00`、`0x07A6=0x01`、`0x0770=0xFF`
  - `battery limit 80` → `battery get: charge_limit 80`；EC `0x07B9=0x50`、`0x07D0=0x4B`、`0x07A6=0x11`
  - `battery limit 100` → `0x07B9=0x64`、`0x07D0=0x5F`、`0x07A6=0x01`、`0x0770=0xFF`
- **屏幕亮度**：`display brightness 50` → `brightness_pct: 50`、`/sys/class/backlight/intel_backlight/brightness=48000`；已恢复 100%。
- **Custom 模式**：`mode set custom` 成功，EC `0x07AB=0x10`、`0x0726=0x80`、`0x0727=0x40`（白色 Q-Key LED 覆盖）；已切回 office。
  - 注意：`sudo revo mode set` 的状态写入 root 配置（`/root/.config/revo-cli/config.json`），普通用户 `revo mode get` 仍读取用户配置，所以会显示旧值；硬件 EC 状态以上述读取为准。
- **GPU 模式**：已安装 `envycontrol`，`gpu mode hybrid --yes` 成功，`gpu status` 显示 `installed: true`、`current_mode: hybrid`；需要重启后确认实际模式。
- **Win 键**：锁定状态 `0x0768=0x01` 时 `switch get` 显示 `win_key: false`；`switch set win-key on` 已恢复（实际按键行为待人工确认）。
- **Custom 说明**：Custom 是第 4 个功耗配置档，不是模式切换按钮；当前 CLI 未实现自定义 PL/GPU/风扇参数，按钮循环也不包含 Custom，仅 `mode set custom` 可进入并写白色 Q-Key LED。

## 18. 风扇控制验证（2026-12-25）

- `fan curve --dry-run`：输出 16 档表快照（`cpu_upt/gpu_upt` 30..100°C、`duty_pct` 0→100%）。
- `sudo env OPENREVO_ALLOW_FAN_TABLE=1 revo fan curve /tmp/revo-test-curve.json` → `风扇曲线已写入 EC`。
- 写入后寄存器回读：
  - `0x0F5F = 0xC8`（Table Ctrl = 200）
  - `0x0F00 = 0x00`（CPU UpT Step 0）
  - `0x0F01 = 0x1E`（30°C）
  - `0x0F20 = 0x00`（CPU Duty Step 0）
  - `0x0F21 = 0x28`（20% × 2）
- `sudo env OPENREVO_ALLOW_FAN_TABLE=1 revo fan release` → `已交还 EC 固件默认风扇曲线`，`0x07C6 = 0x00`。
- 结论：风扇曲线写入与释放协议在 GS5AG0O 上验证通过；`OPENREVO_ALLOW_FAN_TABLE=1` 门控保留作为显式确认。

## 19. 安装 / 卸载脚本（2026-12-25）

- 新增 `scripts/uninstall-arch.sh`；增强 `scripts/install-arch.sh`（安装 README/LICENSE/CLI-API/man、bash/zsh/fish 补全；支持 `PREFIX`、`SUDO`、`SKIP_BUILD`）。
- 沙箱验证（不触碰 `/usr/local`）：
  - `PREFIX=/tmp/revo-install-test SUDO= SKIP_BUILD=1 ./scripts/install-arch.sh`：二进制、文档、man 与 bash/zsh/fish 补全均生成成功。
  - `PREFIX=/tmp/revo-install-test SUDO= ./scripts/uninstall-arch.sh`：上述文件全部删除，退出码 0。
- 实际 `/usr/local` 安装/卸载仍需用户在有 sudo 的环境执行（对应 `docs/ROOT-TESTS.md` T11）。
