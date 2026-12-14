//! Nova UEFI boot loader.
//!
//! Runs as a UEFI application (`EFI/BOOT/BOOTX64.EFI` on the ESP). It picks
//! the best graphics mode the firmware offers, captures the frame buffer and
//! the final memory map, exits boot services, and calls the kernel. From that
//! point on the firmware is out of the picture: the kernel owns the machine.

#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]

use core::fmt::Write as _;
use uefi::mem::memory_map::{MemoryMap, MemoryMapOwned};
use uefi::prelude::*;
use uefi::proto::console::gop::{GraphicsOutput, Mode, PixelFormat as GopPixelFormat};

use nova_abi::{FramebufferInfo, MemoryRegion, MemoryRegionKind, PixelFormat};

/// Upper bound on memory map entries we forward to the kernel. Real firmware
/// produces a few dozen entries; 512 leaves generous headroom.
const MAX_REGIONS: usize = 512;

static mut REGION_BUF: [MemoryRegion; MAX_REGIONS] = [MemoryRegion {
    start: 0,
    page_count: 0,
    kind: MemoryRegionKind::Reserved,
    attributes: 0,
}; MAX_REGIONS];

struct SerialOut;

impl core::fmt::Write for SerialOut {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        nova::serial::write_str(s);
        Ok(())
    }
}

fn log(args: impl core::fmt::Display) {
    let _ = SerialOut.write_fmt(format_args!("{args}"));
}

#[entry]
fn main() -> Status {
    nova::serial::init();
    log("nova boot: started\n");

    let framebuffer = match init_graphics() {
        Ok(info) => {
            log("nova boot: framebuffer acquired\n");
            Some(info)
        }
        Err(err) => {
            log(format_args!("nova boot: no usable framebuffer ({err})\n"));
            None
        }
    };

    // SAFETY: after this call boot services are gone; we hold no protocol
    // references, no UEFI allocations are freed under us, and the framebuffer
    // stays identity-mapped under the firmware's page tables.
    let memory_map = unsafe { uefi::boot::exit_boot_services(None) };
    log("nova boot: boot services exited\n");

    let region_count = convert_memory_map(&memory_map);

    // SAFETY: REGION_BUF was filled by convert_memory_map, is never touched
    // again, and the kernel only reads the slice for its whole lifetime.
    let regions: &'static [MemoryRegion] = unsafe {
        core::slice::from_raw_parts(
            core::ptr::addr_of!(REGION_BUF) as *const MemoryRegion,
            region_count,
        )
    };

    let boot_info = nova_abi::BootInfo {
        framebuffer,
        memory_regions: regions,
    };

    nova::kernel_main(&boot_info)
}

fn init_graphics() -> Result<FramebufferInfo, uefi::Error> {
    let handle = uefi::boot::get_handle_for_protocol::<GraphicsOutput>()?;
    let mut gop = uefi::boot::open_protocol_exclusive::<GraphicsOutput>(handle)?;

    if let Some(mode) = best_mode(&mut gop) {
        gop.set_mode(&mode)?;
    }

    let mode_info = gop.current_mode_info();
    if mode_info.pixel_format() == GopPixelFormat::BltOnly {
        return Err(uefi::Status::UNSUPPORTED.into());
    }

    let mut frame_buffer = gop.frame_buffer();
    let bitmask = mode_info.pixel_bitmask().unwrap_or_default();
    Ok(FramebufferInfo {
        addr: frame_buffer.as_mut_ptr() as u64,
        size: frame_buffer.size() as u64,
        width: mode_info.resolution().0 as u64,
        height: mode_info.resolution().1 as u64,
        stride_pixels: mode_info.stride() as u64,
        format: match mode_info.pixel_format() {
            GopPixelFormat::Rgb => PixelFormat::Rgb,
            GopPixelFormat::Bgr => PixelFormat::Bgr,
            GopPixelFormat::Bitmask => PixelFormat::Bitmask,
            GopPixelFormat::BltOnly => unreachable!("filtered by best_mode"),
        },
        red_mask: bitmask.red,
        green_mask: bitmask.green,
        blue_mask: bitmask.blue,
    })
}

fn best_mode(gop: &mut GraphicsOutput) -> Option<Mode> {
    let mut best: Option<(usize, Mode)> = None;
    for mode in gop.modes() {
        if mode.info().pixel_format() == GopPixelFormat::BltOnly {
            continue;
        }
        let (w, h) = mode.info().resolution();
        let area = w * h;
        if best.as_ref().is_none_or(|(best_area, _)| area > *best_area) {
            best = Some((area, mode));
        }
    }
    best.map(|(_, mode)| mode)
}

fn convert_memory_map(memory_map: &MemoryMapOwned) -> usize {
    let mut count = 0usize;
    for desc in memory_map.entries() {
        if count >= MAX_REGIONS {
            break;
        }
        let region = MemoryRegion {
            start: desc.phys_start,
            page_count: desc.page_count,
            kind: region_kind(desc.ty),
            attributes: desc.att.bits(),
        };
        // SAFETY: count < MAX_REGIONS by the check above, and REGION_BUF is
        // only accessed from this function before the kernel starts.
        unsafe {
            (core::ptr::addr_of_mut!(REGION_BUF) as *mut MemoryRegion)
                .add(count)
                .write(region);
        }
        count += 1;
    }
    count
}

fn region_kind(ty: uefi::boot::MemoryType) -> MemoryRegionKind {
    use uefi::boot::MemoryType as Mt;
    match ty {
        Mt::CONVENTIONAL => MemoryRegionKind::Usable,
        Mt::LOADER_CODE | Mt::LOADER_DATA => MemoryRegionKind::BootloaderReclaimable,
        Mt::BOOT_SERVICES_CODE | Mt::BOOT_SERVICES_DATA => MemoryRegionKind::Reclaimable,
        Mt::RUNTIME_SERVICES_CODE | Mt::RUNTIME_SERVICES_DATA => MemoryRegionKind::Reserved,
        Mt::ACPI_RECLAIM => MemoryRegionKind::AcpiReclaimable,
        Mt::ACPI_NON_VOLATILE => MemoryRegionKind::AcpiNvStorage,
        Mt::UNUSABLE => MemoryRegionKind::BadMemory,
        Mt::MMIO => MemoryRegionKind::Mmio,
        Mt::MMIO_PORT_SPACE => MemoryRegionKind::MmioPortSpace,
        Mt::PERSISTENT_MEMORY => MemoryRegionKind::Persistent,
        _ => MemoryRegionKind::Reserved,
    }
}
