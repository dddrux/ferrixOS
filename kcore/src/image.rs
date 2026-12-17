//! Fundo do login: decodificador JPEG baseline 4:2:0 (so inteiros; porta de `pkg/openbox/src/wallpaper.c`) e ampliacao
//! "cobrir a tela" com bilinear. A foto e o `userland/wall.jpg` (1280x720) que ja vai dentro do `rx.elf`.
use alloc::{boxed::Box, vec::Vec};

/// Acha o JPEG (cabecalho JFIF) dentro de um binario; devolve dali ate o fim.
pub fn find_jpeg(bin: &[u8]) -> Option<&[u8]> {
    const SIG: &[u8] = b"\xFF\xD8\xFF\xE0\x00\x10JFIF\x00";
    bin.windows(SIG.len()).position(|w| w == SIG).map(|i| &bin[i..])
}

/// Imagem decodificada em planos Y, Cb, Cr (croma na metade da resolucao).
pub struct Image { pub w: usize, pub h: usize, ys: usize, cs: usize, y: Vec<u8>, cb: Vec<u8>, cr: Vec<u8> }

#[derive(Clone, Copy)]
struct Huf { n: [u8; 17], s: [u8; 256] }
struct Bits<'a> { d: &'a [u8], p: usize, cur: u32, left: u32 }
struct Tables { q: [[u8; 64]; 4], h: [[Huf; 2]; 2] } // h[classe DC/AC][id]

impl Bits<'_> {
    fn bit(&mut self) -> u32 {
        if self.left == 0 {
            let mut c = 0;
            if let Some(&b) = self.d.get(self.p) {
                if b != 0xFF { c = b; self.p += 1 } else if self.d.get(self.p + 1) == Some(&0) { c = b; self.p += 2 }
            }
            self.cur = c as u32; self.left = 8;
        }
        self.left -= 1; (self.cur >> self.left) & 1
    }
    fn sym(&mut self, h: &Huf) -> u8 {
        let (mut code, mut first, mut idx) = (0i32, 0i32, 0i32);
        for l in 1..=16 {
            code |= self.bit() as i32; let n = h.n[l] as i32;
            if code - first < n { return h.s[((idx + code - first) as usize) & 255] }
            idx += n; first = (first + n) << 1; code <<= 1;
        }
        0
    }
    fn val(&mut self, n: u32) -> i32 {
        let n = n.min(15); let mut v = 0i32;
        for _ in 0..n { v = v * 2 + self.bit() as i32 }
        if n != 0 && v < (1 << (n - 1)) { v - (1 << n) + 1 } else { v }
    }
}

#[rustfmt::skip]
const JC: [[i32; 8]; 8] = [[1448,1448,1448,1448,1448,1448,1448,1448],[2009,1703,1138,400,-400,-1138,-1703,-2009],[1892,784,-784,-1892,-1892,-784,784,1892],[1703,-400,-2009,-1138,1138,2009,400,-1703],[1448,-1448,-1448,1448,1448,-1448,-1448,1448],[1138,-2009,400,1703,-1703,-400,2009,-1138],[784,-1892,1892,-784,-784,1892,-1892,784],[400,-1138,1703,-2009,2009,-1703,1138,-400]];
#[rustfmt::skip]
const ZZ: [u8; 64] = [0,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63];

/// Um bloco 8x8: Huffman, dequantizacao e IDCT, gravando em `out[at..]` com passo `stride`.
fn block(b: &mut Bits, t: &Tables, c: usize, dc: &mut i32, out: &mut [u8], at: usize, stride: usize) {
    let tb = (c != 0) as usize; let q = &t.q[tb];
    let (mut f, mut tmp) = ([0i32; 64], [0i32; 64]);
    let s = b.sym(&t.h[0][tb]) as u32;
    *dc = dc.wrapping_add(b.val(s)); f[0] = dc.wrapping_mul(q[0] as i32);
    let mut k = 1usize;
    while k < 64 {
        let rs = b.sym(&t.h[1][tb]); let (r, n) = ((rs >> 4) as usize, (rs & 15) as u32);
        if n == 0 { if r != 15 { break } k += 16; continue }
        k += r; if k > 63 { break }
        f[ZZ[k] as usize] = b.val(n) * q[k] as i32; k += 1;
    }
    for v in 0..8 { for x in 0..8 { let mut a = 0i32; for u in 0..8 { a = a.wrapping_add(JC[u][x].wrapping_mul(f[v * 8 + u])) } tmp[v * 8 + x] = a >> 9 } }
    for x in 0..8 { for y in 0..8 {
        let mut a = 0i32; for v in 0..8 { a = a.wrapping_add(JC[v][y].wrapping_mul(tmp[v * 8 + x])) }
        out[at + y * stride + x] = ((a.wrapping_add(1 << 14) >> 15) + 128).clamp(0, 255) as u8;
    } }
}

fn plane(n: usize) -> Option<Vec<u8>> { let mut v = Vec::new(); v.try_reserve_exact(n).ok()?; v.resize(n, 0); Some(v) }

