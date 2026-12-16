//! Alocador de quadros fisicos (4 KiB) por bitmap. O armazenamento do bitmap e do chamador (estatico no kernel).
pub const PAGE: u32 = 4096;
pub struct FrameAlloc<'a> { bits: &'a mut [u32], free: u32, hint: usize }

impl<'a> FrameAlloc<'a> {
    /// Cobre `bits.len()*32` quadros a partir do endereco 0. Tudo comeca RESERVADO; use `add_region`.
    pub fn new(bits: &'a mut [u32]) -> Self { bits.fill(!0); FrameAlloc { bits, free: 0, hint: 0 } }
    pub fn capacity_frames(&self) -> u32 { self.bits.len() as u32 * 32 }
    pub fn free_frames(&self) -> u32 { self.free }
    fn range(&self, start: u32, end: u32) -> (u32, u32) { ((start + PAGE - 1) / PAGE, (end / PAGE).min(self.capacity_frames())) }
    fn is_used(&self, f: u32) -> bool { self.bits[(f / 32) as usize] >> (f % 32) & 1 == 1 }
    fn set(&mut self, f: u32, used: bool) {
        let (w, b) = ((f / 32) as usize, f % 32);
        let was = self.bits[w] >> b & 1 == 1;
        if was == used { return; }
        if used { self.bits[w] |= 1 << b; self.free -= 1 } else { self.bits[w] &= !(1 << b); self.free += 1 }
    }
    /// Libera [start,end) (so quadros inteiros dentro do intervalo).
    pub fn add_region(&mut self, start: u32, end: u32) { let (a, b) = self.range(start, end); for f in a..b { self.set(f, false) } }
    /// Reserva [start,end) (quadros que tocam o intervalo).
    pub fn reserve(&mut self, start: u32, end: u32) {
        let (a, b) = (start / PAGE, ((end as u64 + PAGE as u64 - 1) / PAGE as u64).min(self.capacity_frames() as u64) as u32);
        for f in a..b { self.set(f, true) }
    }
    /// Um quadro; devolve o endereco fisico.
    pub fn alloc(&mut self) -> Option<u32> {
        let n = self.bits.len();
        for k in 0..n {
            let w = (self.hint + k) % n;
            if self.bits[w] != !0 {
                let b = (!self.bits[w]).trailing_zeros();
                let f = w as u32 * 32 + b;
                self.set(f, true); self.hint = w;
                return Some(f * PAGE);
            }
        }
        None
    }
    /// `count` quadros contiguos (para DMA/tabelas); devolve o endereco do primeiro.
    pub fn alloc_contig(&mut self, count: u32) -> Option<u32> {
        if count == 0 { return None; }
        let (mut run, mut first) = (0u32, 0u32);
        for f in 0..self.capacity_frames() {
            if self.is_used(f) { run = 0; continue; }
            if run == 0 { first = f }
            run += 1;
            if run == count { for g in first..first + count { self.set(g, true) } return Some(first * PAGE); }
        }
        None
    }
    /// Devolve um quadro. Retorna false em endereco invalido/desalinhado/ja livre (double free).
    pub fn free(&mut self, addr: u32) -> bool {
        if addr % PAGE != 0 || addr / PAGE >= self.capacity_frames() || !self.is_used(addr / PAGE) { return false; }
        self.set(addr / PAGE, false); true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn alloc_free_roundtrip() {
        let mut st = [0u32; 64];
        let mut a = FrameAlloc::new(&mut st);
        assert_eq!(a.alloc(), None);
        a.add_region(0x10000, 0x20000);
        assert_eq!(a.free_frames(), 16);
        let x = a.alloc().unwrap(); let y = a.alloc().unwrap();
        assert!(x >= 0x10000 && y >= 0x10000 && x != y && x % 4096 == 0);
        assert_eq!(a.free_frames(), 14);
        assert!(a.free(x)); assert!(!a.free(x)); assert!(!a.free(0x123));
        assert_eq!(a.free_frames(), 15);
    }
    #[test] fn exhaustion_and_reserve() {
        let mut st = [0u32; 8];
        let mut a = FrameAlloc::new(&mut st);
        a.add_region(0, 0x8000); a.reserve(0x2000, 0x3001);       // reserva 2 quadros (0x2000 e 0x3000)
        assert_eq!(a.free_frames(), 8 - 2);
        let mut got = std::vec::Vec::new();
        while let Some(p) = a.alloc() { got.push(p) }
        assert_eq!(got.len(), 6); assert!(!got.contains(&0x2000) && !got.contains(&0x3000));
        assert_eq!(a.free_frames(), 0);
    }
    #[test] fn contiguous_skips_holes() {
        let mut st = [0u32; 8];
        let mut a = FrameAlloc::new(&mut st);
        a.add_region(0, 0x10000); a.reserve(0x3000, 0x4000);
        assert_eq!(a.alloc_contig(3), Some(0));                  // 0,1,2 cabem antes do buraco
        assert_eq!(a.alloc_contig(4), Some(0x4000));             // depois do buraco
        assert_eq!(a.alloc_contig(100), None);
    }
    #[test] fn region_outside_capacity_is_clipped() {
        let mut st = [0u32; 1];                                   // 32 quadros = 128 KiB
        let mut a = FrameAlloc::new(&mut st);
        a.add_region(0x10000, 0x100000);
        assert_eq!(a.free_frames(), 16);
    }
}
