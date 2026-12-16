//! Liga o engine 2D da Chrome9 (`viachrome9::accel`) ao console (`fb::fill_rect` e `fb::scroll`).
//! Desligado no boot: `accel on` roda um autoteste fora da tela antes. Registradores NAO validados no hardware.
use crate::tprintln;
use alloc::{format, string::String};
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering::{Acquire, Relaxed, Release}};
use viachrome9::accel::{Engine, Mmio, Target};

static STATE: AtomicU8 = AtomicU8::new(0); // 0 desligado, 1 ligado, 2 travou
static BUSY: AtomicBool = AtomicBool::new(false); // reentrancia (IRQ/panic imprimindo): cai no software
static mut HW: Option<(Engine<Mmio>, Target)> = None;
const MIN_PIXELS: usize = 4096; // abaixo disso o MMIO custa mais que a CPU

fn with<T>(f: impl FnOnce(&mut Option<(Engine<Mmio>, Target)>) -> T) -> Option<T> {
    if BUSY.swap(true, Acquire) { return None }
    let r = f(unsafe { &mut *core::ptr::addr_of_mut!(HW) });
    BUSY.store(false, Release);
    Some(r)
}

pub fn off() { STATE.store(0, Relaxed) }

pub fn on() -> Result<(), &'static str> {
    let m = crate::fb::mode().ok_or("framebuffer desligado")?;
    let d = crate::pci::all().into_iter().find(|d| d.vendor == viachrome9::VIA_VENDOR && d.device == viachrome9::CHROME9_HC3).ok_or("Chrome9 (1106:3371) nao encontrada")?;
    let rd = |o| crate::pci::read32(d.bus, d.dev, d.func, o);
    let (cmd, fb, mmio) = (rd(0x04), rd(0x10) & !0xF, rd(0x14) & !0xF);
    if cmd & 2 == 0 || !(0xC000_0000..0xFF7F_0000).contains(&mmio) { return Err("BAR1 (MMIO) indisponivel") }
    let base = m.base.checked_sub(fb).filter(|&b| b < 0x1000_0000 && b % 8 == 0).ok_or("framebuffer fora da BAR0")?;
    let screen = Target { off: base, pitch: m.pitch, w: m.w, h: m.h };
    if !screen.valid() { return Err("passo de linha nao suportado pelo engine") }
    // area de teste: logo depois da tela visivel
    let skip = (m.pitch * m.h + 4095) & !4095;
    STATE.store(0, Relaxed);
    with(|hw| {
        let mut e = Engine::new(unsafe { Mmio::new(mmio as usize as *mut u8) });
        if e.regs_dead() { return Err("MMIO nao responde") }
        e.reset();
        let ok = unsafe { e.selftest((m.base + skip) as usize as *mut u32, base + skip) };
        if !ok { return Err(if e.dead { "autoteste: engine nao terminou (timeout)" } else { "autoteste: pixels errados" }) }
        *hw = Some((e, screen));
        Ok(())
    }).unwrap_or(Err("engine ocupado"))?;
    STATE.store(1, Relaxed);
    Ok(())
}

fn run(f: impl FnOnce(&mut Engine<Mmio>, Target) -> bool) -> bool {
    if STATE.load(Relaxed) != 1 { return false }
    with(|hw| match hw {
        Some((e, t)) => { let ok = f(e, *t); if e.dead { STATE.store(2, Relaxed) } ok }
        None => false,
    }).unwrap_or(false)
}
/// `true` se o engine fez o preenchimento; `false` = o chamador desenha por software.
pub fn fill(x: usize, y: usize, w: usize, h: usize, c: u32) -> bool {
    w.saturating_mul(h) >= MIN_PIXELS && run(|e, t| e.fill(t, x, y, w, h, c).is_ok())
}
pub fn copy(sx: usize, sy: usize, dx: usize, dy: usize, w: usize, h: usize) -> bool {
    w.saturating_mul(h) >= MIN_PIXELS && run(|e, t| e.copy(t, t, sx, sy, dx, dy, w, h).is_ok())
}

pub fn cmd(uid: u32, args: &[&str]) {
    match args {
        [] | ["status"] => tprintln!("{}", info()),
        ["on"] if uid == 0 => match on() { Ok(()) => tprintln!("accel: ligada (autoteste ok)"), Err(e) => tprintln!("accel: {}", e) },
        ["off"] if uid == 0 => { off(); tprintln!("accel: desligada") }
        ["on"] | ["off"] => tprintln!("accel: precisa de root"),
        _ => tprintln!("uso: accel [status|on|off]"),
    }
}
pub fn info() -> String {
    format!("aceleracao 2D: {}", match STATE.load(Relaxed) { 1 => "ligada", 2 => "desligada (engine travou)", _ => "desligada" })
}
