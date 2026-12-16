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
