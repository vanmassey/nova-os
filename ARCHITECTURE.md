# Architecture

## Boot flow (milestone 1)

```
firmware (UEFI)
  │  loads EFI/BOOT/BOOTX64.EFI from the ESP and runs it
  ▼
boot crate (UEFI application)
  1. init COM1 serial for diagnostics
  2. locate GraphicsOutput protocol, pick the largest non-Blt-only mode, set it
  3. capture FramebufferInfo (addr, size, resolution, stride, pixel format)
  4. ExitBootServices with the final memory map
  5. translate UEFI memory types into nova-abi MemoryRegionKind values
  6. build BootInfo { framebuffer, memory_regions } and call kernel_main
  ▼
nova kernel
  7. framebuffer console: 8x8 font at 2x scale, scrolling, fmt::Write
  8. print boot summary, park the CPU in a cli/hlt loop
```

After step 4 the firmware is completely out of the picture. The frame buffer
stays reachable because UEFI page tables identity-map physical memory; the
kernel replaces those page tables in milestone 3 and must map the framebuffer
explicitly from then on.

## Crates

- **`nova-abi`** — pure data definitions shared by boot and kernel. `repr(C)`
  and layout-stable on purpose: in milestone 2 the kernel becomes its own ELF
  binary and these structures cross a real binary boundary.
- **`boot`** — the only UEFI-aware code. Everything UEFI-related (protocols,
  memory types, boot services) is confined here and translated into
  `nova-abi` types before the kernel sees it.
- **`nova`** — the kernel proper, `#![no_std]`, zero dependencies except the
  bitmap font. Currently a library linked into the boot image; it grows its
  own binary target in milestone 2.

## Design rules

- The kernel never calls UEFI. `nova-abi` is the only import between the two
  sides, so the loader is replaceable (e.g. by a disk-based ELF loader) and
  the kernel stays testable.
- Hardware access is written from scratch (`asm!`-based port I/O) and lives
  in small, named modules (`serial.rs`, `framebuffer.rs`).
- No global allocator in the kernel yet; allocation arrives with the physical
  and virtual memory managers (milestone 3), built on the memory map we
  already collect.

## Roadmap

| Milestone | Goal | Notes |
|---|---|---|
| 1 ✅ | UEFI boot + framebuffer console | done |
| 2 | Kernel as separate ELF, loaded from the ESP | boot loader gains a FAT reader and ELF loader; kernel target becomes `x86_64-unknown-none` |
| 3 | Memory management | physical frame allocator from the memory map, kernel page tables, HHDM, heap allocator |
| 4 | Interrupts | IDT, exception handlers with full register dumps, LAPIC timer, PIT |
| 5 | Input | keyboard via polling/PS2 or USB stack as available on the Aspire |
| 6 | Scheduling | per-CPU run queues, cooperative then preemptive threads |
| 7 | User space | syscalls, ELF user programs, a simple init |

## Hardware notes (Acer Aspire ES1-571-C55X)

- 64-bit UEFI with GOP graphics; the panel is 1366x768.
- Celeron 2957U (2 cores, no turbo, SSE4.2, no AVX): keep early code x86_64
  baseline; performance work should assume in-order cores.
- 4 GiB DDR3L soldered + one SO-DIMM slot; the 1 TB HDD is the real
  bottleneck and the first thing to replace with a SATA SSD.
- No exposed serial port; use QEMU/OVMF for serial debugging.
