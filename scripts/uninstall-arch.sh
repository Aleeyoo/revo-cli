#!/usr/bin/env bash
# revo-cli 卸载脚本（Arch Linux 系）
# 删除 scripts/install-arch.sh 安装的文件；默认保留用户配置。
set -euo pipefail

usage() {
    cat <<'EOF'
用法: scripts/uninstall-arch.sh [选项]

删除 PREFIX（默认 /usr/local）下由 scripts/install-arch.sh 安装的文件。

选项:
  --purge       同时删除用户配置/数据目录与旧模式按钮 hwdb 文件
  -h, --help    显示帮助

环境变量:
  PREFIX        安装前缀（默认 /usr/local）
  SUDO          提权命令（默认 sudo；设为空时直接执行）
EOF
}

PURGE=0
for arg in "$@"; do
    case "$arg" in
        --purge) PURGE=1 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "错误: 未知参数: $arg" >&2; usage >&2; exit 1 ;;
    esac
done

PREFIX="${PREFIX:-/usr/local}"
SUDO="${SUDO-sudo}"
run_root() {
    if [[ -n "$SUDO" ]]; then
        "$SUDO" "$@"
    else
        "$@"
    fi
}

removed=0
remove_file() {
    local path="$1"
    if [[ -e "$path" || -L "$path" ]]; then
        run_root rm -f -- "$path"
        echo "已删除 $path"
        removed=1
    fi
}

remove_tree() {
    local path="$1"
    if [[ -e "$path" ]]; then
        run_root rm -rf -- "$path"
        echo "已删除 $path"
        removed=1
    fi
}

remove_file "$PREFIX/bin/revo"
remove_tree "$PREFIX/share/revo-cli"
remove_file "$PREFIX/share/man/man1/revo.1"
remove_file "$PREFIX/share/bash-completion/completions/revo"
remove_file "$PREFIX/share/zsh/site-functions/_revo"
remove_file "$PREFIX/share/fish/vendor_completions.d/revo.fish"

if [[ "$PURGE" == 1 ]]; then
    CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/revo-cli"
    DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/revo-cli"
    if [[ -e "$CONFIG_DIR" ]]; then
        rm -rf -- "$CONFIG_DIR"
        echo "已删除 $CONFIG_DIR"
    fi
    if [[ -e "$DATA_DIR" ]]; then
        rm -rf -- "$DATA_DIR"
        echo "已删除 $DATA_DIR"
    fi

    HWDB_FILE="/etc/udev/hwdb.d/99-revo-mode-button.hwdb"
    if [[ -e "$HWDB_FILE" ]]; then
        if run_root rm -f -- "$HWDB_FILE" 2>/dev/null; then
            echo "已删除 $HWDB_FILE"
            if command -v systemd-hwdb >/dev/null 2>&1; then
                run_root systemd-hwdb update || true
            fi
        else
            echo "警告: 无法删除 $HWDB_FILE（需要 root 权限）" >&2
        fi
    fi
fi

if [[ "$removed" == 0 ]]; then
    echo "未发现已安装的 revo-cli 文件（PREFIX=$PREFIX）"
else
    echo "卸载完成"
fi
