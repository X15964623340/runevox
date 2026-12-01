#!/usr/bin/env bash
# 打一个 Linux 客户端包：dist/runevox-<版本>-linux-x86_64/
# 以及同名 tar.gz。包里是单文件二进制 + 启动/安装脚本 + 图标 + 说明。
set -euo pipefail

# rustup 装在用户目录时，非交互脚本里常常找不到 cargo
export PATH="$HOME/.cargo/bin:$PATH"

root="$(cd "$(dirname "$0")/.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)"
name="runevox-${version}-linux-x86_64"
out="$root/dist/$name"

cd "$root"
cargo build --release

rm -rf "$out"
mkdir -p "$out"

install -m 755 target/release/runevox "$out/runevox"
install -m 755 packaging/run.sh "$out/run.sh"
install -m 755 packaging/install.sh "$out/install.sh"
install -m 644 packaging/runevox.desktop "$out/runevox.desktop"
install -m 644 media/icon-256.png "$out/runevox.png"
install -m 644 packaging/CLIENT-README.md "$out/README.md"
install -m 644 LICENSE "$out/LICENSE"

tar -C "$root/dist" -czf "$root/dist/$name.tar.gz" "$name"

echo "客户端包：dist/$name"
echo "压缩包：  dist/$name.tar.gz"
du -sh "$out" "$root/dist/$name.tar.gz"
