#!/usr/bin/env bash
# Boot the Nova ESP image under QEMU with OVMF (UEFI) firmware.
# Usage: scripts/run-qemu.sh [esp.img]
set -euo pipefail

OUT="${1:-esp.img}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [[ ! -f "$OUT" ]]; then
    "$ROOT/scripts/make-esp.sh" "$OUT"
fi

command -v qemu-system-x86_64 >/dev/null 2>&1 || {
    echo "qemu-system-x86_64 not found (e.g. 'apt install qemu-system-x86 ovmf')" >&2
    exit 1
}

OVMF_CODE=""
for candidate in \
    /usr/share/OVMF/OVMF_CODE.fd \
    /usr/share/OVMF/OVMF_CODE_4M.fd \
    /usr/share/ovmf/OVMF.fd \
    /usr/share/qemu/OVMF_CODE.fd \
    /opt/homebrew/share/ovmf/OVMF_CODE.fd; do
    if [[ -f "$candidate" ]]; then
        OVMF_CODE="$candidate"
        break
    fi
done
[[ -n "$OVMF_CODE" ]] || { echo "OVMF firmware not found; install ovmf" >&2; exit 1; }
OVMF_VARS="$(dirname "$OVMF_CODE")/OVMF_VARS.fd"
[[ -f "$OVMF_VARS" ]] || OVMF_VARS="$(dirname "$OVMF_CODE")/OVMF.fd"

VARS_COPY="$(mktemp -t ovmf-vars-XXXXXX.fd)"
cp "$OVMF_VARS" "$VARS_COPY"
trap 'rm -f "$VARS_COPY"' EXIT

exec qemu-system-x86_64 \
    -machine q35 \
    -m 512M \
    -drive if=pflash,format=raw,readonly=on,file="$OVMF_CODE" \
    -drive if=pflash,format=raw,file="$VARS_COPY" \
    -drive format=raw,file="$OUT" \
    -serial stdio \
    -display gtk \
    -no-reboot
