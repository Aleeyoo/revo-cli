# revo-cli 特权手动测试清单（root / input 组）

> 用途：补齐 `docs/TESTING.md` 中需要 root、EC 或 input 组权限的测试项。
> 记录日期：2026-12-25。执行时请从仓库根目录运行：
> 说明：T4–T7 的输出记录于 ACPI EC 后端正本接入前；ACPI 后端结果见 [TEST-REPORT-2026-12-25.md](TEST-REPORT-2026-12-25.md) 第 15 节。

```bash
cd /path/to/revo-cli
export REVO="$PWD/target/release/revo"
```

## 当前环境基线

- 当前用户 不在 `input` 组；`sudo` 需要输入密码，暂未配置免密。
- EC 后端优先 `acpi_call`（`/proc/acpi/call`，root-only）；`ec_sys` 也已加载且 `write_support=Y`。
- `OPENREVO_EC_BANK_REG` 未配置；ACPI 后端不需要，ec_sys 后备需要。
- 无 hidraw 灯控设备；未安装 `envycontrol`；无 `charge_control_end_threshold`。
- 测试前基线：亮度 100%；CPU PL1/PL2 = 95W / 95W；GPU 功耗范围 1~140W（default 115W）；电池上限 100%；`OPENREVO_EC_BANK_REG` 未配置。
- `ec_sys` 的绝大多数扩展寄存器（地址 > 0xFF）依赖 `OPENREVO_EC_BANK_REG`，未配置时会安全拒绝写入。

## T1. 屏幕亮度（低风险，可恢复）

```bash
sudo "$REVO" display brightness 50
"$REVO" display get
```

预期：

- 命令退出码 0，输出 `亮度已设置为 50%`。
- `display get` 的 `brightness_pct` 为 50，`/sys/class/backlight/intel_backlight/brightness` 约为 48000。

恢复：

```bash
sudo "$REVO" display brightness 100
"$REVO" display get    # 期望 brightness_pct: 100
```

输出：

```
revo-cli main ❯ sudo "$REVO" display brightness 100
亮度已设置为 100%
```
## T2. CPU 功耗墙（改变功耗，可恢复）

```bash
"$REVO" cpu get        # 测试前应为 pl1_w: 95, pl2_w: 95
sudo "$REVO" cpu set 45 75
"$REVO" cpu get
cat /sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw
cat /sys/class/powercap/intel-rapl:0/constraint_1_power_limit_uw
```

预期：

- 命令退出码 0，输出 `CPU 功耗墙已设置 PL1=45W PL2=75W`。
- `cpu get` 应显示 `pl1_w: 45`、`pl2_w: 75`；sysfs 原始值为 `45000000` / `75000000`。
- 若内核拒绝某一项，记录实际读数与命令输出；当前实现只要任一项写入成功就会返回成功。

恢复：

```bash
sudo "$REVO" cpu set 95 95
"$REVO" cpu get        # 期望恢复 pl1_w: 95, pl2_w: 95
```

输出：
```
revo-cli main ❯ "$REVO" cpu get
note: Intel RAPL
pl1_w: 95
pl2_w: 95
platform: intel

revo-cli main ❯ sudo "$REVO" cpu set 45 75
CPU 功耗墙已设置 PL1=45W PL2=75W

revo-cli main ❯ "$REVO" cpu get
note: Intel RAPL
pl1_w: 45
pl2_w: 75
platform: intel

revo-cli main ❯ cat /sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw
45000000

revo-cli main ❯ cat /sys/class/powercap/intel-rapl:0/constraint_1_power_limit_uw
75000000

revo-cli main ❯ sudo "$REVO" cpu set 95 95
CPU 功耗墙已设置 PL1=95W PL2=95W

revo-cli main ❯ "$REVO" cpu get
note: Intel RAPL
pl1_w: 95
pl2_w: 95
platform: intel
```
## T3. GPU 功耗上限（中风险，可恢复）

```bash
"$REVO" gpu status     # 记录当前 power_limit_w 与范围
sudo "$REVO" gpu power-limit 120 --yes
"$REVO" gpu status
nvidia-smi -q -d POWER | sed -n '/GPU Power Readings/,/Power Samples/p'
```

预期：

