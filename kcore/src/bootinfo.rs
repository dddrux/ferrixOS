//! MP3a: o que qualquer boot (BIOS hoje, UEFI/device tree depois) entrega ao kernel.
//! `E820Entry` vira o formato comum do mapa de memoria: os outros boots convertem para ele.
use crate::e820::E820Entry;

pub const MAX_MEMORIA: usize = 64;

#[derive(Clone, Copy)]
pub struct BootInfo { memoria: [E820Entry; MAX_MEMORIA], n: usize, pub disco_boot: u8, pub rsdp: Option<u64>, pub video: Option<Video> }

impl BootInfo {
    pub fn new(disco_boot: u8) -> Self { Self { memoria: [E820Entry::default(); MAX_MEMORIA], n: 0, disco_boot, rsdp: None, video: None } }
    /// Entradas alem do limite sao ignoradas.
    pub fn adiciona(&mut self, e: E820Entry) { if self.n < MAX_MEMORIA { self.memoria[self.n] = e; self.n += 1 } }
    pub fn mapa(&self) -> &[E820Entry] { &self.memoria[..self.n] }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn guarda_ate_o_limite() {
        let mut b = BootInfo::new(0x80);
        assert!(b.mapa().is_empty());
        for i in 0..70 { b.adiciona(E820Entry { base: i, ..Default::default() }) }
        assert_eq!((b.mapa().len(), b.mapa()[63].base, b.disco_boot), (MAX_MEMORIA, 63, 0x80));
    }
}


/// Framebuffer linear de 32 bits. Endereços físicos permanecem u64 em IA32.
#[derive(Clone, Copy, Debug)]
pub struct Video {
    pub base: u64,
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub rgb: bool,
}

impl Video {
    pub fn fits(&self, bytes: usize) -> bool {
        self.width >= 320 && self.height >= 200 && self.stride >= self.width &&
        self.base != 0 && self.base % 4 == 0 &&
        self.stride.checked_mul(self.height).and_then(|n| n.checked_mul(4))
            .is_some_and(|n| n <= bytes && self.base.checked_add(n as u64).is_some_and(|end| end <= usize::MAX as u64))
    }
}

#[test]
fn bounded_framebuffer() {
    let mut v = Video { base: 4096, width: 640, height: 480, stride: 672, rgb: false };
    assert!(v.fits(672*480*4));
    assert!(!v.fits(640*480*4));
    v.stride = usize::MAX;
    assert!(!v.fits(usize::MAX));
}
