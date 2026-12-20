//! SWIs da BIOS (HLE): descompressao e matrizes afins.
use crate::bus::Bus;
/// Seno em ponto fixo 8.8; `a` em 1/256 de volta (aproximacao de Bhaskara).
fn sin(a: u32) -> i32 {
    let x = (a & 127) as i32;
    let p = x * (128 - x);
    let v = 1024 * p / (20480 - p);
    if a & 128 != 0 { -v } else { v }
}
fn cos(a: u32) -> i32 { sin(a.wrapping_add(64)) }
/// Saida byte a byte com janela para as copias; `wide` escreve em meias-palavras (VRAM).
struct Out { win: [u8; 4096], n: u32, dst: u32, wide: bool }
impl Out {
    fn put(&mut self, b: &mut Bus, v: u8) {
        self.win[(self.n & 4095) as usize] = v;
        if !self.wide { b.write8(self.dst.wrapping_add(self.n), v) }
        else if self.n & 1 != 0 {
            let lo = self.win[((self.n - 1) & 4095) as usize];
            b.write16(self.dst.wrapping_add(self.n - 1), u16::from_le_bytes([lo, v]))
        }
        self.n += 1;
    }
}
pub fn lz77(b: &mut Bus, mut src: u32, dst: u32, wide: bool) {
    let len = b.read32(src) >> 8;
    src += 4;
    let mut o = Out { win: [0; 4096], n: 0, dst, wide };
    while o.n < len {
        let flags = b.read8(src);
        src += 1;
        for i in 0..8 {
            if o.n >= len { break }
            if flags & (0x80 >> i) == 0 { let v = b.read8(src); src += 1; o.put(b, v) }
            else {
                let (x, y) = (b.read8(src) as u32, b.read8(src + 1) as u32);
                src += 2;
                let disp = ((x & 15) << 8 | y) + 1;
                for _ in 0..(x >> 4) + 3 {
                    if o.n >= len { break }
                    let v = o.win[(o.n.wrapping_sub(disp) & 4095) as usize];
                    o.put(b, v)
                }
            }
        }
    }
}
pub fn rle(b: &mut Bus, mut src: u32, dst: u32, wide: bool) {
    let len = b.read32(src) >> 8;
    src += 4;
    let mut o = Out { win: [0; 4096], n: 0, dst, wide };
    while o.n < len {
        let f = b.read8(src);
        src += 1;
        if f & 0x80 != 0 {
            let v = b.read8(src);
            src += 1;
            for _ in 0..(f & 127) as u32 + 3 { if o.n < len { o.put(b, v) } }
        } else {
            for _ in 0..(f & 127) as u32 + 1 { if o.n < len { let v = b.read8(src); src += 1; o.put(b, v) } }
        }
    }
}
fn matrix(sx: i32, sy: i32, ang: u32) -> [i32; 4] {
    let (s, c) = (sin(ang), cos(ang));
    [(sx * c) >> 8, -((sx * s) >> 8), (sy * s) >> 8, (sy * c) >> 8]
}
pub fn obj_affine(b: &mut Bus, mut src: u32, mut dst: u32, n: u32, stride: u32) {
    for _ in 0..n {
        let (sx, sy) = (b.read16(src) as i16 as i32, b.read16(src + 2) as i16 as i32);
        let m = matrix(sx, sy, (b.read16(src + 4) >> 8) as u32);
        for v in m { b.write16(dst, v as u16); dst += stride }
        src += 8;
    }
}
pub fn bg_affine(b: &mut Bus, mut src: u32, mut dst: u32, n: u32) {
    for _ in 0..n {
        let (ox, oy) = (b.read32(src) as i32, b.read32(src + 4) as i32);
        let (cx, cy) = (b.read16(src + 8) as i16 as i32, b.read16(src + 10) as i16 as i32);
        let (sx, sy) = (b.read16(src + 12) as i16 as i32, b.read16(src + 14) as i16 as i32);
        let m = matrix(sx, sy, (b.read16(src + 16) >> 8) as u32);
        for (i, v) in m.iter().enumerate() { b.write16(dst + 2 * i as u32, *v as u16) }
        b.write32(dst + 8, ox.wrapping_sub(m[0] * cx + m[1] * cy) as u32);
        b.write32(dst + 12, oy.wrapping_sub(m[2] * cx + m[3] * cy) as u32);
        src += 20;
        dst += 16;
    }
}
/// ArcTan da BIOS (aproximacao polinomial identica a do hardware): `i` em 1.14, devolve angulo em 1/65536 de volta.
pub fn arctan(i: i32) -> i32 {
    let a = -((i * i) >> 14);
    let mut b = ((0xA9 * a) >> 14) + 0x390;
    for k in [0x91C, 0xFB6, 0x16AA, 0x2081, 0x3651, 0xA2F9] { b = ((b * a) >> 14) + k }
    (i * b) >> 16
}
/// ArcTan2 (SWI 0x0A): angulo de (x, y), 0..0xFFFF.
pub fn arctan2(x: i32, y: i32) -> u32 {
    let r = if y == 0 { if x >= 0 { 0 } else { 0x8000 } }
    else if x == 0 { if y >= 0 { 0x4000 } else { 0xC000 } }
    else if y >= 0 {
        if x >= 0 { if x >= y { arctan((y << 14) / x) } else { 0x4000 - arctan((x << 14) / y) } }
        else if -x >= y { arctan((y << 14) / x) + 0x8000 } else { 0x4000 - arctan((x << 14) / y) }
    } else if x <= 0 {
        if -x > -y { arctan((y << 14) / x) + 0x8000 } else { 0xC000 - arctan((x << 14) / y) }
    } else if x >= -y { arctan((y << 14) / x) + 0x10000 } else { 0xC000 - arctan((x << 14) / y) };
    r as u32 & 0xFFFF
}
/// BitUnPack (SWI 0x10): r2 aponta para {u16 bytes de origem, u8 largura origem, u8 largura destino, u32 deslocamento | bit31 = somar tambem aos zeros}.
pub fn bit_unpack(b: &mut Bus, mut src: u32, mut dst: u32, info: u32) {
    let (len, sw, dw, off) = (b.read16(info) as u32, b.read8(info + 2) as u32, b.read8(info + 3) as u32, b.read32(info + 4));
    if sw == 0 || dw == 0 || dw > 32 { return }
    let (bias, zero) = (off & 0x7FFF_FFFF, off & 0x8000_0000 != 0);
    let (mut acc, mut n) = (0u32, 0u32);
    for _ in 0..len {
        let byte = b.read8(src) as u32; src += 1;
        for k in 0..8 / sw {
            let mut v = (byte >> (k * sw)) & ((1u32 << sw) - 1);
            if v != 0 || zero { v = v.wrapping_add(bias) }
            acc |= v.checked_shl(n).unwrap_or(0); n += dw;
            if n >= 32 { b.write32(dst, acc); dst += 4; acc = 0; n = 0 }
        }
    }
}
/// HuffUnComp (SWI 0x13): saida em palavras de 32 bits.
pub fn huff(b: &mut Bus, mut src: u32, dst: u32) {
    let h = b.read32(src); src += 4;
    let (bits, len) = (h & 15, h >> 8);
    if bits == 0 || bits > 8 { return }
    let tree = src; src += (b.read8(src) as u32 + 1) * 2;
    let (mut node, mut out, mut acc, mut n, mut done) = (tree + 1, dst, 0u32, 0u32, 0u32);
    while done < len {
        let word = b.read32(src); src += 4;
        for bit in (0..32).rev() {
            let r = (word >> bit) & 1;
            let nv = b.read8(node) as u32;
            let next = (node & !1) + (nv & 0x3F) * 2 + 2 + r;
            if nv & (0x80 >> r) != 0 {
                let d = b.read8(next) as u32 & ((1 << bits) - 1);
                acc |= d << n; n += bits; node = tree + 1;
                if n >= 32 { b.write32(out, acc); out += 4; done += 4; acc = 0; n = 0; if done >= len { return } }
            } else { node = next }
        }
    }
}
/// Diff8/Diff16 UnFilter (SWI 0x16, 0x17, 0x18): cada elemento = anterior + diferenca.
pub fn diff(b: &mut Bus, mut src: u32, dst: u32, wide16: bool, vram8: bool) {
    let len = b.read32(src) >> 8; src += 4;
    if wide16 {
        let mut acc = 0u16;
        for i in 0..len / 2 { acc = acc.wrapping_add(b.read16(src + i * 2)); b.write16(dst + i * 2, acc) }
    } else {
        let mut o = Out { win: [0; 4096], n: 0, dst, wide: vram8 };
        let mut acc = 0u8;
        for i in 0..len { acc = acc.wrapping_add(b.read8(src + i)); o.put(b, acc) }
    }
}