- 命令退出码 0，输出 `GPU 功耗上限已设为 120W`。
- `nvidia-smi -q -d POWER` 的 `Current Power Limit` 为 120W 左右；`gpu status` 的 `power_limit_w` 应接近 120.0。
- 若动态加速或驱动不支持，可能提示 `已执行但读回值 X W 与目标 120 W 不一致`，请记录实际值。
- 若读回不一致，请补充执行 `sudo nvidia-smi -i 0 -pl 115` 并记录原始输出，确认驱动是否支持 `-pl`（本机非 root 下该命令会打印 `Changing power management limit is not supported in current scope ... All done.` 且退出码仍为 0）。

恢复：

```bash
sudo "$REVO" gpu power-limit 115 --yes
"$REVO" gpu status     # 期望回到默认 115W 左右
```

输出：

```
revo-cli main ❯ "$REVO" gpu status
envycontrol: {"current_mode":null,"install_hint":"paru -S envycontrol","installed":false,"needs_root":true,"restart_required":true,"supported_app_modes":[],"tool":"envycontrol"}
name: NVIDIA GeForce RTX 3060 Laptop GPU
power_limit_range: {"default":115,"max":140,"min":1}
power_limit_w: 140.0
power_w: 0.0
present: true
prime_mode: hybrid
temp_c: 37
usage_pct: 0

revo-cli main ❯ sudo "$REVO" gpu power-limit 120 --yes
错误: 已执行但读回值 140 W 与目标 120 W 不一致

revo-cli main ✗ "$REVO" gpu status
envycontrol: {"current_mode":null,"install_hint":"paru -S envycontrol","installed":false,"needs_root":true,"restart_required":true,"supported_app_modes":[],"tool":"envycontrol"}
name: NVIDIA GeForce RTX 3060 Laptop GPU
power_limit_range: {"default":115,"max":140,"min":1}
power_limit_w: 115.0
power_w: 11.8
present: true
prime_mode: hybrid
temp_c: 37
usage_pct: 0

revo-cli main ❯ nvidia-smi -q -d POWER | sed -n '/GPU Power Readings/,/Power Samples/p'
    GPU Power Readings
        Average Power Draw                             : 0.00 W
        Instantaneous Power Draw                       : 752.67 W
        GPU Ceiling Power Limit
            Current Power Limit                        : 140.00 W
            Requested Power Limit                      : N/A
            Default Power Limit                        : 115.00 W
        GPU Base Power
            Current Base Power                         : N/A
            Requested Base Power                       : N/A
            Default Base Power                         : N/A
        Min Power Limit                                : 1.00 W
        Max Power Limit                                : 140.00 W
    Power Samples

revo-cli main ❯ sudo "$REVO" gpu power-limit 115 --yes
错误: 已执行但读回值 140 W 与目标 115 W 不一致

revo-cli main ✗ "$REVO" gpu status
envycontrol: {"current_mode":null,"install_hint":"paru -S envycontrol","installed":false,"needs_root":true,"restart_required":true,"supported_app_modes":[],"tool":"envycontrol"}
name: NVIDIA GeForce RTX 3060 Laptop GPU
power_limit_range: {"default":115,"max":140,"min":1}
power_limit_w: 140.0
power_w: 24.6
present: true
prime_mode: hybrid
temp_c: 42
usage_pct: 0

revo-cli main ❯ "$REVO" gpu status
envycontrol: {"current_mode":null,"install_hint":"paru -S envycontrol","installed":false,"needs_root":true,"restart_required":true,"supported_app_modes":[],"tool":"envycontrol"}
name: NVIDIA GeForce RTX 3060 Laptop GPU
power_limit_range: {"default":115,"max":140,"min":1}
power_limit_w: 115.0
power_w: 12.1
present: true
prime_mode: hybrid
temp_c: 40
usage_pct: 0
```
## T4. EC 裸读取（低风险，需 root + ec_sys）

```bash
sudo "$REVO" raw-ec read 0x4F
sudo "$REVO" --json raw-ec read 0x4F
sudo "$REVO" raw-ec read 0x0740     # 扩展地址，未配置 bank 时应被拒绝
```

预期：

- `0x4F` 退出码 0，输出 `address: 0x004F`、`value: 0x..`、`value_hex: 0x..`；JSON 模式可被 `python3 -m json.tool` 解析。
- `0x0740` 退出码 1，提示 `EC 读取失败 @0x0740（需 ec_sys 与 bank 配置）`。

输出：

