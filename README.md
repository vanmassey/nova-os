# Nova OS

A hobby operating system for x86_64 UEFI machines, written in Rust from
scratch. First target hardware: an Acer Aspire ES1-571-C55X (Celeron 2957U,
4 GiB RAM, 1366x768 panel) booted from a USB stick.

## Current status

**Milestone 1 — done.** The UEFI boot loader finds the best graphics mode,
captures the frame buffer and the final memory map, exits boot services, and
hands control to the kernel, which draws a framebuffer text console and logs
a boot summary over the COM1 serial port.

```
nova: kernel entered, boot services exited
nova: framebuffer 1366x768, stride 1366, Bgr
nova: 47 memory regions, 3561 MiB usable
NOVA_BOOT_OK
```

## Build

You need Rust (stable, the repo pins the target via `rust-toolchain.toml`):

```sh
cargo build --release --target x86_64-unknown-uefi
```

## Run

In QEMU (needs `qemu-system-x86_64`, OVMF and `mtools`):

```sh
./scripts/run-qemu.sh
```

On real hardware:

1. Build and create the ESP image: `./scripts/make-esp.sh esp.img`.
2. Either `dd` the image to a USB stick, or install
   [Ventoy](https://www.ventoy.net) on the stick and drop
   `target/x86_64-unknown-uefi/release/bootx64.efi` onto it as
   `EFI/BOOT/BOOTX64.EFI`.
3. Boot the machine, press **F12** for the boot menu, pick the USB entry
   (enable "UEFI" boot mode in BIOS setup with **F2** if needed).

There is no serial port on the Aspire; the serial log is for QEMU and for
machines that still have one. Everything the kernel says on serial is also
drawn on the screen.

## Layout

| Path | What it is |
|---|---|
| `crates/boot` | UEFI application: GOP setup, memory map, `ExitBootServices`, handoff |
| `crates/nova` | The kernel: framebuffer console, serial driver, panic handling |
| `crates/nova-abi` | The boot-to-kernel handoff structures shared by both |
| `scripts/` | ESP image creation and QEMU runner |
| `.github/workflows/ci.yml` | Format, clippy, release build, and a headless QEMU boot test |

See [ARCHITECTURE.md](ARCHITECTURE.md) for the boot flow and the roadmap.

## License

MIT
