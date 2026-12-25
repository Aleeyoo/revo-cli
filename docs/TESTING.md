# revo-cli 手动测试手册

> 面向真机/新环境的手动测试步骤。按顺序执行，每步给出「预期结果」与「判定标准」。
> 写操作涉及硬件风险，请先读 README「安全设计」一节。
> 需要 root / input 组权限的补充测试见 [ROOT-TESTS.md](ROOT-TESTS.md)。

## 0. 准备

```bash
# 编译（可复现）
cargo build --release --locked

# 记录环境（反馈问题时附上）
uname -r
cat /sys/class/dmi/id/product_name
cat /sys/class/dmi/id/board_name
lspci | grep -Ei 'vga|3d'
```

测试期间把二进制加到 PATH 方便使用：

```bash
export PATH="$PWD/target/release:$PATH"
```

EC 相关测试建议先加载 `acpi_call`（推荐，支持 16 位地址）：

```bash
sudo modprobe acpi_call
```

也可用 `sudo modprobe ec_sys write_support=1`（ec_sys 后端，扩展地址需 `OPENREVO_EC_BANK_REG`）。

---

## 1. 帮助与版本（无硬件依赖，必过）

| # | 命令 | 预期 |
| :--- | :--- | :--- |
| 1.1 | `revo --help` | 列出全部 13 个子命令与 `--json` 选项 |
| 1.2 | `revo --version` | 输出 `revo 0.1.0` |
| 1.3 | `revo status --help` | 显示 status 用法 |
| 1.4 | `revo mode set --help` | 显示 mode set 参数 |
| 1.5 | `revo completions tcsh` | 报「不支持的 shell」，退出码 1 |

---

## 2. 只读（无需特殊权限，必过）

> 判定：能打印数据即通过；字段为 0/空/Unknown 需结合环境判断。

| # | 命令 | 关键预期 |
| :--- | :--- | :--- |
| 2.1 | `revo status` | CPU 温度/频率、GPU（若存在）、风扇 RPM、电池 |
| 2.2 | `revo info` | 机型库 `matched`、`ec_registry_entries: 100`、`ec_backend` 与通道可用性 |
| 2.3 | `revo battery get` | 电量、充电状态、AC 在线 |
| 2.4 | `revo cpu get` | Intel 显示 PL1/PL2；AMD 显示提示 |
| 2.5 | `revo mode get` | 配置模式 + platform_profile |
| 2.6 | `revo display get` | 亮度、刷新率、显示器列表 |
| 2.7 | `revo fan status` | `ec_available` / `bank_configured` / `table_accessible` |
| 2.8 | `revo rgb info` | `hid_device.detected` + `ec_available` |
| 2.9 | `revo switch get` | Wi-Fi / 蓝牙 / 触控板 / Win 键 / 摄像头 |
| 2.10 | `revo gpu status` | 有独显：名称/温度/功耗/范围；无独显：`present:false` |

> 注：非 root 下 Intel RAPL `energy_uj` 常为 root-only，`cpu.power_w` 可能显示 `0.0`。

### 2.x JSON 模式

```bash
revo --json status | python3 -m json.tool     # 应成功解析
revo --json info   | python3 -m json.tool
```

---

## 3. 守护进程（无特殊权限）

| # | 命令 | 预期 |
| :--- | :--- | :--- |
| 3.1 | `timeout 4 revo daemon` | 每 2 秒一行摘要，4 秒超时退出 |
| 3.2 | `timeout 4 revo --json daemon \| head -1 \| python3 -m json.tool` | 首行 JSON 可解析 |
| 3.3 | 热键 | T10 搁置：有 input 组权限时仅会在 stderr 见到 `[hotkey] <action>` 事件打印，不执行动作 |

### 3.4 模式切换按钮

```bash
# 确保当前用户在 input 组并重新登录：
sudo usermod -aG input "$USER"
REVO_DEBUG_HOTKEYS=1 "$PWD/target/release/revo" daemon
# 按物理模式切换按钮
```

预期：stderr 出现 `[hotkey-debug] key code=184` 与
`[hotkey] toggle_power_mode: 功耗模式已切换为 balance` 等；
`powerprofilesctl get` / `revo mode get` 随之变化。Q-Key LED 随模式变化需要
root/EC 权限（`sudo revo daemon` 或 `sudo revo mode set ...`）。
若某机型 dmesg 显示 `atkbd ... Unknown key ... code 0xf8`，运行
`./scripts/setup-mode-button.sh` 将 `e078` 映射为 `KEY_PROG4` 作为后备。

---

## 4. 写操作（按权限/通道逐步测试）

> ⚠️ 本组涉及硬件。**先完成第 2 节**，确认只读正常后再测试。
> 每一步失败都不应「硬来」——错误信息应清晰说明缺什么。

### 4.1 功耗模式（推荐先测，风险最低）

```bash
# 前置：sudo pacman -S power-profiles-daemon && systemctl enable --now power-profiles-daemon
revo mode set balance
revo mode get
```

预期：`mode get` 的 `platform_profile` 变为 `balanced` 或 `configured_mode` 更新。

### 4.2 电池阈值

```bash
sudo revo battery limit 80
revo battery get
```

预期：`charge_limit` 变为 80；若内核未暴露 `charge_control_end_threshold` 且 EC 不可写，退出码 1 且配置不变。

### 4.3 屏幕亮度