```
revo-cli main ❯ sudo "$REVO" raw-ec read 0x4F
address: 0x004F
value: 40
value_hex: 0x28

revo-cli main ❯ sudo "$REVO" --json raw-ec read 0x4F
{
  "address": "0x004F",
  "value": 40,
  "value_hex": "0x28"
}

revo-cli main ❯ sudo "$REVO" raw-ec read 0x0740
错误: EC 读取失败 @0x0740（需 ec_sys 与 bank 配置）
```
## T5. EC 裸写入（可选；高风险，建议写回原值）

> ⚠️ 裸 EC 写入可能影响硬件状态。建议先读取 `0x4F` 的原始值，再用相同值测试写入路径；不要随意写入未知值。

```bash
sudo "$REVO" raw-ec read 0x4F       # 先记录原始值 0xNN
sudo "$REVO" raw-ec write 0x4F <原始值的十六进制> --yes
sudo "$REVO" raw-ec read 0x4F       # 应与写入值一致
```

预期：

- 写入退出码 0，输出 `已写入 0xNN -> 0x004F`；再次读取应得到同一值。
- 未加 `--yes` 时先询问 `[y/N]`，输入 `n` 应退出码 1 并提示 `已取消`。
- 扩展地址测试：`sudo "$REVO" raw-ec write 0x0740 01 --yes` 应在未配置 bank 时退出码 1。

输出：

```
revo-cli main ✗ sudo "$REVO" raw-ec read 0x4F
address: 0x004F
value: 32
value_hex: 0x20

revo-cli main ❯ sudo "$REVO" raw-ec write 0x4F 0x004F --yes
已写入 0x4F -> 0x004F

revo-cli main ❯ sudo "$REVO" raw-ec read 0x4F
address: 0x004F
value: 32
value_hex: 0x20
```
## T6. 键盘灯（root + EC）

```bash
sudo "$REVO" rgb single-zone ff2d55 --brightness 3
sudo "$REVO" rgb rainbow
sudo "$REVO" rgb off
```

预期：

- 未配置 `OPENREVO_EC_BANK_REG` 时，因为灯控寄存器均为扩展地址（>0xFF），预期退出码 1，提示形如 `EC 灯控写入有 N 个字节失败（权限或寄存器不可写）`。
- 若已配置正确的 bank 寄存器，则应依次看到单色常亮、彩虹循环、关灯成功提示。请记录实际输出。

输出：

```
revo-cli main ❯ sudo "$REVO" rgb single-zone ff2d55 --brightness 3
错误: EC 灯控写入有 5 个字节失败（权限或寄存器不可写）

revo-cli main ✗ sudo "$REVO" rgb rainbow
错误: EC 灯控写入有 5 个字节失败（权限或寄存器不可写）

revo-cli main ✗ sudo "$REVO" rgb off
错误: EC 灯控写入有 5 个字节失败（权限或寄存器不可写）
```
## T7. 风扇曲线 / 释放（最危险；只在无 bank 时验证安全拒绝）

```bash
sudo "$REVO" fan curve /tmp/revo-test-curve.json --dry-run
sudo "$REVO" fan curve /tmp/revo-test-curve.json
sudo "$REVO" fan release
```

预期：

- `--dry-run` 退出码 0，打印 16 档表快照。
- 未配置 `OPENREVO_EC_BANK_REG` 时，真正写入应退出码 1，提示需要配置 bank 寄存器（`OPENREVO_EC_BANK_REG=0x??`），不会写入 EC。
- `fan release` 应退出码 1，提示 `释放风扇表锁存失败（扩展地址需 bank 配置）`。
- 在未确认本机 bank 偏移前，不要配置 `OPENREVO_EC_BANK_REG` 进行真实写入。

输出：

```
revo-cli main ✗ sudo "$REVO" fan curve /tmp/revo-test-curve.json --dry-run
cpu_downt: [0,22,27,32,37,42,47,55,60,65,70,75,80,85,90,95]
cpu_duty_pct: [0.0,20.0,20.0,20.0,26.0,33.0,39.0,45.0,54.0,63.0,73.0,82.0,91.0,100.0,100.0,100.0]
cpu_upt: [0,30,35,40,45,50,55,60,65,70,75,80,85,90,95,100]
gpu_downt: [0,22,27,32,37,42,47,55,60,65,70,75,80,85,90,95]
gpu_duty_pct: [0.0,20.0,20.0,20.0,26.0,33.0,39.0,45.0,54.0,63.0,73.0,82.0,91.0,100.0,100.0,100.0]
gpu_upt: [0,30,35,40,45,50,55,60,65,70,75,80,85,90,95,100]
max_duty_pct: 100.0

revo-cli main ❯ sudo "$REVO" fan curve /tmp/revo-test-curve.json
错误: 无法访问 RAM 风扇表 0x0F00。该区域属扩展地址，需要配置机型 bank 寄存器：OPENREVO_EC_BANK_REG=0x??（见 PORTING.md）

revo-cli main ✗ sudo "$REVO" fan release
错误: 释放风扇表锁存失败（扩展地址需 bank 配置）
```

