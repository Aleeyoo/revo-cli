# revo CLI 接口文档

面向脚本、守护进程、GUI / TUI 二次开发者。本文件描述 `revo` 的稳定命令行接口、`--json` 数据结构、退出码、环境变量与配置格式。

> 适用版本：`revo 0.1.0`。所有命令均为一次性进程调用；需要长期遥测时使用 `revo daemon` 或周期性调用 `revo --json status`。

## 1. 调用约定

```text
revo [OPTIONS] <COMMAND> [SUBCOMMAND] [ARGS...]
```

全局选项：

| 选项 | 说明 |
| :--- | :--- |
| `--json` | 输出机器可读 JSON；可放在子命令前后（clap global 参数） |
| `-h`, `--help` | 显示帮助 |
| `-V`, `--version` | 显示版本 |

输出规则：

- **查询类命令**：`--json` 时向 **stdout** 输出一个 JSON 对象（默认 pretty-print 多行）。
- **操作类命令成功**：`--json` 时向 **stdout** 输出 `{"ok": true, "message": "..."}`。
- **失败**：向 **stderr** 输出错误；`--json` 时为 `{"ok": false, "error": "..."}`，非 JSON 时为 `错误: ...`；退出码为 `1`。
- **交互确认**：`gpu power-limit`、`gpu mode`、`raw-ec write` 在未加 `--yes` 时从 stdin 读取 `[y/N]` 确认。脚本/守护进程请始终传 `--yes`，或提供 `y` 输入；取消也会返回退出码 `1`。
- **daemon**：`--json` 时每 2 秒输出一行 NDJSON（见 3.13）；不是 pretty-print。
- 文本模式与 JSON 模式的字段集合一致，但文本格式不保证稳定，脚本请使用 `--json`。

退出码：

| 退出码 | 含义 |
| :--- | :--- |
| `0` | 成功 |
| `1` | 参数/环境/权限/硬件操作失败（错误信息见 stderr） |

## 2. 权限与硬件通道

| 能力 | 需要 | 说明 |
| :--- | :--- | :--- |
| 遥测（`status`/`info`） | 无 | 读取 sysfs / hwmon / nvidia-smi |
| EC 读写（`raw-ec`、风扇曲线、EC 灯效、电池阈值、camera/win-key） | root + `acpi_call`（推荐）或 `ec_sys write_support=1` | `acpi_call` 直接访问 16 位 EC 地址，无需 bank；`ec_sys` 访问扩展地址需 `OPENREVO_EC_BANK_REG` |
| 风扇 Boost | root + EC 可写，或 hwmon `pwm1` 可写 | 优先 EC `ADDR_FAN_BOOST_CLAMP` |
| 风扇曲线写入/释放 | root + EC 可写 + `OPENREVO_ALLOW_FAN_TABLE=1` | ACPI 后端显式门控；Legacy Pascal/Turing 机型拒绝写入 |
| 功耗模式 | root/可写 `platform_profile` 或 power-profiles-daemon；EC 模式与 Q-Key LED 需 root EC | 非 root 时可能只切配置成功，LED 不变 |
| 电池阈值 | root + sysfs `charge_control_end_threshold` 或 EC 可写 | 失败不会写入配置 |
| 屏幕亮度 | 可写 `/sys/class/backlight/*/brightness`（通常 root 或 video 组） | 根据可用 backlight 设备自动选择 |
| 屏幕刷新率 / 翻转 | X11 + `xrandr` | Wayland 下明确失败 |
| GPU 功耗上限 | root + NVIDIA 驱动支持 `nvidia-smi -pl` | 驱动不支持时返回明确错误 |
| GPU 模式 | `envycontrol` + root | 重启后生效 |
| 外设开关 | Wi-Fi/蓝牙走 rfkill；触摸板走 HID feature report（回退 xinput）；camera/win-key 走 EC | 无对应通道返回错误 |
| 裸 EC | root + EC 可写；`raw-ec write` 必须 `--yes` | 危险，无二次校验 |

环境变量：

| 变量 | 说明 |
| :--- | :--- |
| `REVO_EC_BACKEND` | 强制 EC 后端：`acpi` 或 `ec_sys`；未设置时自动探测（`/proc/acpi/call` 优先） |
| `OPENREVO_EC_BANK_REG` | ec_sys 后端访问扩展地址（`0x0F00` 等）所需的 bank 寄存器地址，如 `0x??` |
| `OPENREVO_ALLOW_FAN_TABLE=1` | 允许 ACPI 后端真正写入/释放 RAM 风扇表；未设置时拒绝 |
| `XDG_CONFIG_HOME` | 覆盖配置根目录（默认 `~/.config`） |
| `XDG_DATA_HOME` | 覆盖数据根目录（默认 `~/.local/share`） |

