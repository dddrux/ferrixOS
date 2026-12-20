//! hda2133: driver de áudio `no_std` portável (sem `alloc`, sem dependências).
//! O kernel só implementa o trait `Hal`. ESQUELETO: ver README para o estado.
#![cfg_attr(not(test), no_std)]

pub const VIA_VENDOR: u16 = 0x1106;
pub const VX800_HDA: u16 = 0x3288; // controlador HD Audio (a confirmar com a varredura PCI)
pub const ADI_VENDOR: u16 = 0x11D4;
pub const AD1984A: u16 = 0x194A; // codec citado no INF do sp38873 (ADIHdAud.inf)

/// Região de memória para DMA (física contígua, sem cache).
#[derive(Debug, Clone, Copy)]
pub struct Dma { pub virt: *mut u8, pub phys: u64, pub len: usize }

/// Interface mínima que o seu kernel precisa fornecer.
pub trait Hal {
    fn pci_read32(&self, bus: u8, dev: u8, func: u8, off: u8) -> u32;
    fn pci_write32(&mut self, bus: u8, dev: u8, func: u8, off: u8, v: u32);
    /// Mapeia região física (MMIO, sem cache) e devolve ponteiro virtual; nulo se falhar.
    fn map_phys(&mut self, phys: u64, len: usize) -> *mut u8;
    /// Memória física contígua, zerada, alinhada em `align`; `None` se falhar.
    fn dma_alloc(&mut self, len: usize, align: usize) -> Option<Dma>;
    fn delay_us(&self, us: u32);
    /// Escreve de volta/invalida o cache da CPU (DMA do controlador pode nao dar snoop). Padrao: nada.
    fn flush_cache(&self) {}
    /// Como `flush_cache`, mas so para um trecho (usado a cada escrita de audio).
    fn flush_range(&self, _p: *const u8, _len: usize) { self.flush_cache() }
    /// Diagnostico: uma linha de log (o kernel imprime no console e no log persistente). Padrao: ignora.
    fn trace(&self, _a: core::fmt::Arguments) {}
}

pub mod regs;
pub mod hw;
pub mod corb;
pub mod codec;
pub mod stream;
pub mod pcm;
pub mod audio;
pub mod adi;
pub mod ring;
#[cfg(test)] mod fake;

#[derive(Debug, Clone, Copy)]
pub struct PciAddr { pub bus: u8, pub dev: u8, pub func: u8 }

/// Varre o PCI atrás do controlador HD Audio (ID conhecido ou classe 0x0403 da VIA).
pub fn probe<H: Hal>(h: &H) -> Option<PciAddr> {
    let mut outro = None; // 1o controlador HDA (classe 0x0403) de outro fabricante (ex.: Intel ICH6 do QEMU); a VIA tem prioridade
    for bus in 0..=255u8 { for dev in 0..32u8 {
        let id = h.pci_read32(bus, dev, 0, 0);
        if id & 0xFFFF == 0xFFFF { continue; }
        let class = h.pci_read32(bus, dev, 0, 0x08) >> 16;
        if id & 0xFFFF == VIA_VENDOR as u32 {
            if (id >> 16) as u16 == VX800_HDA || class == 0x0403 { return Some(PciAddr { bus, dev, func: 0 }); }
        } else if class == 0x0403 && outro.is_none() { outro = Some(PciAddr { bus, dev, func: 0 }); }
    }}
    outro
}

#[cfg(test)]
mod t {
    use super::*;
    struct F;
    impl Hal for F {
        fn pci_read32(&self, b: u8, d: u8, _f: u8, off: u8) -> u32 {
            match (b, d, off) { (0, 14, 0) => 0x3288_1106, (0, 14, 8) => 0x0403_0010, _ => 0xFFFF_FFFF }
        }
        fn pci_write32(&mut self, _: u8, _: u8, _: u8, _: u8, _: u32) {}
        fn map_phys(&mut self, _: u64, _: usize) -> *mut u8 { core::ptr::null_mut() }
        fn dma_alloc(&mut self, _: usize, _: usize) -> Option<Dma> { None }
        fn delay_us(&self, _: u32) {}
    }
    #[test] fn acha_controlador() { let a = probe(&F).unwrap(); assert_eq!((a.bus, a.dev), (0, 14)); }
}
