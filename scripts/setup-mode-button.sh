#!/usr/bin/env bash
# 将 Uniwill EC 注入的 e078 扫描码映射为 KEY_PROG4（203），
# 供 `revo daemon` 处理物理模式切换按钮。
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
