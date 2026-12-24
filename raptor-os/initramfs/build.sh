#!/usr/bin/env bash
set -euo pipefail

TARGET="x86_64-unknown-linux-musl"
ROOTFS="$(pwd)/initramfs/rootfs"

cargo build --release --target "$TARGET" -p raptor-init -p raptord

rm -rf "$ROOTFS"
mkdir -p "$ROOTFS"/{proc,sys,dev}

cp "target/$TARGET/release/raptor-init" "$ROOTFS/init"
cp "target/$TARGET/release/raptord" "$ROOTFS/raptord"
chmod +x "$ROOTFS/init" "$ROOTFS/raptord"

(
  cd "$ROOTFS"
  find . -print0 | cpio --null -ov --format=newc | gzip -9 > ../initramfs.cpio.gz
)

echo "Built initramfs/initramfs.cpio.gz"