#!/usr/bin/env bash
set -euo pipefail

KERNEL="${1:-kernel/bzImage}"
INITRD="initramfs/initramfs.cpio.gz"

exec qemu-system-x86_64 \
  -kernel "$KERNEL" \
  -initrd "$INITRD" \
  -append "console=ttyS0 panic=1 quiet" \
  -m 256M \
  -smp 2 \
  -nographic \
  -no-reboot

# port forwards
-netdev user,id=net0,hostfwd=tcp::9000-:9000,hostfwd=udp::9001-:9001 \
-device virtio-net-pci,netdev=net0

-netdev user,id=net0,hostfwd=tcp::9000-:9000,hostfwd=udp::9001-:9001,hostfwd=udp::9002-:9002,hostfwd=tcp::9003-:9003 \
-device virtio-net-pci,netdev=net0