## 3. 命令接口

### 3.1 `status` — 实时遥测总览

```text
revo [--json] status
```

JSON 字段：

| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `cpu.model` | string | CPU 型号 |
| `cpu.temp_c` | number | CPU 温度（°C） |
| `cpu.usage_pct` | number | CPU 使用率（%） |
| `cpu.freq_mhz` | number | 当前频率（MHz） |
| `cpu.power_w` | number | CPU 功耗（W） |
| `gpu.present` | bool | 是否检测到独显 |
| `gpu.name` | string | GPU 名称；未检测到时为 `未检测到独显` |
| `gpu.temp_c` | number | GPU 温度 |
| `gpu.usage_pct` | number | GPU 使用率 |
| `gpu.core_mhz` / `gpu.mem_mhz` | number | 核心 / 显存频率 |
| `gpu.power_w` / `gpu.power_limit_w` | number | 当前功耗 / 功耗上限 |
| `gpu.vram_mb` / `gpu.vram_used_mb` | number | 显存总量 / 已用 |
| `fan.cpu_rpm` / `fan.gpu_rpm` | number | 两路风扇转速 |
| `battery.percent` | number | 电量（%） |
| `battery.status` | string | 电池状态（如 `Full`、`Discharging`） |
| `battery.ac_online` | bool | 是否接电源 |
| `display.brightness_pct` | number | 当前亮度（%） |
| `display.refresh_hz` | number | 主显示器刷新率；未知为 0 |
| `display.monitor` | string | 主显示器设备名 |
| `platform.product` / `platform.board` / `platform.vendor` | string | DMI 信息 |
| `platform.power_profile` | string \| null | platform_profile 当前值 |

### 3.2 `info` — 机型与能力信息

```text
revo [--json] info
```

返回：

- `machine`：`product`、`board`、`vendor`、`board_vendor`、`cpu`、`cpu_vendor`（`intel`/`amd`）
- `model_db`：`matched`（匹配的机型条目）、`entries`（条目数）、`keyboard_type`、`lighting_backend`、`power_mode_watts`、`gpu_mux_modes`、`fan_temp_levels`、`fan_control_respective`
- `channels`：`ec_available`、`ec_writable`、`ec_backend`（`acpi`/`ec_sys`/`none`）、`ec_bank_configured`、`ec_registry_entries`、`battery_threshold`、`gpu`、`hid_rgb`、`platform_profile`（可用选项数组）

`channels` 用于脚本先探测能力再决定是否调用写命令。

### 3.3 `mode` — 功耗模式

```text
revo [--json] mode get
revo [--json] mode set <MODE>
```

`<MODE>`：`office` / `balance` / `turbo` / `custom`。

`mode get` JSON：

| 字段 | 说明 |
| :--- | :--- |
| `configured_mode` | 配置中的模式名（`office`/`balance`/`turbo`/`custom`） |
| `platform_profile` | platform_profile 当前值或 `null` |
| `available_choices` | platform_profile 可选值数组 |

`mode set` 成功输出 `{"ok": true, "message": "功耗模式已切换为 <name>"}`。会同步写 EC 模式索引与 Q-Key LED（需要 EC 写权限），并持久化 `power_mode`、`power_mode_ac`/`power_mode_battery`。

### 3.4 `cpu` — CPU 功耗墙

```text
revo [--json] cpu get
revo [--json] cpu set <PL1> <PL2>
```

`cpu get` JSON：`platform`（`intel`/`amd`）、`pl1_w`、`pl2_w`、`note`。`cpu set` 成功消息：`CPU 功耗墙已设置 PL1=<pl1>W PL2=<pl2>W`。AMD 平台需要 `ryzenadj` 与 `ryzen_smu`，失败时返回明确错误。

### 3.5 `battery` — 电池充电阈值

```text
revo [--json] battery get
revo [--json] battery limit <PERCENT>
```

`battery get` JSON：`percent`、`status`、`ac_online`、`charge_limit`（0–100，依次取 sysfs、EC、配置回退）。`battery limit` 会把输入钳制到 20–100；成功消息：`电池充电上限已设置为 <percent>%`。失败时不会写配置。

### 3.6 `display` — 屏幕

```text
revo [--json] display get
revo [--json] display brightness <PERCENT>
revo [--json] display refresh <HZ>
revo [--json] display flip
```

`display get` JSON：

| 字段 | 说明 |
| :--- | :--- |
| `brightness_pct` | 当前亮度百分比 |
| `refresh_hz` | 主显示器当前刷新率 |
| `monitors[]` | 显示器数组：`device_name`、`friendly_name`、`is_internal`、`is_primary`、`width`、`height`、`current_hz`、`supported_rates[]` |

