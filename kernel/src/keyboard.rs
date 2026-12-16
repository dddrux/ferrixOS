//! Teclado PS/2 (IRQ1): decodifica scancodes (kcore::scancode) para uma fila de teclas.
use crate::{arch::inb, idt, pic, sync::IrqLock};
use kcore::{ring::Ring, scancode::{Decoder, Key, Layout}};

#[cfg(feature = "us-layout")] const LAYOUT: Layout = Layout::Us;
#[cfg(not(feature = "us-layout"))] const LAYOUT: Layout = Layout::Abnt2;

struct State { dec: Decoder, q: Ring<Key, 128> }
static KBD: IrqLock<State> = IrqLock::new(State { dec: Decoder::new(LAYOUT), q: Ring::new() });
pub fn init() {
    for _ in 0..32 { unsafe { if inb(0x64) & 1 == 0 { break } inb(0x60); } }          // descarta byte velho do BIOS (senao a IRQ1 nunca dispara)
    idt::set_irq_handler(1, || { if unsafe { inb(0x64) } & 0x21 != 0x01 { return } let sc = unsafe { inb(0x60) }; crate::input::kbd_scancode(sc); KBD.lock(|s| if let Some(k) = s.dec.feed(sc) { s.q.push(k); }) });
    pic::unmask(1);
}
pub fn read_key() -> Option<Key> {
    KBD.lock(|s| {
        if unsafe { inb(0x64) } & 0x21 == 0x01 {                                        // reserva por polling: dado de teclado pendente
            let sc = unsafe { inb(0x60) }; if let Some(k) = s.dec.feed(sc) { s.q.push(k); }
        }
        s.q.pop()
    })
}
pub fn set_layout(us: bool) { KBD.lock(|s| s.dec.set_layout(if us { Layout::Us } else { Layout::Abnt2 })) }
/// Bloqueia (com hlt) ate vir uma tecla.
pub fn wait_key() -> Key { loop { if let Some(k) = read_key() { return k } crate::fb::blink(); crate::task::idle() } }
/// Espera `ms` milissegundos sem perder teclas (descarta o que chegar).
pub fn sleep_ms(ms: u32) { let end = crate::pit::ticks().wrapping_add(ms / (1000 / crate::pit::HZ)); while (crate::pit::ticks().wrapping_sub(end) as i32) < 0 { read_key(); crate::task::idle() } }
/// Descarta as teclas pendentes (ao sair de um programa que usou o teclado cru).
pub fn drain() { while read_key().is_some() {} }
