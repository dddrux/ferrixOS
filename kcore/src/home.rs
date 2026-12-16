//! Particao HOME do pendrive (tipo MBR 0xDA): dois slots A/B; cada um = 1 setor de cabecalho + um tar de /home e /root.
//! A gravacao vai sempre no slot mais antigo, com o cabecalho por ultimo: queda de energia preserva o anterior.
pub const KIND: u8 = 0xDA;
/// Slot minimo/padrao (32 MiB): a imagem de `make` declara 2 slots; o gravar-usb.sh estica a particao ate o fim do pendrive.
pub const SLOT_SECTORS: u32 = 65536;
/// Setores de cada slot A/B numa particao HOME de `part_sectors` setores (metade, multiplo de 8).
pub fn slot_sectors(part_sectors: u32) -> u32 { (part_sectors / 2) & !7 }
/// Maior tar que cabe num slot (1 setor e o cabecalho).
pub fn max_tar(slot_sectors: u32) -> usize { (slot_sectors as usize).saturating_sub(1) * 512 }
const MAGIC: &[u8; 12] = b"FERRIXHOME1\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head { pub seq: u32, pub len: u32, pub sum: u32 }

/// Adler-32 incremental.
#[derive(Clone, Copy)]
pub struct Adler(u32, u32);
impl Adler {
    pub fn new() -> Self { Adler(1, 0) }
    pub fn update(&mut self, d: &[u8]) {
        let (mut a, mut b) = (self.0, self.1);
        for c in d.chunks(5000) { for &x in c { a += x as u32; b += a } a %= 65521; b %= 65521 }
        *self = Adler(a, b);
    }
    pub fn finish(&self) -> u32 { self.1 << 16 | self.0 }
}
pub fn sum(d: &[u8]) -> u32 { let mut a = Adler::new(); a.update(d); a.finish() }
pub fn format(h: Head) -> [u8; 512] {
    let mut s = [0u8; 512];
    s[..12].copy_from_slice(MAGIC);
    for (i, v) in [h.seq, h.len, h.sum].iter().enumerate() { s[12 + i * 4..16 + i * 4].copy_from_slice(&v.to_le_bytes()) }
    s
}
pub fn parse(s: &[u8], max_tar: usize) -> Option<Head> {
    if s.len() < 24 || &s[..12] != MAGIC { return None }
    let w = |o: usize| u32::from_le_bytes([s[o], s[o + 1], s[o + 2], s[o + 3]]);
    let h = Head { seq: w(12), len: w(16), sum: w(20) };
    if h.len as usize <= max_tar && h.len % 512 == 0 { Some(h) } else { None }
}
/// Cabecalho ustar de uma entrada (`kind`: b'0' arquivo, b'5' pasta). `None` se o nome passar de 99 bytes.
pub fn tar_header(name: &str, kind: u8, size: usize) -> Option<[u8; 512]> {
    if name.is_empty() || name.len() > 99 { return None }
    fn oct(out: &mut [u8], mut v: usize) { for b in out.iter_mut().rev() { *b = b'0' + (v & 7) as u8; v >>= 3 } }
    let mut h = [0u8; 512];
    h[..name.len()].copy_from_slice(name.as_bytes());
    oct(&mut h[100..107], if kind == b'5' { 0o755 } else { 0o644 });
    oct(&mut h[124..135], size);
    h[156] = kind;
    h[257..263].copy_from_slice(b"ustar\0"); h[263..265].copy_from_slice(b"00");
    h[148..156].fill(b' ');
    let s: usize = h.iter().map(|&c| c as usize).sum();
    oct(&mut h[148..154], s); h[154] = 0;
    Some(h)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn cabecalho() {
        let h = Head { seq: 7, len: 1024, sum: 99 };
        assert_eq!(parse(&format(h), 4096), Some(h));
        assert_eq!(parse(&format(h), 512), None);
        assert_eq!(parse(&[0u8; 512], 4096), None);
        assert_eq!((slot_sectors(131072), slot_sectors(15_000_001), max_tar(65536)), (65536, 7_500_000, 65535 * 512));
        let mut a = Adler::new(); a.update(b"Wiki"); a.update(b"pedia"); assert_eq!(a.finish(), 0x11E60398);
        assert_eq!(sum(b"Wikipedia"), 0x11E60398);
    }
    #[test] fn tar_ida_e_volta() {
        let mut v = std::vec::Vec::new();
        v.extend_from_slice(&tar_header("home/live/a.gba", b'0', 3).unwrap()); v.extend_from_slice(b"abc"); v.resize(1024, 0);
        v.resize(2048, 0);
        let e: std::vec::Vec<_> = crate::tar::entries(&v).map(Result::unwrap).collect();
        assert_eq!((e.len(), e[0].name, e[0].data), (1, "home/live/a.gba", &b"abc"[..]));
        assert!(tar_header(&"x".repeat(100), b'0', 0).is_none());
    }
}
