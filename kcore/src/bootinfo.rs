//! MP3a: o que qualquer boot (BIOS hoje, UEFI/device tree depois) entrega ao kernel.
//! `E820Entry` vira o formato comum do mapa de memoria: os outros boots convertem para ele.
use crate::e820::E820Entry;

pub const MAX_MEMORIA: usize = 64;

#[derive(Clone, Copy)]
pub struct BootInfo { memoria: [E820Entry; MAX_MEMORIA], n: usize, pub disco_boot: u8 }

impl BootInfo {
    pub fn new(disco_boot: u8) -> Self { Self { memoria: [E820Entry::default(); MAX_MEMORIA], n: 0, disco_boot } }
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
