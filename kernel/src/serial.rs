//! UART 16550 (COM1, 115200 8N1): console de depuracao e saida dos testes.
use crate::arch::{inb, outb};
const COM1: u16 = 0x3F8;
pub fn init() {
    unsafe {
        outb(COM1 + 1, 0); outb(COM1 + 3, 0x80); outb(COM1, 1); outb(COM1 + 1, 0);   // divisor 1 = 115200
        outb(COM1 + 3, 0x03); outb(COM1 + 2, 0xC7); outb(COM1 + 4, 0x0B);
    }
}
pub fn write_byte(b: u8) {
    unsafe {
        let mut spin = 0u32;
        while inb(COM1 + 5) & 0x20 == 0 { spin += 1; if spin > 100_000 { return } }   // sem UART (ex.: notebook): nao trava
        outb(COM1, b);
    }
}
