//! Inflate (RFC 1951), no estilo do "puff": decodificacao Huffman canonica por contagem.
use crate::Erro;
use alloc::vec::Vec;

struct Bits<'a> { d: &'a [u8], pos: usize, buf: u32, n: u32 }
impl<'a> Bits<'a> {
    fn bit(&mut self) -> Result<u32, Erro> {
        if self.n == 0 {
            let b = *self.d.get(self.pos).ok_or(Erro::Truncado)?;
            self.pos += 1; self.buf = b as u32; self.n = 8;
        }
        let r = self.buf & 1; self.buf >>= 1; self.n -= 1; Ok(r)
    }
    fn bits(&mut self, n: u32) -> Result<u32, Erro> { let mut v = 0; for i in 0..n { v |= self.bit()? << i; } Ok(v) }
}

struct Huff { count: [u16; 16], symbol: [u16; 288] }

fn construir(len: &[u8]) -> Result<Huff, Erro> {
    if len.len() > 288 { return Err(Erro::Invalido) }
    let mut h = Huff { count: [0; 16], symbol: [0; 288] };
    for &l in len { if l > 15 { return Err(Erro::Invalido) } h.count[l as usize] += 1; }
    let mut left: i32 = 1;
    for l in 1..16 { left <<= 1; left -= h.count[l] as i32; if left < 0 { return Err(Erro::Invalido) } }
    let mut offs = [0u16; 16];
    for l in 1..15 { offs[l + 1] = offs[l] + h.count[l]; }
    for (s, &l) in len.iter().enumerate() {
        if l != 0 { h.symbol[offs[l as usize] as usize] = s as u16; offs[l as usize] += 1; }
    }
    Ok(h)
}

fn decodificar(b: &mut Bits, h: &Huff) -> Result<u16, Erro> {
    let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
    for len in 1..16 {
        code |= b.bit()? as i32;
        let count = h.count[len] as i32;
        if code - count < first { return Ok(h.symbol[(index + (code - first)) as usize]) }
        index += count; first += count; first <<= 1; code <<= 1;
    }
    Err(Erro::Invalido)
}

const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const ORDEM: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

fn codigos(b: &mut Bits, out: &mut Vec<u8>, lit: &Huff, dist: &Huff, limite: usize) -> Result<(), Erro> {
    loop {
        let s = decodificar(b, lit)? as usize;
        if s < 256 {
            if out.len() >= limite { return Err(Erro::Grande) }
            out.push(s as u8);
        } else if s == 256 {
            return Ok(());
        } else {
            let s = s - 257;
            if s >= 29 { return Err(Erro::Invalido) }
            let len = LBASE[s] as usize + b.bits(LEXT[s] as u32)? as usize;
            let ds = decodificar(b, dist)? as usize;
            if ds >= 30 { return Err(Erro::Invalido) }
            let d = DBASE[ds] as usize + b.bits(DEXT[ds] as u32)? as usize;
            if d > out.len() { return Err(Erro::Invalido) }
            if out.len() + len > limite { return Err(Erro::Grande) }
            for _ in 0..len { let c = out[out.len() - d]; out.push(c); }
        }
    }
}

fn fixo(b: &mut Bits, out: &mut Vec<u8>, limite: usize) -> Result<(), Erro> {
    let mut l = [0u8; 288];
    for (i, v) in l.iter_mut().enumerate() { *v = if i < 144 { 8 } else if i < 256 { 9 } else if i < 280 { 7 } else { 8 }; }
    let lit = construir(&l)?; let dist = construir(&[5u8; 30])?;
    codigos(b, out, &lit, &dist, limite)
}

fn dinamico(b: &mut Bits, out: &mut Vec<u8>, limite: usize) -> Result<(), Erro> {
    let nlen = b.bits(5)? as usize + 257; let ndist = b.bits(5)? as usize + 1; let ncod = b.bits(4)? as usize + 4;
    if nlen > 286 || ndist > 30 { return Err(Erro::Invalido) }
    let mut cl = [0u8; 19];
    for i in 0..ncod { cl[ORDEM[i]] = b.bits(3)? as u8; }
    let hc = construir(&cl)?;
    let mut lens = [0u8; 320]; let total = nlen + ndist; let mut idx = 0;
    while idx < total {
        let sym = decodificar(b, &hc)?;
        if sym < 16 { lens[idx] = sym as u8; idx += 1; continue }
        let (prev, rep) = match sym {
            16 => { if idx == 0 { return Err(Erro::Invalido) } (lens[idx - 1], 3 + b.bits(2)? as usize) }
            17 => (0, 3 + b.bits(3)? as usize),
            _ => (0, 11 + b.bits(7)? as usize),
        };
        if idx + rep > total { return Err(Erro::Invalido) }
        for _ in 0..rep { lens[idx] = prev; idx += 1; }
    }
    if lens[256] == 0 { return Err(Erro::Invalido) }
    let lit = construir(&lens[..nlen])?; let dist = construir(&lens[nlen..total])?;
    codigos(b, out, &lit, &dist, limite)
}

/// Descomprime um fluxo deflate "cru" (como nos zips/jars). `esperado` e so a capacidade inicial; `limite` e o maximo de saida.
pub fn inflar(d: &[u8], esperado: usize, limite: usize) -> Result<Vec<u8>, Erro> {
    let mut b = Bits { d, pos: 0, buf: 0, n: 0 };
    let mut out = Vec::with_capacity(esperado.min(limite));
    loop {
        let ultimo = b.bit()?;
        match b.bits(2)? {
            0 => {
                b.n = 0; // descarta os bits restantes do byte
                let p = b.pos;
                let h = d.get(p..p + 4).ok_or(Erro::Truncado)?;
                let (len, nlen) = (h[0] as usize | (h[1] as usize) << 8, h[2] as usize | (h[3] as usize) << 8);
                if len != (!nlen & 0xffff) { return Err(Erro::Invalido) }
                let dados = d.get(p + 4..p + 4 + len).ok_or(Erro::Truncado)?;
                if out.len() + len > limite { return Err(Erro::Grande) }
                out.extend_from_slice(dados); b.pos = p + 4 + len;
            }
            1 => fixo(&mut b, &mut out, limite)?,
            2 => dinamico(&mut b, &mut out, limite)?,
            _ => return Err(Erro::Invalido),
        }
        if ultimo == 1 { return Ok(out) }
    }
}
