//! Text console drawn directly into the UEFI GOP frame buffer.
//!
//! Glyphs come from an 8x8 bitmap font rendered at an integer scale so the
//! result stays crisp on the laptop's 1366x768 panel (2x gives a 170x48
//! console, 3x gives 113x32).

use crate::sync::SpinLock;
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, Ordering};
use font8x8::UnicodeFonts;
use nova_abi::{FramebufferInfo, PixelFormat};

const GLYPH_W: usize = 8;
const GLYPH_H: usize = 8;
const SCALE: usize = 2;
const CELL_W: usize = GLYPH_W * SCALE;
const CELL_H: usize = GLYPH_H * SCALE;

const DEFAULT_FG: u32 = 0xE8EDF2;
const DEFAULT_BG: u32 = 0x101418;

pub struct FramebufferConsole {
    info: FramebufferInfo,
    col: usize,
    row: usize,
    cols: usize,
    rows: usize,
    fg: u32,
    bg: u32,
}

// The console owns the only pointer to the frame buffer and all access is
// serialized through the spin lock in this module, so moving it around
// (and, later, across cores) is sound.
unsafe impl Send for FramebufferConsole {}

impl FramebufferConsole {
    /// # Safety
    ///
    /// `info.addr` must point to `info.size` bytes of accessible,
    /// identity-mapped frame buffer memory for the rest of the kernel's
    /// lifetime, and `info.format` must not be `PixelFormat::BltOnly`.
    pub unsafe fn new(info: FramebufferInfo) -> Self {
        assert!(info.format != PixelFormat::BltOnly, "Blt-only framebuffer");
        let mut console = Self {
            info,
            col: 0,
            row: 0,
            cols: (info.width as usize) / CELL_W,
            rows: (info.height as usize) / CELL_H,
            fg: DEFAULT_FG,
            bg: DEFAULT_BG,
        };
        console.clear();
        console
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn set_colors(&mut self, fg: u32, bg: u32) {
        self.fg = fg;
        self.bg = bg;
    }

    pub fn clear(&mut self) {
        for y in 0..self.info.height as usize {
            for x in 0..self.info.width as usize {
                self.put_px(x, y, self.bg);
            }
        }
        self.col = 0;
        self.row = 0;
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.newline(),
            b'\r' => self.col = 0,
            0x08 => {
                if self.col > 0 {
                    self.col -= 1;
                    self.draw_cell(self.col, self.row, b' ');
                }
            }
            byte => {
                if self.col >= self.cols {
                    self.newline();
                }
                self.draw_cell(self.col, self.row, byte);
                self.col += 1;
            }
        }
    }

    pub fn write_str(&mut self, s: &str) {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
    }

    fn newline(&mut self) {
        self.col = 0;
        self.row += 1;
        if self.row >= self.rows {
            self.scroll_up();
            self.row = self.rows - 1;
        }
    }

    fn scroll_up(&mut self) {
        let bytes_per_px = 4usize;
        let stride_bytes = self.info.stride_pixels as usize * bytes_per_px;
        let scroll_bytes = CELL_H * stride_bytes;
        let visible_bytes = self.rows * CELL_H * stride_bytes;
        if scroll_bytes >= visible_bytes {
            self.clear();
            return;
        }
        let base = self.info.addr as usize;
        unsafe {
            core::ptr::copy::<u8>(
                (base + scroll_bytes) as *const u8,
                base as *mut u8,
                visible_bytes - scroll_bytes,
            );
        }
        self.col = 0;
        for col in 0..self.cols {
            self.draw_cell(col, self.rows - 1, b' ');
        }
    }

    fn draw_cell(&mut self, col: usize, row: usize, byte: u8) {
        let glyph = glyph_for(byte);
        let px0 = col * CELL_W;
        let py0 = row * CELL_H;
        for (gy, &bits) in glyph.iter().enumerate() {
            for gx in 0..GLYPH_W {
                let color = if (bits >> gx) & 1 == 1 {
                    self.fg
                } else {
                    self.bg
                };
                for sy in 0..SCALE {
                    for sx in 0..SCALE {
                        self.put_px(px0 + gx * SCALE + sx, py0 + gy * SCALE + sy, color);
                    }
                }
            }
        }
    }

    fn put_px(&mut self, x: usize, y: usize, rgb: u32) {
        let r = (rgb >> 16) as u8;
        let g = (rgb >> 8) as u8;
        let b = rgb as u8;
        let packed = match self.info.format {
            PixelFormat::Rgb => (b as u32) | ((g as u32) << 8) | ((r as u32) << 16),
            PixelFormat::Bgr => (r as u32) | ((g as u32) << 8) | ((b as u32) << 16),
            PixelFormat::Bitmask => pack_bitmask(&self.info, r, g, b),
            PixelFormat::BltOnly => return,
        };
        let offset = (y * self.info.stride_pixels as usize + x) * 4;
        if offset + 4 <= self.info.size as usize {
            unsafe {
                ((self.info.addr as usize + offset) as *mut u32).write_volatile(packed.to_le());
            }
        }
    }
}

fn pack_bitmask(info: &FramebufferInfo, r: u8, g: u8, b: u8) -> u32 {
    expand_mask(info.red_mask, r) | expand_mask(info.green_mask, g) | expand_mask(info.blue_mask, b)
}

fn expand_mask(mask: u32, value: u8) -> u32 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let contiguous = mask >> shift;
    let width = 32 - contiguous.leading_zeros();
    let scaled = ((value as u32) * ((1u32 << width) - 1)) / 255;
    scaled << shift
}

impl Write for FramebufferConsole {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        FramebufferConsole::write_str(self, s);
        Ok(())
    }
}

fn glyph_for(byte: u8) -> [u8; GLYPH_W] {
    if (0x20..0x7F).contains(&byte) {
        if let Some(glyph) = font8x8::BASIC_FONTS.get(byte as char) {
            return glyph;
        }
    }
    font8x8::BASIC_FONTS.get('?').unwrap_or([0x3C; GLYPH_W])
}

static CONSOLE: SpinLock<Option<FramebufferConsole>> = SpinLock::new(None);
static CONSOLE_READY: AtomicBool = AtomicBool::new(false);

/// # Safety
///
/// Same contract as [`FramebufferConsole::new`]; call once, from boot.
pub unsafe fn init_console(info: FramebufferInfo) {
    let console = unsafe { FramebufferConsole::new(info) };
    let mut guard = CONSOLE.lock();
    *guard = Some(console);
    drop(guard);
    CONSOLE_READY.store(true, Ordering::Release);
}

pub fn console_ready() -> bool {
    CONSOLE_READY.load(Ordering::Acquire)
}

/// Like [`with_console`], but returns a value, or `default` when no console
/// exists.
pub fn with_console_ret<T>(default: T, f: impl FnOnce(&mut FramebufferConsole) -> T) -> T {
    if !console_ready() {
        return default;
    }
    let mut guard = CONSOLE.lock();
    match guard.as_mut() {
        Some(console) => f(console),
        None => default,
    }
}

/// Write to the framebuffer console when one exists; silently drop otherwise
/// so early and Blt-only systems still boot (serial output remains available).
pub fn with_console(f: impl FnOnce(&mut FramebufferConsole)) {
    if !console_ready() {
        return;
    }
    let mut guard = CONSOLE.lock();
    if let Some(console) = guard.as_mut() {
        f(console);
    }
}
