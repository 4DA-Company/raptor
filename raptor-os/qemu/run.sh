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