## T8. 电池阈值（root + EC/bank）

```bash
sudo "$REVO" battery limit 80
"$REVO" battery get
```

预期：

- 无内核阈值节点且未配置 EC bank 时，命令退出码 1，提示 `无法写入充电阈值（内核未暴露 charge_control_end_threshold，且 EC 不可写）`。
- `battery get` 的 `charge_limit` 应仍为 100（失败不再写配置）；配置文件 `~/.config/revo-cli/config.json` 的 `battery_limit` 不变。

输出：

```
revo-cli main ✗ sudo "$REVO" battery limit 80
错误: 无法写入充电阈值（内核未暴露 charge_control_end_threshold，且 EC 不可写）

revo-cli main ✗ "$REVO" battery get
ac_online: true
charge_limit: 100
percent: 100
status: Full
```
## T9. 外设开关（可选，注意网络中断）

```bash
sudo "$REVO" switch set wifi off
"$REVO" switch get
sudo "$REVO" switch set wifi on
sudo "$REVO" switch set bluetooth off
sudo "$REVO" switch set bluetooth on
```

预期：

- rfkill 走 root 写入，Wi-Fi/蓝牙切换应成功并输出 `wifi 已关闭/已开启` 等；`switch get` 对应字段变为 `false/true`。
- 触摸板经 PixArt HID feature report 7 控制（需要 `/dev/hidraw*` 的 root 权限），应输出 `touchpad 已关闭/已开启`。
- Win 键 / 摄像头经 EC 扩展寄存器控制（ACPI 后端可直接访问），应输出 `win-key 已关闭/已开启`、`camera 已关闭/已开启`。
- 若使用远程连接，请勿关闭当前上网所用的 Wi-Fi。

输出：

```
revo-cli main ✗ "$REVO" switch get
bluetooth: true
camera: true
touchpad: true
wifi: true
win_key: true

revo-cli main ❯ sudo "$REVO" switch set bluetooth off
bluetooth 已关闭

revo-cli main ❯ sudo "$REVO" switch set camera off
错误: 无法切换 camera（可能缺少对应硬件通道或权限）

revo-cli main ✗ sudo "$REVO" switch set touchpad off
错误: 无法切换 touchpad（可能缺少对应硬件通道或权限）

revo-cli main ✗ sudo "$REVO" switch set wifi off
wifi 已关闭

revo-cli main ❯ sudo "$REVO" switch set win_key off
错误: 无法切换 win_key（可能缺少对应硬件通道或权限）

revo-cli main ✗ sudo "$REVO" switch set wifi on
wifi 已开启

revo-cli main ❯ sudo "$REVO" switch set bluetooth on
bluetooth 已开启
```
## T10. 全局热键（input 组 + 物理按键）— 搁置

> 状态：搁置（需求未明确）。当前 `daemon` 热键回调仅打印 `[hotkey] <action>`，不执行实际动作。

```bash
sudo usermod -aG input "$USER"
# 注销并重新登录后：
id -nG | grep input
"$REVO" daemon
# 按 F13-F16 或对应按键，观察 stderr
```

预期：

- `id -nG` 结果包含 `input`。
- 按 F13 / F14 / F15 / F16 时，stderr 分别出现 `[hotkey] toggle_osd` / `toggle_power_mode` / `toggle_fan_boost` / `toggle_lighting`；Ctrl+C 退出 `daemon`。
- 若键盘没有 F13-F16，可跳过并在结果中说明。

> 说明：`usermod -aG input` 对当前已登录会话不生效，`id -nG | grep input` 为空是正常现象；需要注销并重新登录（或重启）后再验证。

输出：

