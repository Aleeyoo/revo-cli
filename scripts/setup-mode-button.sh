#!/usr/bin/env bash
# 后备脚本：仅当模式按钮在 dmesg 中表现为 atkbd 未知扫描码 e078 时需要。
# 本机 GS5AG0O 通过 Uniwill WMI hotkeys 直接上报 KEY_F14 (184)，无需运行本脚本。
# 将 e078 映射为 KEY_PROG4（203）后，`revo daemon` 同样会处理。
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v setkeycodes >/dev/null 2>&1; then
    echo "错误: 未找到 setkeycodes（请安装 kbd 包）" >&2
    exit 1
fi

sudo install -Dm644 packaging/99-revo-mode-button.hwdb \
    /etc/udev/hwdb.d/99-revo-mode-button.hwdb
sudo systemd-hwdb update
sudo setkeycodes e078 203

echo "模式按钮已映射为 KEY_PROG4 (203)。"
echo "运行 revo daemon 后按模式按钮，应循环切换 office → balance → turbo。"
echo "提示：daemon 读取 /dev/input/event*，需要当前用户加入 input 组并重新登录："
echo "  sudo usermod -aG input \"$USER\""
