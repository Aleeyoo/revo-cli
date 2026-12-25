#!/usr/bin/env bash
# revo-cli 安装脚本（Arch Linux 系）
# 安装到 /usr/local（不归 pacman 管）；卸载见 README「升级与卸载」。
set -euo pipefail

cd "$(dirname "$0")/.."

echo "==> 检查 Rust 工具链"
if ! command -v cargo >/dev/null 2>&1; then
    echo "错误: 未找到 cargo。请先安装：sudo pacman -S rust" >&2
    exit 1
fi

echo "==> 编译 release（--locked 保证可复现）"
cargo build --release --locked

BIN="target/release/revo"
DEST_BIN="/usr/local/bin/revo"
DEST_SHARE="/usr/local/share/revo-cli"

echo "==> 安装二进制到 ${DEST_BIN}"
sudo install -Dm755 "$BIN" "$DEST_BIN"

echo "==> 安装文档"
sudo install -Dm644 README.md "$DEST_SHARE/README.md"
sudo install -Dm644 LICENSE "$DEST_SHARE/LICENSE"
sudo install -Dm644 man/revo.1 /usr/local/share/man/man1/revo.1

echo "==> 生成 shell 补全"
if command -v bash >/dev/null 2>&1; then
    "$BIN" completions bash | sudo tee /usr/local/share/bash-completion/completions/revo >/dev/null 2>&1 || true
fi

echo
echo "安装完成：revo"
echo "试试："
echo "  revo status"
echo "  revo info"
echo
echo "可选（提升硬件可写性）："
echo "  # 1) EC 写入（风扇曲线 / EC 键盘灯需要）"
echo "  sudo modprobe ec_sys write_support=1"
echo "  echo 'options ec_sys write_support=1' | sudo tee /etc/modprobe.d/revo-ec.conf"
echo "  # 2) power-profiles-daemon（功耗模式切换）"
echo "  sudo pacman -S power-profiles-daemon"
