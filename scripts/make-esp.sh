#!/usr/bin/env bash
# Build a FAT EFI System Partition image containing the Nova boot loader.
# Usage: scripts/make-esp.sh [output.img]
set -euo pipefail

OUT="${1:-esp.img}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
EFI="$ROOT/target/x86_64-unknown-uefi/release/bootx64.efi"

if [[ ! -f "$EFI" ]]; then
    echo "boot loader not found; run:" >&2
    echo "  cargo build --release --target x86_64-unknown-uefi" >&2
    exit 1
fi

if ! command -v mformat >/dev/null 2>&1; then
    echo "mtools is required (e.g. 'apt install mtools' or 'brew install mtools')" >&2
    exit 1
fi

rm -f "$OUT"
dd if=/dev/zero of="$OUT" bs=1M count=64 status=none
mformat -i "$OUT" ::
mmd -i "$OUT" ::/EFI
mmd -i "$OUT" ::/EFI/BOOT
mcopy -i "$OUT" "$EFI" ::/EFI/BOOT/BOOTX64.EFI
echo "ESP image written to $OUT (EFI/BOOT/BOOTX64.EFI)"
