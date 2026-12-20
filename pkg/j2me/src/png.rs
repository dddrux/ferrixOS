//! Decodificador PNG (sem entrelacamento): tipos 0/2/3/4/6, profundidade 1/2/4/8/16, tRNS. Saida ARGB nao pre-multiplicada.
use crate::{inflate::inflar, Erro};
use alloc::{vec, vec::Vec};

const SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const MAX_PX: usize = 1 << 22;

fn be(d: &[u8], o: usize) -> Result<u32, Erro> { let b = d.get(o..o + 4).ok_or(Erro::Truncado)?; Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]])) }
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (a as i32, b as i32, c as i32); let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
}

/// Retorna (largura, altura, pixels ARGB).
pub fn decodificar(d: &[u8]) -> Result<(i32, i32, Vec<u32>), Erro> {
    if d.len() < 8 || d[..8] != SIG { return Err(Erro::Magic) }
    let (mut p, mut ihdr) = (8usize, false);
    let (mut w, mut h, mut prof, mut tipo, mut entr) = (0usize, 0usize, 0u8, 0u8, 0u8);
    let (mut pal, mut trns, mut idat): (Vec<u32>, Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new(), Vec::new());
    loop {
        let n = be(d, p)? as usize;
        let fim = p.checked_add(12 + n).ok_or(Erro::Truncado)?;
        let t = d.get(p + 4..p + 8).ok_or(Erro::Truncado)?; let c = d.get(p + 8..fim - 4).ok_or(Erro::Truncado)?;
        match t {
            b"IHDR" => { if n < 13 { return Err(Erro::Invalido) } w = be(c, 0)? as usize; h = be(c, 4)? as usize; prof = c[8]; tipo = c[9]; entr = c[12]; ihdr = true }
            b"PLTE" => pal = c.chunks_exact(3).map(|r| 0xFF00_0000 | (r[0] as u32) << 16 | (r[1] as u32) << 8 | r[2] as u32).collect(),
            b"tRNS" => trns = c.to_vec(),
            b"IDAT" => idat.extend_from_slice(c),
            b"IEND" => break,
            _ => {}
        }
        p = fim;
    }
    if !ihdr || w == 0 || h == 0 || w > 4096 || h > 4096 || w * h > MAX_PX { return Err(Erro::Grande) }
    if entr != 0 { return Err(Erro::Metodo) } // entrelacado (Adam7): nao suportado
    let (canais, ok) = match tipo { 0 => (1, matches!(prof, 1 | 2 | 4 | 8 | 16)), 2 => (3, matches!(prof, 8 | 16)), 3 => (1, matches!(prof, 1 | 2 | 4 | 8)),
        4 => (2, matches!(prof, 8 | 16)), 6 => (4, matches!(prof, 8 | 16)), _ => return Err(Erro::Invalido) };
    if !ok { return Err(Erro::Invalido) }
    let pr = prof as usize; let bpp = (canais * pr / 8).max(1); let linha = (w * canais * pr + 7) / 8;
    if idat.len() < 2 || idat[0] & 15 != 8 { return Err(Erro::Invalido) }
    let total = h * (linha + 1);
    let raw = inflar(&idat[2..], total, total)?; // zlib: pula o cabecalho de 2 bytes (o adler32 final e ignorado)
    if raw.len() < total { return Err(Erro::Truncado) }
    let (mut ant, mut cur) = (vec![0u8; linha], vec![0u8; linha]);
    let mut px = Vec::with_capacity(w * h);
    let amo = |row: &[u8], i: usize| -> u16 { match pr { 16 => (row[2 * i] as u16) << 8 | row[2 * i + 1] as u16, 8 => row[i] as u16,
        _ => { let bit = i * pr; ((row[bit / 8] >> (8 - pr - bit % 8)) & ((1u8 << pr) - 1)) as u16 } } };
    let a8 = |v: u16| -> u32 { match pr { 16 => (v >> 8) as u32, 8 => v as u32, _ => v as u32 * 255 / ((1u32 << pr) - 1) } };
    let t16 = |i: usize| -> u16 { if trns.len() >= 2 * i + 2 { (trns[2 * i] as u16) << 8 | trns[2 * i + 1] as u16 } else { 0 } };
    for y in 0..h {
        let f = raw[y * (linha + 1)]; let src = &raw[y * (linha + 1) + 1..(y + 1) * (linha + 1)];
        for i in 0..linha {
            let a = if i >= bpp { cur[i - bpp] } else { 0 }; let b = ant[i]; let c = if i >= bpp { ant[i - bpp] } else { 0 }; let x = src[i];
            cur[i] = match f { 0 => x, 1 => x.wrapping_add(a), 2 => x.wrapping_add(b), 3 => x.wrapping_add(((a as u16 + b as u16) / 2) as u8), 4 => x.wrapping_add(paeth(a, b, c)), _ => return Err(Erro::Invalido) };
        }
        for x in 0..w {
            let (r, g, b, al) = match tipo {
                0 => { let s = amo(&cur, x); let v = a8(s); (v, v, v, if trns.len() >= 2 && s == t16(0) { 0 } else { 255 }) }
                2 => { let (r, g, b) = (amo(&cur, 3 * x), amo(&cur, 3 * x + 1), amo(&cur, 3 * x + 2));
                    (a8(r), a8(g), a8(b), if trns.len() >= 6 && (r, g, b) == (t16(0), t16(1), t16(2)) { 0 } else { 255 }) }
                3 => { let i = amo(&cur, x) as usize; let c = *pal.get(i).ok_or(Erro::Invalido)?;
                    ((c >> 16) & 255, (c >> 8) & 255, c & 255, trns.get(i).copied().unwrap_or(255) as u32) }
                4 => { let v = a8(amo(&cur, 2 * x)); (v, v, v, a8(amo(&cur, 2 * x + 1))) }
                _ => (a8(amo(&cur, 4 * x)), a8(amo(&cur, 4 * x + 1)), a8(amo(&cur, 4 * x + 2)), a8(amo(&cur, 4 * x + 3))),
            };
            px.push(al << 24 | r << 16 | g << 8 | b);
        }
        core::mem::swap(&mut ant, &mut cur);
    }
    Ok((w as i32, h as i32, px))
}
