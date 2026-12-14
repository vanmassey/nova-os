//! Freestanding 16550 UART driver for the COM1 debug port (0x3F8).
//!
//! Useful in QEMU (where `-serial` captures it) and on the occasional
//! machine that still exposes a physical serial port. Port I/O goes through
//! a tiny `asm!` shim so the kernel keeps zero dependencies.

#![allow(dead_code)]

use core::arch::asm;

const COM1: u16 = 0x3F8;

const DATA: u16 = 0;
const IER: u16 = 1;
const FIFO: u16 = 2;
const LINE_CTRL: u16 = 3;
const MODEM_CTRL: u16 = 4;
const LINE_STATUS: u16 = 5;

const LINE_STATUS_THR_EMPTY: u8 = 0x20;

#[inline]
fn outb(port: u16, value: u8) {
    unsafe {
        asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

#[inline]
fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        asm!(
            "in al, dx",
            out("al") value,
            in("dx") port,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

/// Bring COM1 up at 115200 baud, 8N1, FIFO enabled. Safe to call repeatedly.
pub fn init() {
    outb(COM1 + IER, 0x00);
    outb(COM1 + LINE_CTRL, 0x80);
    outb(COM1 + DATA, 0x01);
    outb(COM1 + IER, 0x00);
    outb(COM1 + LINE_CTRL, 0x03);
    outb(COM1 + FIFO, 0xC7);
    outb(COM1 + MODEM_CTRL, 0x0B);
}

/// Write one byte, blocking until the transmit holding register is free.
pub fn write_byte(byte: u8) {
    while inb(COM1 + LINE_STATUS) & LINE_STATUS_THR_EMPTY == 0 {
        core::hint::spin_loop();
    }
    match byte {
        b'\n' => {
            outb(COM1 + DATA, b'\r');
            while inb(COM1 + LINE_STATUS) & LINE_STATUS_THR_EMPTY == 0 {
                core::hint::spin_loop();
            }
            outb(COM1 + DATA, b'\n');
        }
        b => outb(COM1 + DATA, b),
    }
}

pub fn write_str(s: &str) {
    for byte in s.bytes() {
        write_byte(byte);
    }
}
