//! PIC 8259 remapeado: IRQ0..7 -> vetores 0x20..0x27, IRQ8..15 -> 0x28..0x2F.
use crate::arch::{inb, io_wait, outb};
pub fn init() {
    unsafe {
        outb(0x20, 0x11); io_wait(); outb(0xA0, 0x11); io_wait();
        outb(0x21, 0x20); io_wait(); outb(0xA1, 0x28); io_wait();
        outb(0x21, 4); io_wait(); outb(0xA1, 2); io_wait();
        outb(0x21, 1); io_wait(); outb(0xA1, 1); io_wait();
        outb(0x21, 0xFF); outb(0xA1, 0xFF);                     // tudo mascarado ate alguem habilitar
    }
}
pub fn unmask(irq: u8) {
    unsafe {
        let (port, bit) = if irq < 8 { (0x21, irq) } else { outb(0x21, inb(0x21) & !4); (0xA1, irq - 8) };   // cascata IRQ2
        outb(port, inb(port) & !(1 << bit));
    }
}
pub fn eoi(irq: u8) { unsafe { if irq >= 8 { outb(0xA0, 0x20) } outb(0x20, 0x20) } }
/// Mascaras atuais (mestre, escravo).
pub fn masks() -> (u8, u8) { unsafe { (inb(0x21), inb(0xA1)) } }
/// Reprograma os offsets de vetor e as mascaras (usado so em volta de chamadas ao BIOS, que espera IRQ0..7 = 0x08..0x0F).
pub fn remap(master: u8, slave: u8, mask_m: u8, mask_s: u8) {
    unsafe {
        outb(0x20, 0x11); io_wait(); outb(0xA0, 0x11); io_wait();
        outb(0x21, master); io_wait(); outb(0xA1, slave); io_wait();
        outb(0x21, 4); io_wait(); outb(0xA1, 2); io_wait();
        outb(0x21, 1); io_wait(); outb(0xA1, 1); io_wait();
        outb(0x21, mask_m); outb(0xA1, mask_s);
    }
}
