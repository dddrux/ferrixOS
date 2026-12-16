//! Mapa de memoria da BIOS (INT 15h/E820) -> regioes livres alinhadas em 4 KiB, abaixo de 4 GiB.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct E820Entry { pub base: u64, pub len: u64, pub kind: u32, pub acpi: u32 }
pub const USABLE: u32 = 1;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Region { pub start: u32, pub end: u32 }
impl Region { pub fn len(&self) -> u32 { self.end - self.start } }
/// Teto das regioes: 4 GiB menos 1 pagina (o fim exclusivo de u32 nao representa 4 GiB).
const TOP: u64 = (1 << 32) - 4096;
const PAGE: u64 = 4096;

/// Preenche `out` com as regioes usaveis em [min_addr, 4 GiB); regioes reservadas "ganham" de usaveis sobrepostas.
/// Devolve quantas regioes foram escritas. Entradas com bit 0 de `acpi` limpo sao ignoradas (spec ACPI 3.0).
pub fn usable_regions(entries: &[E820Entry], min_addr: u32, out: &mut [Region]) -> usize {
    let mut n = 0;
    for e in entries.iter().filter(|e| e.kind == USABLE && e.acpi & 1 == 1 && e.len > 0) {
        let s = e.base.max(min_addr as u64);
        let end = e.base.saturating_add(e.len).min(TOP);
        let (s, end) = ((s + PAGE - 1) & !(PAGE - 1), end & !(PAGE - 1));
        if s < end && n < out.len() { out[n] = Region { start: s as u32, end: end as u32 }; n += 1; }
    }
    for e in entries.iter().filter(|e| e.kind != USABLE && e.len > 0) {
        let (rs, re) = (e.base & !(PAGE - 1), (e.base.saturating_add(e.len) + PAGE - 1) & !(PAGE - 1));
        let mut i = 0;
        while i < n {
            let r = out[i];
            let (s, en) = (r.start as u64, r.end as u64);
            if re <= s || rs >= en { i += 1; continue; }          // sem sobreposicao
            let left = (s < rs).then(|| Region { start: s as u32, end: rs as u32 });
            let right = (re < en).then(|| Region { start: re as u32, end: en as u32 });
            match (left, right) {
                (None, None) => { out.copy_within(i + 1..n, i); n -= 1; }
                (Some(l), None) => { out[i] = l; i += 1; }
                (None, Some(rr)) => { out[i] = rr; i += 1; }
                (Some(l), Some(rr)) => {
                    out[i] = l; i += 1;
                    if n < out.len() { out.copy_within(i..n, i + 1); out[i] = rr; n += 1; i += 1; }
                }
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(base: u64, len: u64, kind: u32) -> E820Entry { E820Entry { base, len, kind, acpi: 1 } }
    #[test] fn typical_qemu_map() {
        let m = [e(0, 0x9FC00, 1), e(0x9FC00, 0x400, 2), e(0xF0000, 0x10000, 2), e(0x100000, 0x7EE0000, 1), e(0x7FE0000, 0x20000, 2), e(0xFFFC0000, 0x40000, 2)];
        let mut o = [Region::default(); 8];
        let n = usable_regions(&m, 0x100000, &mut o);
        assert_eq!(&o[..n], &[Region { start: 0x100000, end: 0x7FE0000 }]);
    }
    #[test] fn reserved_splits_region() {
        let m = [e(0x100000, 0x1000000, 1), e(0x400000, 0x100000, 2)];
        let mut o = [Region::default(); 8];
        let n = usable_regions(&m, 0x100000, &mut o);
        assert_eq!(&o[..n], &[Region { start: 0x100000, end: 0x400000 }, Region { start: 0x500000, end: 0x1100000 }]);
    }
    #[test] fn clips_above_4gib_and_aligns() {
        let m = [e(0x100800, 0x2000, 1), e(0xFFFE_0000, 0x2_0000_0000, 1)];
        let mut o = [Region::default(); 8];
        let n = usable_regions(&m, 0x100000, &mut o);
        assert_eq!(&o[..n], &[Region { start: 0x101000, end: 0x102000 }, Region { start: 0xFFFE_0000, end: 0xFFFF_F000 }]);
    }
    #[test] fn fully_reserved_vanishes_and_acpi_bit() {
        let mut bad = e(0x200000, 0x1000, 1); bad.acpi = 0;
        let m = [e(0x100000, 0x1000, 1), e(0x100000, 0x1000, 2), bad];
        let mut o = [Region::default(); 4];
        assert_eq!(usable_regions(&m, 0x100000, &mut o), 0);
    }
}