`display refresh` 与 `display flip` 仅 X11/xrandr；Wayland 返回错误。成功消息：`亮度已设置为 <n>%`、`刷新率已切换到 <hz>Hz`、`屏幕已翻转为 180°` / `正常`。

### 3.7 `fan` — 风扇

```text
revo [--json] fan status
revo [--json] fan boost <on|off>
revo [--json] fan curve <FILE> [--dry-run]
revo [--json] fan release
```

`fan boost` 成功消息：`一键强冷已开启` / `一键强冷已关闭`。

`fan curve` 输入文件格式：

```json
{
  "cpu": [
    {"temp": 40, "duty": 20},
    {"temp": 60, "duty": 45},
    {"temp": 90, "duty": 100}
  ],
  "gpu": [
    {"temp": 40, "duty": 20},
    {"temp": 60, "duty": 45},
    {"temp": 90, "duty": 100}
  ]
}
```

- `temp`：°C；`duty`：0–100（%）；点位按 `temp` 排序后插值到 16 档表。
- `cpu` 与 `gpu` 任一为空时，用另一组曲线填充；两者都为空则报错。
- `--dry-run` 只校验并输出表快照，不写入。
- 真正写入与 `fan release` 在 ACPI 后端需要 `OPENREVO_ALLOW_FAN_TABLE=1`；Legacy Pascal/Turing GPU 直接拒绝写入。

`fan curve --dry-run` JSON 字段：`cpu_upt`、`cpu_downt`、`cpu_duty_pct`、`gpu_upt`、`gpu_downt`、`gpu_duty_pct`（长度 16 的数组，温度/占空比）以及 `max_duty_pct`。

`fan status` JSON：

| 字段 | 说明 |
| :--- | :--- |
| `ec_available` / `ec_writable` | EC 是否可用/可写 |
| `bank_configured` | 是否设置了 `OPENREVO_EC_BANK_REG` |
| `table_accessible` | 是否可访问 RAM 风扇表 |
| `legacy_gpu` | 是否为 Legacy Pascal/Turing |
| `gpu_name` | GPU 名称 |
| `table` | 可访问时为表快照（结构同 `--dry-run`），否则 `null` |

`fan curve` 成功消息：`风扇曲线已写入 EC`；`fan release` 成功消息：`已交还 EC 固件默认风扇曲线`。

### 3.8 `rgb` — 键盘灯

```text
revo [--json] rgb info
revo [--json] rgb single-zone <COLOR> [--brightness <1-4>]
revo [--json] rgb rainbow [--brightness <1-4>]
revo [--json] rgb off
```

- `<COLOR>`：`#RRGGBB`。
- `--brightness` 默认 `3`，范围 1–4。
- 通道自动选择：优先 Hidraw（ITE），否则 EC 单区 RGB。
- 成功消息示例：`键盘灯已设为 #ff0000（EC 通道）`、`键盘灯已切换为彩虹循环（EC 通道）`、`键盘灯已关闭`。

`rgb info` JSON：`hid_device`（`detected`、`driver`、`path`）与 `ec_available`。

### 3.9 `gpu` — 显卡

```text
revo [--json] gpu status
revo [--json] gpu power-limit <WATTS> [--yes]
revo [--json] gpu mode <dgpu|hybrid|igpu> [--yes]
```

`gpu status` JSON：

| 字段 | 说明 |
| :--- | :--- |
| `present` / `name` | 是否存在 / 名称 |
| `temp_c` / `usage_pct` / `power_w` / `power_limit_w` | 遥测与当前上限 |
| `power_limit_range` | `{min, max, default}` |
| `prime_mode` | 当前 PRIME 模式（如 `hybrid`） |
| `envycontrol` | `{installed, tool, current_mode, needs_root, restart_required, supported_app_modes, install_hint}` |

`gpu power-limit` 成功消息：`GPU 功耗上限已设为 <W>W`；驱动不支持 `nvidia-smi -pl` 时返回错误而不是伪成功。`gpu mode` 成功消息：`显卡模式已请求切换为 <mode>，重启后生效`。

### 3.10 `switch` — 外设开关

```text
revo [--json] switch get
revo [--json] switch set <NAME> <on|off>
```

`<NAME>`：`wifi`、`bluetooth`、`touchpad`、`win-key`、`camera`。

`switch get` JSON：`wifi`、`bluetooth`、`touchpad`、`camera`、`win_key` 五个布尔值；`true` 表示启用/未锁定。成功消息：`<name> 已开启` / `<name> 已关闭`。失败时不会写入状态。

### 3.11 `raw-ec` — 裸 EC 读写

```text
revo [--json] raw-ec read <ADDRESS>
revo [--json] raw-ec write <ADDRESS> <VALUE> --yes
```

