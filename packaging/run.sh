#!/usr/bin/env bash
# RuneVox 启动脚本：检查图形会话后在原地启动，不改动系统
set -eu

here="$(cd "$(dirname "$0")" && pwd)"

if [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    echo "没有图形会话：DISPLAY 和 WAYLAND_DISPLAY 都是空的。" >&2
    echo "请在桌面终端里运行，或先登录图形界面。" >&2
    exit 1
fi

if [ ! -x "$here/runevox" ]; then
    chmod +x "$here/runevox" 2>/dev/null || true
fi

exec "$here/runevox" "$@"
