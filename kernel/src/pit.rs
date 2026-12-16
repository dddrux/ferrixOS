//! Timer PIT 8253/8254 a 100 Hz (IRQ0). `ticks()` conta desde o boot.
use crate::{arch::outb, idt, pic};
use core::sync::atomic::{AtomicU32, Ordering};
pub const HZ: u32 = 100;
static TICKS: AtomicU32 = AtomicU32::new(0);
pub fn init() {
    let div = 1_193_182 / HZ;
    unsafe { outb(0x43, 0x36); outb(0x40, div as u8); outb(0x40, (div >> 8) as u8) }
    idt::set_irq_handler(0, || { let t = TICKS.fetch_add(1, Ordering::SeqCst); if t % 2 == 1 { crate::net::poll(); } crate::input::service(); crate::task::wake_all(); });
    pic::unmask(0);
}
pub fn ticks() -> u32 { TICKS.load(Ordering::SeqCst) }
