//! Kernel panic handling: report on serial and the framebuffer console,
//! then park the CPU. Interrupts are never enabled before this point, so a
//! plain `cli; hlt` loop is enough to stop the machine.

use core::arch::asm;
use core::fmt::Write;
use core::panic::PanicInfo;

use crate::framebuffer;
use crate::serial;

const PANIC_FG: u32 = 0xFF5F5F;
const PANIC_BG: u32 = 0x101418;

struct SerialAdapter;

impl Write for SerialAdapter {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        serial::write_str(s);
        Ok(())
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    serial::init();
    let mut serial_out = SerialAdapter;
    let _ = writeln!(serial_out, "\n=== NOVA PANIC ===\n{info}\nHalting.");

    framebuffer::with_console(|console| {
        console.set_colors(PANIC_FG, PANIC_BG);
        console.write_str("\n=== NOVA PANIC ===\n");
        let _ = writeln!(console, "{info}");
        console.write_str("Halting.");
    });

    halt()
}

pub fn halt() -> ! {
    loop {
        unsafe {
            asm!("cli", "hlt", options(nomem, nostack, preserves_flags));
        }
    }
}
