#!/usr/bin/env bash
# revo-cli 安装脚本（Arch Linux 系）
# 默认安装到 /usr/local（不归 pacman 管）；卸载见 scripts/uninstall-arch.sh。
set -euo pipefail

usage() {
    cat <<'EOF'
用法: scripts/install-arch.sh [选项]

把 revo 安装到 PREFIX（默认 /usr/local）。

选项:
  -h, --help    显示帮助

环境变量:
  PREFIX        安装前缀（默认 /usr/local）
  SUDO          提权命令（默认 sudo；设为空时直接执行）
  SKIP_BUILD=1  跳过 cargo build
EOF
}

case "${1:-}" in
    -h|--help) usage; exit 0 ;;
    "") ;;
    *) echo "错误: 未知参数: $1" >&2; usage >&2; exit 1 ;;
esac

cd "$(dirname "$0")/.."

if [[ "${SKIP_BUILD:-0}" != 1 ]]; then
    echo "==> 检查 Rust 工具链"
    if ! command -v cargo >/dev/null 2>&1; then
        echo "错误: 未找到 cargo。请先安装：sudo pacman -S rust" >&2
        exit 1
    fi

    echo "==> 编译 release（--locked 保证可复现）"
    cargo build --release --locked
fi

BIN="target/release/revo"
if [[ ! -x "$BIN" ]]; then
    echo "错误: 未找到可执行文件 $BIN（请先运行 cargo build --release --locked）" >&2
    exit 1
fi

PREFIX="${PREFIX:-/usr/local}"
SUDO="${SUDO-sudo}"
run_install() {
    if [[ -n "$SUDO" ]]; then
        "$SUDO" "$@"
    else
        "$@"
    fi
}

DEST_BIN="$PREFIX/bin/revo"
DEST_SHARE="$PREFIX/share/revo-cli"
DEST_MAN="$PREFIX/share/man/man1/revo.1"

echo "==> 安装二进制到 ${DEST_BIN}"
run_install install -Dm755 "$BIN" "$DEST_BIN"

echo "==> 安装文档"
for doc in README.md LICENSE docs/CLI-API.md; do
    if [[ -f "$doc" ]]; then
        run_install install -Dm644 "$doc" "$DEST_SHARE/$(basename "$doc")"
    fi
done
run_install install -Dm644 man/revo.1 "$DEST_MAN"

echo "==> 生成 shell 补全"
TMPDIR_COMP="$(mktemp -d)"
trap 'rm -rf "$TMPDIR_COMP"' EXIT
if "$BIN" completions bash > "$TMPDIR_COMP/revo.bash" 2>/dev/null; then
    run_install install -Dm644 "$TMPDIR_COMP/revo.bash" "$PREFIX/share/bash-completion/completions/revo"
else
    echo "警告: 生成 bash 补全失败，已跳过" >&2
fi
if "$BIN" completions zsh > "$TMPDIR_COMP/_revo" 2>/dev/null; then
    run_install install -Dm644 "$TMPDIR_COMP/_revo" "$PREFIX/share/zsh/site-functions/_revo"
else
    echo "警告: 生成 zsh 补全失败，已跳过" >&2
fi
if "$BIN" completions fish > "$TMPDIR_COMP/revo.fish" 2>/dev/null; then
    run_install install -Dm644 "$TMPDIR_COMP/revo.fish" "$PREFIX/share/fish/vendor_completions.d/revo.fish"
else
    echo "警告: 生成 fish 补全失败，已跳过" >&2
fi

echo
echo "安装完成：${DEST_BIN}"
echo "试试："
echo "  revo status"
echo "  revo info"
echo
echo "卸载："
echo "  ./scripts/uninstall-arch.sh"
echo
echo "可选（提升硬件可写性）："
echo "  # 1) EC 写入（风扇曲线 / EC 键盘灯需要）"
echo "  sudo modprobe acpi_call"
echo "  echo 'acpi_call' | sudo tee /etc/modules-load.d/revo-acpi.conf"
echo "  # 或使用 ec_sys:"
echo "  sudo modprobe ec_sys write_support=1"
echo "  echo 'options ec_sys write_support=1' | sudo tee /etc/modprobe.d/revo-ec.conf"
echo "  # 2) power-profiles-daemon（功耗模式切换）"
echo "  sudo pacman -S power-profiles-daemon"