```
# 没看懂
revo-cli main ❯ sudo usermod -aG input "$USER"

revo-cli main ❯ id -nG | grep input

revo-cli main ✗ "$REVO" daemon

seq=0 cpu=44°C fan=0rpm gpu=40°C gpu_w=0.0
seq=1 cpu=44°C fan=0rpm gpu=40°C gpu_w=0.0
seq=2 cpu=46°C fan=0rpm gpu=41°C gpu_w=24.5
seq=3 cpu=45°C fan=0rpm gpu=41°C gpu_w=24.5
seq=4 cpu=45°C fan=0rpm gpu=42°C gpu_w=24.6
^[seq=5 cpu=44°C fan=0rpm gpu=42°C gpu_w=24.6
^C
```
## T11. 安装与卸载（可选，修改 /usr/local）

```bash
./scripts/install-arch.sh
command -v revo
revo --version
man -P cat revo | head -20
```

预期：

- 安装脚本执行成功，`revo --version` 输出 `revo 0.1.0`。
- 卸载：
  ```bash
  sudo rm -f /usr/local/bin/revo /usr/local/share/man/man1/revo.1 /usr/local/share/bash-completion/completions/revo
  sudo rm -rf /usr/local/share/revo-cli
  rm -rf ~/.config/revo-cli ~/.local/share/revo-cli
  ```

## 结果记录模板

```
执行时间：
环境：Jiguang Pro Series GS5AG0O / i5-12450H / RTX 3060 Laptop / 7.3.10-6-omarchy
T1 亮度：通过/失败，实际输出：
T2 CPU 功耗墙：通过/失败，PL1=__ PL2=__，输出：
T3 GPU 功耗上限：通过/失败，power_limit_w=__，输出：
T4 EC 读取：通过/失败，0x4F=__，0x0740 输出：
T5 EC 写入：通过/失败，原值=__，写入=__，输出：
T6 键盘灯：通过/失败，输出：
T7 风扇曲线：dry-run=__，写入拒绝=__，release=__，输出：
T8 电池阈值：通过/失败，charge_limit=__，配置 battery_limit=__，输出：
T9 外设开关：通过/失败，输出：
T10 热键：通过/失败，输出：
T11 安装卸载：通过/失败，输出：
```

## 测试结果分析（2026-12-25）

- **T1 屏幕亮度**：记录保留恢复输出，`display get` 已回到 100%。
- **T2 CPU 功耗墙**：`45/75` 设置成功，并已恢复 `95/95`。
- **T3 GPU 功耗上限（已补充确认）**：直接执行 `sudo nvidia-smi -i 0 -pl 115` 输出 `Changing power management limit is not supported in current scope for GPU: 00000000:01:00.0. / All done.`；修复后的 `sudo "$REVO" gpu power-limit 115 --yes` 也明确输出 `错误: GPU 功耗上限设置不被支持：...`。结论：本机 NVIDIA 驱动/平台不支持设置功耗上限；`Requested Power Limit` 恒为 `N/A`，`Default Power Limit` 为 115W，`Current Power Limit` 随 Dynamic Boost 在 115~140W 间波动，无残留自定义上限。
- **T4 EC 读取**：`0x4F` 可读，观察到 `0x28` 与 `0x20` 两个值（会变化）；`0x0740` 因未配置 bank 被拒绝。
- **T5 EC 写入**：写命令返回成功，但实际写入的值是 `0x4F`（79），不是原值 `0x20`（32）；读回仍为 `0x20`，寄存器看起来未改变（可能只读/动态字节）。
- **T6 键盘灯**：三条命令均以 `EC 灯控写入有 5 个字节失败` 安全拒绝，无变更。
- **T7 风扇曲线**：`--dry-run` 正常；真实写入与 `release` 均被拒绝。错误信息引用了不存在的 `PORTING.md`，待修。
- **T8 电池阈值**：失败，`charge_limit` 与配置 `battery_limit` 均保持 100（不再误写配置）。
- **T9 外设开关**：Wi-Fi / 蓝牙已关闭并重新开启，当前 `switch get` 均为 `true`。camera / touchpad / win_key 操作失败，但失败的 `switch set` 把状态写进了 root 配置（`camera_enabled: false`、`touchpad_enabled: false`、`win_key_locked: true`）；已删除 `/root/.config/revo-cli/config.json` 清理。
- **T10 热键**：`usermod -aG input` 需要注销并重新登录后才生效，所以当前会话 `id -nG | grep input` 为空；随后已通过 `gpasswd -d "$USER" input` 撤销该组。
- **T11 安装/卸载**：未执行。
- **清理确认**：root 配置已删除；input 组已移除；亮度 100、CPU PL1/PL2 95/95、电池上限 100 均已恢复。