/// Decodifica um JPEG baseline 4:2:0 (o que `tools/mkwall.py` gera). `None` = formato nao suportado ou sem memoria.
pub fn decode(d: &[u8]) -> Option<Image> {
    let mut t = Box::new(Tables { q: [[0; 64]; 4], h: [[Huf { n: [0; 17], s: [0; 256] }; 2]; 2] });
    let (mut p, mut w, mut h, mut ok) = (2usize, 0usize, 0usize, false);
    loop {
        let head = d.get(p..p + 4)?; if head[0] != 0xFF { return None }
        let (m, len) = (head[1], (head[2] as usize) << 8 | head[3] as usize);
        let end = p + 2 + len; let mut s = d.get(p + 4..end)?;
        match m {
            0xDB => while s.len() >= 65 { t.q[(s[0] & 3) as usize].copy_from_slice(&s[1..65]); s = &s[65..] },
            0xC4 => while s.len() >= 17 {
                let hf = &mut t.h[((s[0] >> 4) & 1) as usize][(s[0] & 1) as usize];
                let mut tot = 0; for i in 1..=16 { hf.n[i] = s[i]; tot += s[i] as usize }
                let v = s.get(17..17 + tot.min(256))?; hf.s[..v.len()].copy_from_slice(v); s = &s[17 + v.len()..];
            },
            0xC0 => { let s = s.get(..8)?; h = (s[1] as usize) << 8 | s[2] as usize; w = (s[3] as usize) << 8 | s[4] as usize; ok = s[5] == 3 && s[7] == 0x22 }
            0xDA => { p = end; break }
            _ => {}
        }
        p = end;
    }
    if !ok || w < 2 || h < 2 || w > 2048 || h > 2048 { return None }
    let (mx, my) = ((w + 15) / 16, (h + 15) / 16); let (ys, cs) = (mx * 16, mx * 8);
    let mut img = Image { w, h, ys, cs, y: plane(ys * my * 16)?, cb: plane(cs * my * 8)?, cr: plane(cs * my * 8)? };
    let mut b = Bits { d, p, cur: 0, left: 0 }; let mut dc = [0i32; 3];
    for y in 0..my { for x in 0..mx {
        for k in 0..4 { block(&mut b, &t, 0, &mut dc[0], &mut img.y, (y * 16 + (k >> 1) * 8) * ys + x * 16 + (k & 1) * 8, ys) }
        block(&mut b, &t, 1, &mut dc[1], &mut img.cb, y * 8 * cs + x * 8, cs);
        block(&mut b, &t, 2, &mut dc[2], &mut img.cr, y * 8 * cs + x * 8, cs);
    } }
    Some(img)
}

/// Amostra bilinear de um plano em ponto fixo 16.16, presa as bordas.
fn smp(p: &[u8], stride: usize, w: usize, h: usize, fx: i32, fy: i32) -> i32 {
    let (fx, fy) = (fx.max(0) as usize, fy.max(0) as usize);
    let (mut x, mut y, mut ax, mut ay) = (fx >> 16, fy >> 16, (fx >> 8) as i32 & 255, (fy >> 8) as i32 & 255);
    if x >= w - 1 { x = w - 1; ax = 0 }
    if y >= h - 1 { y = h - 1; ay = 0 }
    let i = y * stride + x; let (dx, dy) = ((ax != 0) as usize, if ay != 0 { stride } else { 0 });
    let a = p[i] as i32 * (256 - ax) + p[i + dx] as i32 * ax;
    let b = p[i + dy] as i32 * (256 - ax) + p[i + dy + dx] as i32 * ax;
    (a * (256 - ay) + b * ay) >> 16
}

impl Image {
    /// Linha `y` de uma tela `dw` x `dh`, modo "cobrir" (centraliza e corta o excesso). Saida 0x00RRGGBB.
    pub fn cover_row(&self, dw: usize, dh: usize, y: usize, out: &mut [u32]) {
        if dw == 0 || dh == 0 { return }
        let step = (self.w * 65536 / dw).min(self.h * 65536 / dh);
        let ox = (self.w * 65536).saturating_sub(dw * step) / 2;
        let oy = (self.h * 65536).saturating_sub(dh * step) / 2;
        let fy = (oy + y * step) as i32;
        let (cw, ch) = ((self.w + 1) / 2, (self.h + 1) / 2);
        for (x, o) in out.iter_mut().take(dw).enumerate() {
            let fx = (ox + x * step) as i32;
            let l = smp(&self.y, self.ys, self.w, self.h, fx, fy);
            let cb = smp(&self.cb, self.cs, cw, ch, fx / 2 - 16384, fy / 2 - 16384) - 128;
            let cr = smp(&self.cr, self.cs, cw, ch, fx / 2 - 16384, fy / 2 - 16384) - 128;
            let c = |v: i32| v.clamp(0, 255) as u32;
            *o = c(l + ((91881 * cr) >> 16)) << 16 | c(l - ((22554 * cb + 46802 * cr) >> 16)) << 8 | c(l + ((116130 * cb) >> 16));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WALL: &[u8] = include_bytes!("../../userland/wall.jpg");
    #[test] fn decodifica_o_papel_de_parede() {
        let mut bin = alloc::vec![0u8; 100]; bin.extend_from_slice(WALL);
        let img = decode(find_jpeg(&bin).unwrap()).unwrap();
        assert_eq!((img.w, img.h), (1280, 720));
        let mut o = alloc::vec![0u32; 1024]; img.cover_row(1024, 600, 300, &mut o);
        assert!(o.iter().any(|&p| p != o[0]));
    }
    #[test] fn entradas_invalidas() {
        assert!(find_jpeg(b"nada").is_none());
        assert!(decode(&WALL[..100]).is_none());
        assert!(decode(&[0; 8]).is_none());
    }
}