```bash
sudo revo display brightness 50
revo display get
```

预期：亮度变为 50%（可能需要 sudo 或 udev 放行 backlight）。

### 4.4 CPU 功耗墙

```bash
# Intel（需 root）
sudo revo cpu set 45 75
revo cpu get

# AMD（需 ryzenadj + ryzen_smu）
paru -S ryzenadj && sudo modprobe ryzen_smu
sudo revo cpu set 45 75
```

预期：PL1=45W PL2=75W。

### 4.5 GPU 功耗上限

```bash
revo gpu power-limit 120 --yes
revo gpu status
```

预期：`power_limit_w` 显示 120 或读回校验成功。无 root 时退出码 1 并给 sudo 指引。
若驱动不支持 `nvidia-smi -pl`，应明确报「GPU 功耗上限设置不被支持」且值保持不变。

### 4.6 键盘灯（ACPI EC 或 hidraw）

```bash
sudo revo rgb single-zone ff2d55 --brightness 3
sudo revo rgb rainbow
sudo revo rgb off
```

预期：键盘灯颜色/效果变化。需 root + acpi_call（或 ec_sys）/hidraw 设备。

### 4.7 EC 裸读写（危险，最后测）

```bash
# 前置：sudo modprobe acpi_call（推荐）或 sudo modprobe ec_sys write_support=1
sudo revo raw-ec read 0x0740   # 扩展地址示例（GM5AG0O/GS5AG0O 期望 0x10）
sudo revo raw-ec read 0x4F     # 读低位寄存器
sudo revo raw-ec write 0x4F 01 --yes  # 写寄存器（危险）
```

预期：读回值；`0x0740` 应为 `0x10`；写操作前有确认，无 `--yes` 时交互询问。

### 4.8 风扇曲线（最危险，协议待验证）

```bash
# 前置：加载 acpi_call；未验证协议前不要写真实风扇表
cat > curve.json <<'EOF'
{"cpu":[{"temp":40,"duty":20},{"temp":60,"duty":45},{"temp":90,"duty":100}],
 "gpu":[{"temp":40,"duty":20},{"temp":60,"duty":45},{"temp":90,"duty":100}]}
EOF
revo fan curve curve.json --dry-run   # 仅校验
sudo OPENREVO_ALLOW_FAN_TABLE=1 revo fan curve curve.json   # ACPI 后端需显式门控
sudo OPENREVO_ALLOW_FAN_TABLE=1 revo fan release            # 交还固件
```

预期：`--dry-run` 打印表快照；未设置 `OPENREVO_ALLOW_FAN_TABLE=1` 时 ACPI 后端拒绝写入；EC 不可用或 ec_sys 无 bank 时也会拒绝。GS5AG0O 上已验证写入与 release（见测试报告第 18 节）。

### 4.9 外设开关（root）

```bash
# 注意：关闭当前上网所用的 Wi-Fi 会断网
sudo revo switch set wifi off
sudo revo switch set wifi on
sudo revo switch set bluetooth off
sudo revo switch set bluetooth on
sudo revo switch set touchpad off
sudo revo switch set touchpad on
sudo revo switch set camera off
sudo revo switch set camera on
sudo revo switch set win-key off
sudo revo switch set win-key on
sudo revo switch get
```

预期：Wi-Fi/蓝牙经 rfkill 切换；触摸板经 PixArt HID feature report 7；摄像头/Win 键经 EC（ACPI 后端）切换。失败时输出明确错误，`switch get` 在 root 下读取实际状态。

---

## 5. 安全拒绝路径（必过，无硬件也可测）

| # | 命令 | 预期退出码 | 预期输出 |
| :--- | :--- | :--- | :--- |
| 5.1 | `printf 'n\n' \| revo raw-ec write 0x4F 1` | 1 | 交互询问后「已取消」 |
| 5.2 | `revo raw-ec read 0x4F`（无 EC 权限 / acpi_call 未加载） | 1 | 提示需 acpi_call 或 ec_sys/bank |
| 5.3 | 先按 4.8 准备有效 `curve.json`，再 `revo fan curve curve.json`（无 EC 权限或未设门控） | 1 | 明确拒绝写入（EC 不可用或未设 `OPENREVO_ALLOW_FAN_TABLE=1`） |
| 5.4 | `revo gpu power-limit 120 --yes`（无 root） | 1 | 给 sudo 指引（不加 `--yes` 时会先询问确认） |
| 5.5 | `revo mode set bogus` | 1 | 未知模式提示 |

---

## 6. 安装与卸载（可选）

```bash
./scripts/install-arch.sh    # 安装到 /usr/local
revo --version               # 应从 PATH 找到
sudo rm -f /usr/local/bin/revo /usr/local/share/man/man1/revo.1
sudo rm -f /usr/local/share/bash-completion/completions/revo
sudo rm -rf /usr/local/share/revo-cli
rm -rf ~/.config/revo-cli ~/.local/share/revo-cli
```

---

## 7. 结果记录模板

```
环境: 产品/主板/内核/GPU
2.x 只读:  通过 N 项 / 失败 M 项（列出失败项与输出）
3.x daemon: 通过/失败
4.x 写操作: 通过项列表 / 失败项与原因
5.x 安全:  全部通过 / 失败项
```

把填好的结果追加到 docs/SMOKE.md「已实机验证」一节即可。
