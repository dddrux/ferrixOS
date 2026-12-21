//! Timer PIT 8253/8254 a 100 Hz (IRQ0). `ticks()` conta desde o boot; `micros()` interpola com o TSC (kcore::clock).
//! Sleeps abaixo de ~12 ms usam o timer fino: a interrupcao periodica do RTC (IRQ8, 1024 Hz), ligada so enquanto houver dormente.
use crate::{arch::{self, inb, outb}, idt, pic};
use core::{cell::UnsafeCell, sync::atomic::{AtomicBool, AtomicU32, Ordering}};
pub const HZ: u32 = 100;
const PERIOD_US: u32 = 1_000_000 / HZ;
static TICKS: AtomicU32 = AtomicU32::new(0);
static HAS_TSC: AtomicBool = AtomicBool::new(false);
struct Clk(UnsafeCell<kcore::clock::Tsc>);
unsafe impl Sync for Clk {}                                  // so e tocado com IRQs desligadas (handler da IRQ0 ou `irq_save`)
static CLK: Clk = Clk(UnsafeCell::new(kcore::clock::Tsc::new()));
#[inline] fn rdtsc() -> u64 { crate::arch::rdtsc() }
pub fn init() {
    HAS_TSC.store(arch::cpuid(1).3 & 0x10 != 0, Ordering::Relaxed);
    let div = 1_193_182 / HZ;
    unsafe { outb(0x43, 0x34); outb(0x40, div as u8); outb(0x40, (div >> 8) as u8) }
    idt::set_irq_handler(0, || {
        let t = TICKS.fetch_add(1, Ordering::SeqCst); crate::task::idle_tick(); crate::som::tick();
        if HAS_TSC.load(Ordering::Relaxed) {
            let c = rdtsc(); unsafe { (*CLK.0.get()).on_tick(c, PERIOD_US) }
            let d = (c as u32).wrapping_sub(LAST.swap(c as u32, Ordering::Relaxed)); // ciclos neste tick
            if d > 0 && d < 200_000_000 { let o = DELTA.load(Ordering::Relaxed); DELTA.store(if o == 0 { d } else { (o * 7 + d) / 8 }, Ordering::Relaxed) }
        }
        if t % 2 == 1 { crate::net::poll(); } crate::input::service(); crate::task::wake_all();
    });
    pic::unmask(0);
    idt::set_irq_handler(8, fine_irq);
}
pub fn ticks() -> u32 { TICKS.load(Ordering::SeqCst) }
/// Frequencia do nucleo em MHz: ciclos de TSC entre dois ticks do PIT (media movel, atualizada na IRQ0); 0 sem TSC. Mostra se a CPU esta presa num P-state baixo.
pub fn cpu_mhz() -> u32 { DELTA.load(Ordering::Relaxed) / PERIOD_US }
static DELTA: AtomicU32 = AtomicU32::new(0);
static LAST: AtomicU32 = AtomicU32::new(0);
/// Microssegundos desde o boot, monotonico. Com TSC: tick * 10000 + fracao interpolada (sem E/S de porta, ~20 ciclos).
/// Sem TSC: contador do canal 0 (latch), que pode recuar ate 10 ms com a IRQ0 pendente.
pub fn micros() -> u64 {
    if HAS_TSC.load(Ordering::Relaxed) {
        let was = arch::irq_save();
        let m = unsafe { (*CLK.0.get()).micros(ticks(), rdtsc(), PERIOD_US) };
        arch::irq_restore(was);
        return m;
    }
    let div = 1_193_182 / HZ;
    loop {
        let t1 = ticks();
        let c = unsafe { outb(0x43, 0x00); let lo = inb(0x40) as u32; let hi = inb(0x40) as u32; hi << 8 | lo };
        if ticks() == t1 { return t1 as u64 * PERIOD_US as u64 + div.saturating_sub(c) as u64 * 1_000_000 / 1_193_182 }
    }
}

// ---- timer fino: RTC periodico (IRQ8) a 1024 Hz, so ligado enquanto algum processo dorme menos de ~12 ms ----
static NEXT: AtomicU32 = AtomicU32::new(0);                  // menor prazo pendente (micros, 32 bits com wrap); 0 = nenhum
fn cmos(r: u8) -> u8 { unsafe { outb(0x70, r); inb(0x71) } }
fn cmos_w(r: u8, v: u8) { unsafe { outb(0x70, r); outb(0x71, v) } }
fn reached(now: u32, dl: u32) -> bool { (now.wrapping_sub(dl) as i32) >= 0 }
/// Pede uma interrupcao fina por volta de `end` (micros). O dormente continua acordando a cada tick de 10 ms, como antes.
pub fn fine_arm(end: u64) {
    let was = arch::irq_save();
    let e = (end as u32).max(1);
    let n = NEXT.load(Ordering::Relaxed);
    if n == 0 || reached(n, e) { NEXT.store(e, Ordering::Relaxed) }
    if n == 0 {
        cmos_w(0x0A, (cmos(0x0A) & 0xF0) | 6);                // 1024 Hz
        cmos_w(0x0B, cmos(0x0B) | 0x40);                      // PIE
        cmos(0x0C);
        pic::unmask(8);
    }
    arch::irq_restore(was);
}
fn fine_irq() {
    cmos(0x0C);                                              // reg C: rearma a interrupcao
    let n = NEXT.load(Ordering::Relaxed);
    if n == 0 { cmos_w(0x0B, cmos(0x0B) & !0x40); return }
    if reached(micros() as u32, n) {
        NEXT.store(0, Ordering::Relaxed);
        cmos_w(0x0B, cmos(0x0B) & !0x40);                    // desliga; quem ainda espera chama fine_arm de novo
        crate::task::wake_all();
    }
}