- 地址与值支持十六进制（`0x0740`）或十进制；地址范围 `0x0000–0xFFFF`，值范围 `0–255`。
- `raw-ec write` 必须提供 `--yes`（或交互确认），属于危险操作。

`read` JSON：

```json
{
  "address": "0x0740",
  "value": 16,
  "value_hex": "0x10"
}
```

`write` 成功消息：`已写入 0x10 -> 0x0740`。

### 3.12 `completions` — shell 补全

```text
revo completions bash|zsh|fish
```

向 stdout 输出对应 shell 的补全脚本；不支持 `--json` 语义（会忽略），用于 `install-arch.sh` 安装补全文件。

### 3.13 `daemon` — 后台遥测 + 热键

```text
revo [--json] daemon
```

- 前台运行，每 2 秒输出一帧；Ctrl+C / SIGTERM 退出。
- `--json` 输出 NDJSON（一行一帧）：

```json
{"seq":0,"ts_ms":1766650000000,"hardware":{"cpu_temp":45,"cpu_usage_pct":12.3,"cpu_freq_mhz":2100,"cpu_power_w":18.5,"gpu_temp":40,"gpu_usage_pct":0,"gpu_power_w":7.0,"cpu_fan_rpm":2200,"gpu_fan_rpm":2200,"battery_percent":100,"ac_online":true}}
```

- 文本模式输出：`seq=0 cpu=45°C fan=2200rpm gpu=40°C gpu_w=7.0`。
- evdev 全局热键事件输出到 **stderr**：`[hotkey] <action>`；当前仅模式按钮动作 `mode_cycle` / `toggle_power_mode` 执行 office → balance → turbo → office 循环，输出如 `[hotkey] toggle_power_mode: 功耗模式已切换为 balance`。

## 4. 配置与状态

配置路径：`$XDG_CONFIG_HOME/revo-cli/config.json`（默认 `~/.config/revo-cli/config.json`）。文件不存在时使用默认值；命令成功后会回写相关字段。

常见字段：

| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `power_mode` | number | 1=office，2=balance，3=turbo，4=custom |
| `power_mode_ac` / `power_mode_battery` | number | 交流/电池下最近一次模式 |
| `battery_limit` | number | 电池充电上限（%） |
| `fan_boost` | bool | 一键强冷状态 |
| `touchpad_enabled` | bool | 触摸板开关状态缓存 |
| `win_key_locked` | bool | Win 键锁定状态缓存 |
| `camera_enabled` | bool | 摄像头开关状态缓存 |
| `lighting` | object | 灯效状态（`kb_enabled`、`kb_effect`、`kb_brightness`、`kb_color`、`kb_engine`、多区 `kb_zones` 等） |
| `auto_min_refresh_on_battery` | bool | 预留项 |
| `active_profile_id` | string | 预留项 |
| `autostart` / `unlock_battery_power_limit` | bool | 预留项 |

数据目录：`$XDG_DATA_HOME/revo-cli/`（默认 `~/.local/share/revo-cli/`），用于日志等。

注意：写命令只有在硬件操作成功后才写配置；`--json` 调用失败时不要依赖配置文件已更新。

## 5. 脚本集成示例

```bash
# 读取温度
revo --json status | jq -r '.cpu.temp_c'

# 轮询风扇 RPM（每 2 秒）
revo --json daemon | jq -c '.hardware | {t: .cpu_temp, fan: .cpu_fan_rpm}'

# 非交互切换模式
revo --json mode set turbo

# 应用风扇曲线并释放
sudo env OPENREVO_ALLOW_FAN_TABLE=1 revo --json fan curve /tmp/curve.json
sudo env OPENREVO_ALLOW_FAN_TABLE=1 revo --json fan release
```

Python 示例：

```python
import json, subprocess

def revo(*args):
    p = subprocess.run(["revo", "--json", *args], capture_output=True, text=True)
    data = json.loads(p.stdout or p.stderr)
    if p.returncode != 0:
        raise RuntimeError(data.get("error", data))
    return data

status = revo("status")
print(status["cpu"]["temp_c"], status["fan"]["cpu_rpm"])
```

## 6. 二次开发入口

- CLI 定义：`src/cli.rs`（clap）
- 输出与退出码：`src/output.rs`
- 命令实现：`src/commands/`（每个子命令一个模块）
- 硬件访问：`src/hal/`（EC、风扇、RGB、GPU、显示、触摸板、热键）
- 机型数据库：`config/models.json`；EC 寄存器表：`config/ec_registry.json`
- 安装/卸载脚本：`scripts/install-arch.sh`、`scripts/uninstall-arch.sh`
- 测试：`cargo test`；手动测试手册见 `docs/TESTING.md`
