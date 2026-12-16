//! Particao de log do pendrive: MBR, BPB FAT16, busca de FERRIX.LOG na raiz, cadeia contigua e cabecalho de texto do log.
//! Logica pura (sem I/O): o kernel le os setores e entrega os bytes; o `mkimage` usa `format_header` para criar o arquivo.

pub const NAME83: &[u8; 11] = b"FERRIX  LOG";
pub const LABEL: &[u8; 11] = b"FERRIXLOG  ";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Part { pub boot: u8, pub kind: u8, pub lba: u32, pub sectors: u32 }

/// As 4 entradas da tabela de particoes (bytes 446..510 do setor 0). `None` se faltar a assinatura 55AA.
pub fn mbr_parts(s: &[u8]) -> Option<[Part; 4]> {
    if s.len() < 512 || s[510] != 0x55 || s[511] != 0xAA { return None; }
    let mut r = [Part::default(); 4];
    for (i, p) in r.iter_mut().enumerate() {
        let e = &s[446 + i * 16..462 + i * 16];
        *p = Part { boot: e[0], kind: e[4], lba: u32le(&e[8..]), sectors: u32le(&e[12..]) };
    }
    Some(r)
}

fn u16le(b: &[u8]) -> u16 { u16::from_le_bytes([b[0], b[1]]) }
fn u32le(b: &[u8]) -> u32 { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bpb { pub spc: u8, pub reserved: u16, pub nfats: u8, pub root_entries: u16, pub fat_sectors: u16 }

impl Bpb {
    /// FAT16 com setores de 512 bytes e o rotulo `FERRIXLOG`; qualquer outra coisa e rejeitada.
    pub fn parse(s: &[u8]) -> Option<Bpb> {
        if s.len() < 512 || s[510] != 0x55 || s[511] != 0xAA || u16le(&s[11..]) != 512 { return None; }
        let b = Bpb { spc: s[13], reserved: u16le(&s[14..]), nfats: s[16], root_entries: u16le(&s[17..]), fat_sectors: u16le(&s[22..]) };
        let ok = b.spc != 0 && b.spc.is_power_of_two() && b.reserved != 0 && b.nfats != 0 && b.root_entries != 0 && b.fat_sectors != 0;
        if ok && &s[43..54] == LABEL { Some(b) } else { None }
    }
    pub fn root_start(&self) -> u32 { self.reserved as u32 + self.nfats as u32 * self.fat_sectors as u32 }
    pub fn root_sectors(&self) -> u32 { (self.root_entries as u32 * 32 + 511) / 512 }
    pub fn data_start(&self) -> u32 { self.root_start() + self.root_sectors() }
    /// Setor (relativo ao inicio da particao) do cluster `c` (>= 2).
    pub fn cluster_sector(&self, c: u32) -> u32 { self.data_start() + (c - 2) * self.spc as u32 }
    pub fn cluster_bytes(&self) -> u32 { self.spc as u32 * 512 }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Scan { Found { first: u16, size: u32 }, More, End }

/// Procura `NAME83` nas 16 entradas de um setor do diretorio raiz. `End` = achou o marcador de fim (0x00).
pub fn scan_root(sector: &[u8]) -> Scan {
    for e in sector.chunks_exact(32).take(16) {
        if e[0] == 0 { return Scan::End; }
        if e[0] != 0xE5 && e[11] & 0x18 == 0 && &e[..11] == NAME83 { return Scan::Found { first: u16le(&e[26..]), size: u32le(&e[28..]) }; }
    }
    Scan::More
}

/// A cadeia de `n` clusters a partir de `first` e sequencial (c -> c+1) e termina em fim-de-cadeia?
/// `fat(c)` devolve a entrada FAT16 do cluster `c` (ou `None` se a leitura falhar).
pub fn contiguous(first: u32, n: u32, mut fat: impl FnMut(u32) -> Option<u32>) -> bool {
    if n == 0 || first < 2 { return false; }
    for i in 0..n {
        let c = first + i;
        match fat(c) { Some(v) if i + 1 < n => if v != c + 1 { return false; }, Some(v) => return v >= 0xFFF8, None => return false }
    }
    false
}
/// Entrada FAT16 `c` dentro do setor da FAT que a contem (`c % 256`).
pub fn fat16_entry(sector: &[u8], c: u32) -> u32 { let o = (c as usize % 256) * 2; u16le(&sector[o..]) as u32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header { pub next: u32, pub wraps: u32, pub boots: u32 }

const MAGIC: &str = "FERRIX-LOG v1";
fn hex8(v: u32, out: &mut [u8]) { for i in 0..8 { out[i] = b"0123456789abcdef"[((v >> (28 - 4 * i)) & 15) as usize]; } }

/// Setor 0 do arquivo (texto legivel): contadores de largura fixa, preenchido com espacos, terminado em '\n'.
pub fn format_header(h: Header) -> [u8; 512] {
    let mut s = [b' '; 512];
    let t1 = b"FERRIX-LOG v1\r\n";
    s[..t1.len()].copy_from_slice(t1);
    let mut o = t1.len();
    for (name, v) in [("NEXT=", h.next), ("WRAPS=", h.wraps), ("BOOTS=", h.boots)] {
        s[o..o + name.len()].copy_from_slice(name.as_bytes()); o += name.len();
        hex8(v, &mut s[o..o + 8]); o += 8; s[o] = b' '; o += 1;
    }
    s[o - 1] = b'\r'; s[o] = b'\n'; o += 1;
    let nota = b"Log do Ferrix. Setor 0 = este cabecalho; sessoes de boot em sequencia a partir do setor 1 (NEXT = proximo setor livre).\r\nApos WRAPS>0, o que vem depois de NEXT e mais antigo.\r\n";
    s[o..o + nota.len()].copy_from_slice(nota);
    s[511] = b'\n';
    s
}

fn field(s: &[u8], name: &str) -> Option<u32> {
    let n = name.as_bytes();
    let i = s.windows(n.len()).position(|w| w == n)? + n.len();
    let h = s.get(i..i + 8)?;
    h.iter().try_fold(0u32, |a, &c| Some(a << 4 | (c as char).to_digit(16)?))
}
pub fn parse_header(s: &[u8]) -> Option<Header> {
    if s.len() < 512 || !s.starts_with(MAGIC.as_bytes()) { return None; }
    Some(Header { next: field(&s[..256], "NEXT=")?, wraps: field(&s[..256], "WRAPS=")?, boots: field(&s[..256], "BOOTS=")? })
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn cabecalho_ida_e_volta() {
        let h = Header { next: 0x1234, wraps: 2, boots: 77 };
        let s = format_header(h);
        assert_eq!(parse_header(&s), Some(h));
        assert_eq!(s[511], b'\n'); assert!(s.is_ascii());
        assert_eq!(parse_header(&[0u8; 512]), None);
    }
    #[test] fn raiz() {
        let mut s = [0u8; 512];
        s[..32].fill(0x41); s[32..43].copy_from_slice(NAME83); s[32 + 11] = 0x20;
        s[32 + 26] = 2; s[32 + 28..32 + 32].copy_from_slice(&0x80_0000u32.to_le_bytes());
        assert_eq!(scan_root(&s), Scan::Found { first: 2, size: 0x80_0000 });
        s[32 + 11] = 0x08; assert_eq!(scan_root(&s), Scan::End); // volume label nao conta; depois dele so zeros
        let mut v = [0x41u8; 512]; for e in v.chunks_exact_mut(32) { e[11] = 0x20 } assert_eq!(scan_root(&v), Scan::More);
    }
    #[test] fn cadeia() {
        assert!(contiguous(2, 4, |c| Some(if c == 5 { 0xFFFF } else { c + 1 })));
        assert!(!contiguous(2, 4, |c| Some(if c == 3 { 9 } else { c + 1 })));
        assert!(!contiguous(2, 4, |c| Some(c + 1)));          // sem fim de cadeia
        assert!(!contiguous(2, 4, |_| None));
    }
    #[test] fn bpb_e_mbr() {
        let mut s = [0u8; 512];
        s[11..13].copy_from_slice(&512u16.to_le_bytes()); s[13] = 4; s[14] = 4; s[16] = 2; s[17..19].copy_from_slice(&512u16.to_le_bytes());
        s[22] = 32; s[43..54].copy_from_slice(LABEL); s[510] = 0x55; s[511] = 0xAA;
        let b = Bpb::parse(&s).unwrap();
        assert_eq!((b.root_start(), b.root_sectors(), b.data_start(), b.cluster_sector(3)), (68, 32, 100, 104));
        s[43] = b'X'; assert_eq!(Bpb::parse(&s), None);
        let mut m = [0u8; 512]; m[510] = 0x55; m[511] = 0xAA; m[446] = 0x80; m[450] = 0x0E; m[454..458].copy_from_slice(&2048u32.to_le_bytes());
        assert_eq!(mbr_parts(&m).unwrap()[0], Part { boot: 0x80, kind: 0x0E, lba: 2048, sectors: 0 });
    }
}
