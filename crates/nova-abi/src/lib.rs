//! Boot-to-kernel ABI for Nova.
//!
//! These structures are shared between the UEFI boot loader (`boot`) and the
//! kernel (`nova`). Everything here is `repr(C)` or otherwise layout-stable so
//! that the handoff remains well-defined when the kernel becomes a separately
//! linked ELF image (milestone 2).

#![no_std]

/// Byte layout of one framebuffer pixel, as reported by UEFI GOP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum PixelFormat {
    /// Byte order in memory is red, green, blue, reserved.
    Rgb,
    /// Byte order in memory is blue, green, red, reserved.
    Bgr,
    /// Component positions given by explicit bitmasks.
    Bitmask,
    /// Only firmware Blt calls may draw; direct pixel access is impossible.
    BltOnly,
}

/// Location and geometry of the GOP frame buffer.
///
/// `addr` points to physical memory that is identity-mapped while the UEFI
/// page tables are still active, which is how the kernel accesses it.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct FramebufferInfo {
    pub addr: u64,
    pub size: u64,
    pub width: u64,
    pub height: u64,
    /// Pixels per scanline; may exceed `width` for alignment.
    pub stride_pixels: u64,
    pub format: PixelFormat,
    /// Red, green, blue masks for `PixelFormat::Bitmask`; zero otherwise.
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
}

/// Classification of one physical memory region, abstracted from UEFI's
/// memory types into the small set the kernel cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum MemoryRegionKind {
    Usable,
    /// Boot loader code and data; reclaimable once the kernel no longer
    /// needs the boot structures.
    BootloaderReclaimable,
    /// Boot services code/data that the firmware lets us reuse after
    /// `ExitBootServices`, but which we treat as reclaimable rather than
    /// freely usable.
    Reclaimable,
    AcpiReclaimable,
    AcpiNvStorage,
    BadMemory,
    Mmio,
    MmioPortSpace,
    Persistent,
    Reserved,
}

/// One entry of the physical memory map.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct MemoryRegion {
    pub start: u64,
    /// Number of 4 KiB pages in the region.
    pub page_count: u64,
    pub kind: MemoryRegionKind,
    /// UEFI memory attributes (`EFI_MEMORY_*`), preserved for later use.
    pub attributes: u64,
}

impl MemoryRegion {
    pub fn end(&self) -> u64 {
        self.start + self.page_count * 4096
    }

    pub fn len_bytes(&self) -> u64 {
        self.page_count * 4096
    }
}

/// Everything the boot loader hands to the kernel entry point.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct BootInfo {
    /// `None` when the firmware only offers a Blt-only framebuffer.
    pub framebuffer: Option<FramebufferInfo>,
    pub memory_regions: &'static [MemoryRegion],
}

impl BootInfo {
    /// Total bytes in regions the kernel may eventually own.
    pub fn usable_bytes(&self) -> u64 {
        self.memory_regions
            .iter()
            .filter(|r| r.kind == MemoryRegionKind::Usable)
            .map(|r| r.len_bytes())
            .sum()
    }
}
