#!/usr/bin/env bash
# 把 RuneVox 装进当前用户目录，不需要 sudo。
# 装完：终端输入 runevox，或在应用菜单里搜 RuneVox。
# 卸载见 README。
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
bindir="${HOME}/.local/bin"
apps="${HOME}/.local/share/applications"
icons="${HOME}/.local/share/icons/hicolor/256x256/apps"

mkdir -p "$bindir" "$apps" "$icons"

install -m 755 "$here/runevox" "$bindir/runevox"
install -m 644 "$here/runevox.png" "$icons/runevox.png"

# desktop 文件里的 Exec 要写绝对路径，图标按主题名找
sed "s|@EXEC@|$bindir/runevox|" "$here/runevox.desktop" > "$apps/runevox.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$apps" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "装好了："
echo "  终端启动：$bindir/runevox"
echo "  应用菜单：搜 RuneVox（没出现就重新登录一次桌面会话）"
echo "  想直接试一遍自检：$bindir/runevox --selftest"
