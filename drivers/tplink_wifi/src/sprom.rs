//! SPROM dos chips SSB/PCI (BCM4311): MAC, revisao e boardflags. Offsets e CRC8 conforme ssb/pci.c do Linux 6.6.
//! Suporta as revisoes 1 a 5 (64 palavras), as do BCM4311. Sem hardware aqui dentro: `ler` recebe a leitura de palavras.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sprom { pub rev: u8, pub mac: [u8; 6], pub bfl: u32 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErroSprom { Vazia, Crc, Revisao(u8) }

pub const PALAVRAS: usize = 64;

/// CRC8 refletido, polinomio 0xAB (equivale a tabela do ssb), valor inicial 0xFF e inversao final.
fn crc8(w: &[u16; PALAVRAS]) -> u8 {
    let mut crc = 0xFFu8;
    let bytes = w[..PALAVRAS - 1].iter().flat_map(|p| [*p as u8, (*p >> 8) as u8]).chain([w[PALAVRAS - 1] as u8]);
    for b in bytes {
        let mut c = crc ^ b;
        for _ in 0..8 { c = if c & 1 != 0 { (c >> 1) ^ 0xAB } else { c >> 1 }; }
        crc = c;
    }
    crc ^ 0xFF
}

pub fn ler(mut palavra: impl FnMut(usize) -> u16) -> Result<Sprom, ErroSprom> {
    let mut w = [0u16; PALAVRAS];
    for (i, p) in w.iter_mut().enumerate() { *p = palavra(i); }
    if w.iter().all(|&p| p == 0xFFFF || p == 0) { return Err(ErroSprom::Vazia) }
    let rev = w[PALAVRAS - 1] as u8;
    if !(1..=5).contains(&rev) { return Err(ErroSprom::Revisao(rev)) }
    if crc8(&w) != (w[PALAVRAS - 1] >> 8) as u8 { return Err(ErroSprom::Crc) }
    // (palavra do MAC, palavra de boardflags baixa, alta ou 0 se nao existe)
    let (m, lo, hi) = match rev { 1 => (0x24, 0x39, 0), 2 => (0x24, 0x39, 0x1C), 3 => (0x25, 0x39, 0x1C), 4 => (0x26, 0x22, 0x23), _ => (0x29, 0x25, 0x26) };
    let mut mac = [0u8; 6];
    for i in 0..3 { mac[2 * i] = (w[m + i] >> 8) as u8; mac[2 * i + 1] = w[m + i] as u8; }
    let bfl = w[lo] as u32 | if hi != 0 { (w[hi] as u32) << 16 } else { 0 };
    Ok(Sprom { rev, mac, bfl })
}

#[cfg(test)] mod tests {
    use super::*;
    fn imagem(rev: u8) -> [u16; PALAVRAS] {
        let mut w = [0x1111u16; PALAVRAS];
        w[0x29] = 0x0016; w[0x2A] = 0xCF12; w[0x2B] = 0x3456; w[0x25] = 0xBEEF; w[0x26] = 0x0001;
        w[PALAVRAS - 1] = rev as u16;
        let c = crc8(&w); w[PALAVRAS - 1] |= (c as u16) << 8; w
    }
    #[test] fn rev5_mac_e_flags() {
        let w = imagem(5);
        let s = ler(|i| w[i]).unwrap();
        assert_eq!((s.rev, s.mac, s.bfl), (5, [0x00, 0x16, 0xCF, 0x12, 0x34, 0x56], 0x0001_BEEF));
    }
    #[test] fn crc_errado_e_vazia() {
        let mut w = imagem(5); w[3] ^= 1;
        assert_eq!(ler(|i| w[i]), Err(ErroSprom::Crc));
        assert_eq!(ler(|_| 0xFFFF), Err(ErroSprom::Vazia));
        assert_eq!(ler(|i| if i == 63 { 9 } else { 0x1111 }), Err(ErroSprom::Revisao(9)));
    }
}
