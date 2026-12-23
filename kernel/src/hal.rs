//! `Hal` do kernel para os drivers (viachrome9, hda2133). MMIO por mapeamento identidade no i686.
use crate::{arch, pci};
use alloc::alloc::{alloc_zeroed, Layout};
pub struct KHal;
/// Diagnostico: com isso ligado, cada linha de `trace` do hda2133 e gravada no LOG.TXT na hora (sobrevive a travamento).
pub static FLUSH_TRACE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
pub fn delay_us(us: u32) { for _ in 0..us { arch::io_wait() } }       // ~1 us por io_wait
pub fn dma_alloc(len: usize, align: usize) -> *mut u8 {
    match Layout::from_size_align(len.max(1), align.max(16)) { Ok(l) => unsafe { alloc_zeroed(l) }, Err(_) => core::ptr::null_mut() }
}
fn map(phys: u64, len: usize) -> *mut u8 {
    // Todo o intervalo deve caber no espaço de endereços i686.
    if len == 0 || phys > (1u64 << 32) - len as u64 { return core::ptr::null_mut() }
    phys as usize as *mut u8
}
impl viachrome9::Hal for KHal {
    fn pci_read32(&self, b: u8, d: u8, f: u8, o: u8) -> u32 { pci::read32(b, d, f, o) }
    fn pci_write32(&mut self, b: u8, d: u8, f: u8, o: u8, v: u32) { pci::write32(b, d, f, o, v) }
    fn map_phys(&mut self, p: u64, len: usize) -> *mut u8 { map(p, len) }
    fn delay_us(&self, us: u32) { delay_us(us) }
    fn outb(&mut self, p: u16, v: u8) { unsafe { arch::outb(p, v) } }
    fn inb(&self, p: u16) -> u8 { unsafe { arch::inb(p) } }
}
impl hda2133::Hal for KHal {
    fn pci_read32(&self, b: u8, d: u8, f: u8, o: u8) -> u32 { pci::read32(b, d, f, o) }
    fn pci_write32(&mut self, b: u8, d: u8, f: u8, o: u8, v: u32) { pci::write32(b, d, f, o, v) }
    fn map_phys(&mut self, p: u64, len: usize) -> *mut u8 { map(p, len) }
    fn dma_alloc(&mut self, len: usize, align: usize) -> Option<hda2133::Dma> {
        let p = dma_alloc(len, align); if p.is_null() { None } else { Some(hda2133::Dma { virt: p, phys: p as usize as u64, len }) }
    }
    fn flush_cache(&self) { arch::wbinvd() }
    fn flush_range(&self, p: *const u8, n: usize) { arch::flush_range(p, n) }
    fn delay_us(&self, us: u32) { delay_us(us) }
    fn trace(&self, a: core::fmt::Arguments) { crate::console::_print(a); crate::console::_print(format_args!("\n")); if FLUSH_TRACE.load(core::sync::atomic::Ordering::Relaxed) { crate::klog::flush_quiet() } }
}
