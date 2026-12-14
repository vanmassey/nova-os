//! Nova kernel.
//!
//! The kernel is built as a `no_std` library and linked into the UEFI boot
//! image. [`kernel_main`] runs after boot services have been exited, holding
//! a [`BootInfo`] describing the framebuffer and physical memory map. When
//! the kernel becomes a separately loaded ELF image (milestone 2), this crate
//! gains its own binary target and the boot loader hands over raw pointers.

#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod framebuffer;
pub mod panic;
pub mod serial;
pub mod sync;

use core::fmt::Write;

use nova_abi::{BootInfo, PixelFormat};

/// Marker printed over serial so automated boot tests can detect success.
pub const BOOT_OK_MARKER: &str = "NOVA_BOOT_OK";

pub fn kernel_main(boot_info: &BootInfo) -> ! {
    serial::init();
    serial::write_str("\nnova: kernel entered, boot services exited\n");

    match boot_info.framebuffer {
        Some(fb) if fb.format != PixelFormat::BltOnly => {
            // SAFETY: the boot loader guarantees the framebuffer address is
            // valid, in bounds, and identity-mapped for the kernel's lifetime.
            unsafe { framebuffer::init_console(fb) };
        }
        _ => serial::write_str("nova: no direct framebuffer (Blt-only)\n"),
    }

    framebuffer::with_console(|console| {
        console.set_colors(0x7EE787, 0x101418);
        console.write_str("Nova OS\n");
        console.set_colors(0xE8EDF2, 0x101418);
    });

    match boot_info.framebuffer {
        Some(fb) => {
            let line = core::format_args!(
                "nova: framebuffer {}x{}, stride {}, {:?}\n",
                fb.width,
                fb.height,
                fb.stride_pixels,
                fb.format
            );
            serial_write(line);
        }
        None => serial::write_str("nova: no direct framebuffer (Blt-only)\n"),
    }

    let usable_mib = boot_info.usable_bytes() / (1024 * 1024);
    serial_write(core::format_args!(
        "nova: {} memory regions, {} MiB usable\n",
        boot_info.memory_regions.len(),
        usable_mib
    ));

    let banner = core::format_args!(
        "nova: {} | console {}x{} cells | {} MiB RAM\n{}",
        env!("CARGO_PKG_VERSION"),
        framebuffer::with_console_ret(0, |c| c.cols()),
        framebuffer::with_console_ret(0, |c| c.rows()),
        usable_mib,
        BOOT_OK_MARKER,
    );
    serial_write(banner);

    framebuffer::with_console(|console| {
        console.write_str("Boot OK. Kernel is idle (halt loop).\n");
    });

    panic::halt()
}

fn serial_write(args: core::fmt::Arguments<'_>) {
    struct Adapter;
    impl core::fmt::Write for Adapter {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            serial::write_str(s);
            Ok(())
        }
    }
    let _ = Adapter.write_fmt(args);
}
