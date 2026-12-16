//! Controlador HDA + codec simulados (só para testes). A "memória" é RAM comum; o dispositivo
//! age em `delay_us`, que é onde o driver espera.
use crate::{hw::Controller, regs::*, Dma, Hal, PciAddr};
use core::cell::{Cell, RefCell};

#[repr(align(128))] struct M([u8; 0x4000]);

pub struct Fake { pub mmio: *mut u8, pub log: RefCell<Vec<u32>>, pub hp: Cell<bool> }

/// Codec fictício: raiz 0, AFG 1, DAC 2, pino alto-falante 3, pino fone 4.
pub fn answer(v: u32, hp: bool) -> u32 {
    let (nid, id, p) = ((v >> 20) & 0xFF, (v >> 8) & 0xFFF, v & 0xFF);
    match (nid, id, p) {
        (0, 0xF00, 0x00) => 0x11D4_194A,
        (0, 0xF00, 0x04) => 0x0001_0001,
        (1, 0xF00, 0x05) => 1,
        (1, 0xF00, 0x04) => 0x0002_0005,
        (2, 0xF00, 0x09) => 0x0000_000D,
        (2, 0xF00, 0x12) => 0x1F1F,
        (3, 0xF00, 0x09) | (4, 0xF00, 0x09) => 0x0040_0100,
        (3, 0xF00, 0x0C) => 0x0001_0010,
        (4, 0xF00, 0x0C) => 0x14, // saída + detecção de presença
        (4, 0xF09, _) => if hp { 0x8000_0000 } else { 0 },
        (5, 0xF00, 0x09) => 0x0010_010B, // ADC com amp de entrada
        (5, 0xF00, 0x0D) => 0x1F1F, (5, 0xF00, 0x0E) => 1, (5, 0xF02, 0) => 6,
        (6, 0xF00, 0x09) => 0x0040_0000, (6, 0xF00, 0x0C) => 0x1020, (6, 0xF1C, _) => 0x80A0_0000, // mic interno
        (3, 0xF00, 0x0E) | (4, 0xF00, 0x0E) => 1,
        (3, 0xF02, 0) | (4, 0xF02, 0) => 2,
        (3, 0xF1C, _) => 0x8010_0000,
        (4, 0xF1C, _) => 0x0020_0000,
        _ => 0,
    }
}

impl Fake {
    /// `size_cap`: valor inicial de CORBSIZE/RIRBSIZE (0x40 = 256 entradas, 0x20 = 16, 0 = nenhuma).
    pub fn new(size_cap: u8) -> Fake {
        let m = Box::leak(Box::new(M([0; 0x4000]))).0.as_mut_ptr();
        let f = Fake { mmio: m, log: RefCell::new(Vec::new()), hp: Cell::new(false) };
        unsafe { f.w8(CORBSIZE, size_cap); f.w8(RIRBSIZE, size_cap); f.w16(GCAP, 0x4401); f.w16(STATESTS, 1); }
        f
    }
    pub fn controller(&self) -> Controller { Controller { pci: PciAddr { bus: 0, dev: 14, func: 0 }, mmio: self.mmio, mmio_len: 0x4000 } }
    unsafe fn r8(&self, o: usize) -> u8 { self.mmio.add(o).read_volatile() }
    unsafe fn r16(&self, o: usize) -> u16 { (self.mmio.add(o) as *const u16).read_volatile() }
    unsafe fn r32(&self, o: usize) -> u32 { (self.mmio.add(o) as *const u32).read_volatile() }
    unsafe fn w8(&self, o: usize, v: u8) { self.mmio.add(o).write_volatile(v) }
    unsafe fn w16(&self, o: usize, v: u16) { (self.mmio.add(o) as *mut u16).write_volatile(v) }
    unsafe fn w32(&self, o: usize, v: u32) { (self.mmio.add(o) as *mut u32).write_volatile(v) }
    fn step(&self) { unsafe {
        if self.r16(IRS) & 1 != 0 { // comando imediato
            let v = self.r32(ICOI); self.log.borrow_mut().push(v); self.w32(IRII, answer(v, self.hp.get())); self.w16(IRS, 2);
        }
        if self.r8(CORBCTL) & 2 == 0 { return; }
        let (wp, mut rp) = (self.r16(CORBWP) & 0xFF, self.r16(CORBRP) & 0xFF);
        if rp == wp { return; }
        let n = [2u16, 16, 256];
        let (cn, rn) = (n[(self.r8(CORBSIZE) & 3) as usize], n[(self.r8(RIRBSIZE) & 3) as usize]);
        let cb = (self.r32(CORBLBASE) as u64 | (self.r32(CORBUBASE) as u64) << 32) as *const u32;
        let rb = (self.r32(RIRBLBASE) as u64 | (self.r32(RIRBUBASE) as u64) << 32) as *mut u64;
        while rp != wp {
            rp = (rp + 1) % cn;
            let v = cb.add(rp as usize).read_volatile(); self.log.borrow_mut().push(v);
            let rw = ((self.r16(RIRBWP) & 0xFF) + 1) % rn;
            rb.add(rw as usize).write_volatile(answer(v, self.hp.get()) as u64); self.w16(RIRBWP, rw);
        }
        self.w16(CORBRP, rp);
    } }
}

impl Hal for Fake {
    fn pci_read32(&self, b: u8, d: u8, _f: u8, off: u8) -> u32 {
        if (b, d) != (0, 14) { return 0xFFFF_FFFF; }
        match off { 0 => 0x3288_1106, 0x08 => 0x0403_0010, 0x10 => 0xF000_0000, _ => 0 }
    }
    fn pci_write32(&mut self, _: u8, _: u8, _: u8, _: u8, _: u32) {}
    fn map_phys(&mut self, _: u64, _: usize) -> *mut u8 { self.mmio }
    fn dma_alloc(&mut self, len: usize, align: usize) -> Option<Dma> {
        let l = std::alloc::Layout::from_size_align(len, align.max(8)).ok()?;
        let p = unsafe { std::alloc::alloc_zeroed(l) };
        if p.is_null() { return None; }
        Some(Dma { virt: p, phys: p as u64, len })
    }
    fn delay_us(&self, _: u32) { self.step() }
}
