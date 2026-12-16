//! PPU por linha: modos 0-5, fundos de texto e afins, sprites e brilho. Falta: janelas, alpha e mosaico.
use crate::{bus::{Bus, DISPCNT}, H, W};
const CLEAR: u16 = 0x8000;
pub fn render(bus: &Bus, fb: &mut [u16]) { for y in 0..H { line(bus, fb, y) } }
fn color(b: &Bus, i: usize) -> u16 { u16::from_le_bytes([b.pal[i * 2], b.pal[i * 2 + 1]]) & 0x7FFF }
/// Pixel de um tile; `None` = transparente.
fn texel(b: &Bus, base: usize, x: usize, y: usize, wide: bool, bank: usize) -> Option<usize> {
    let a = base + if wide { y * 8 + x } else { y * 4 + x / 2 };
    let v = *b.vram.get(a)? as usize;
    if wide { if v == 0 { None } else { Some(v) } }
    else { let n = (v >> ((x & 1) * 4)) & 15; if n == 0 { None } else { Some(bank * 16 + n) } }
}
fn text_bg(b: &Bus, bg: usize, y: usize, out: &mut [u16; W]) {
    let cnt = b.io16(8 + bg * 2) as usize;
    let (chars, map, wide, size) = (((cnt >> 2) & 3) * 0x4000, ((cnt >> 8) & 31) * 0x800, cnt & 0x80 != 0, cnt >> 14);
    let (mw, mh) = (256 << (size & 1), 256 << (size >> 1));
    let (hofs, vofs) = (b.io16(0x10 + bg * 4) as usize, b.io16(0x12 + bg * 4) as usize);
    let sy = (y + vofs) & (mh - 1);
    for (px, o) in out.iter_mut().enumerate() {
        let sx = (px + hofs) & (mw - 1);
        let block = sx / 256 + (sy / 256) * if size == 3 { 2 } else { 1 };
        let e = map + block * 0x800 + ((sy & 255) / 8 * 32 + (sx & 255) / 8) * 2;
        let t = u16::from_le_bytes([b.vram[e & 0xFFFF], b.vram[(e + 1) & 0xFFFF]]) as usize;
        let tx = (sx & 7) ^ if t & 0x400 != 0 { 7 } else { 0 };
        let ty = (sy & 7) ^ if t & 0x800 != 0 { 7 } else { 0 };
        let base = chars + (t & 0x3FF) * if wide { 64 } else { 32 };
        if base < 0x10000 { if let Some(c) = texel(b, base, tx, ty, wide, t >> 12) { *o = color(b, c) } }
    }
}
fn affine_bg(b: &Bus, bg: usize, y: usize, out: &mut [u16; W]) {
    let cnt = b.io16(8 + bg * 2) as usize;
    let (chars, map, wrap, size) = (((cnt >> 2) & 3) * 0x4000, ((cnt >> 8) & 31) * 0x800, cnt & 0x2000 != 0, 128i32 << (cnt >> 14));
    let r = 0x20 + (bg - 2) * 16;
    let p = |i: usize| b.io16(r + i * 2) as i16 as i32;
    let refp = |o: usize| ((((b.io16(r + o) as u32) | (b.io16(r + o + 2) as u32) << 16) << 4) as i32) >> 4;
    let (mut x, mut v) = (refp(8) + p(1) * y as i32, refp(12) + p(3) * y as i32);
    for o in out.iter_mut() {
        let (mut tx, mut ty) = (x >> 8, v >> 8);
        x += p(0);
        v += p(2);
        if wrap { tx &= size - 1; ty &= size - 1 }
        else if tx < 0 || ty < 0 || tx >= size || ty >= size { continue }
        let (tx, ty) = (tx as usize, ty as usize);
        let tile = b.vram[(map + ty / 8 * (size as usize / 8) + tx / 8) & 0xFFFF] as usize;
        if let Some(c) = texel(b, chars + tile * 64, tx & 7, ty & 7, true, 0) { *o = color(b, c) }
    }
}
fn bitmap(b: &Bus, mode: u16, dc: u16, y: usize, out: &mut [u16; W]) {
    let page = if dc & 0x10 != 0 { 0xA000 } else { 0 };
    let word = |a: usize| u16::from_le_bytes([b.vram[a], b.vram[a + 1]]) & 0x7FFF;
    for (x, o) in out.iter_mut().enumerate() {
        match mode {
            3 => *o = word((y * W + x) * 2),
            4 => { let i = b.vram[page + y * W + x] as usize; if i != 0 { *o = color(b, i) } }
            _ => if x < 160 && y < 128 { *o = word(page + (y * 160 + x) * 2) }
        }
    }
}
/// Sprites da linha: cor e prioridade por coluna (4 = vazio).
fn sprites(b: &Bus, dc: u16, y: usize, col: &mut [u16; W], pri: &mut [u8; W]) {
    const SIZES: [[(i32, i32); 4]; 3] = [[(8, 8), (16, 16), (32, 32), (64, 64)], [(16, 8), (32, 8), (32, 16), (64, 32)], [(8, 16), (8, 32), (16, 32), (32, 64)]];
    let half = |a: usize| u16::from_le_bytes([b.oam[a], b.oam[a + 1]]) as usize;
    for n in 0..128 {
        let (a0, a1, a2) = (half(n * 8), half(n * 8 + 2), half(n * 8 + 4));
        let affine = a0 & 0x100 != 0;
        let shape = a0 >> 14;
        if (!affine && a0 & 0x200 != 0) || (a0 >> 10) & 3 == 2 || shape == 3 { continue }
        let (w, h) = SIZES[shape][a1 >> 14];
        let dbl = if affine && a0 & 0x200 != 0 { 2 } else { 1 };
        let (bw, bh) = (w * dbl, h * dbl);
        let dy = (y as i32 - (a0 & 255) as i32) & 255;
        if dy >= bh { continue }
        let mut x0 = (a1 & 511) as i32;
        if x0 >= 240 { x0 -= 512 }
        let prio = ((a2 >> 10) & 3) as u8;
        let wide = a0 & 0x2000 != 0;
        let unit = if wide { 2 } else { 1 };
        let stride = if dc & 0x40 != 0 { w as usize / 8 * unit } else { 32 };
        let m = if affine {
            let g = ((a1 >> 9) & 31) * 32;
            [6, 14, 22, 30].map(|o| half(g + o) as u16 as i16 as i32)
        } else { [256, 0, 0, 256] };
        for i in 0..bw {
            let px = x0 + i;
            if px < 0 || px >= 240 || prio >= pri[px as usize] { continue }
            let (tx, ty) = if affine {
                let (cx, cy) = (i - bw / 2, dy - bh / 2);
                (((m[0] * cx + m[1] * cy) >> 8) + w / 2, ((m[2] * cx + m[3] * cy) >> 8) + h / 2)
            } else {
                (if a1 & 0x1000 != 0 { w - 1 - i } else { i }, if a1 & 0x2000 != 0 { h - 1 - dy } else { dy })
            };
            if tx < 0 || ty < 0 || tx >= w || ty >= h { continue }
            let (tx, ty) = (tx as usize, ty as usize);
            let tile = ((a2 & 0x3FF) + ty / 8 * stride + tx / 8 * unit) & 0x3FF;
            if dc & 7 >= 3 && tile < 512 { continue }
            if let Some(c) = texel(b, 0x10000 + tile * 32, tx & 7, ty & 7, wide, a2 >> 12) {
                col[px as usize] = color(b, 256 + c);
                pri[px as usize] = prio;
            }
        }
    }
}
/// BLDCNT modos 2 (clarear) e 3 (escurecer), aplicados a tela toda (fades).
fn fade(b: &Bus, out: &mut [u16; W]) {
    let cnt = b.io16(0x50);
    let mode = (cnt >> 6) & 3;
    let k = (b.io16(0x54) & 31).min(16);
    if mode < 2 || cnt & 0x3F == 0 || k == 0 { return }
    for o in out.iter_mut() {
        let f = |s: u16| { let c = (*o >> s) & 31; (if mode == 2 { c + (31 - c) * k / 16 } else { c - c * k / 16 }) << s };
        *o = f(0) | f(5) | f(10);
    }
}
pub fn line(b: &Bus, fb: &mut [u16], y: usize) {
    if fb.len() < W * H { return }
    let dc = b.io16(DISPCNT);
    let mut out = [color(b, 0); W];
    if dc & 0x80 != 0 { out = [0x7FFF; W] }
    else {
        let mode = dc & 7;
        let mut col = [CLEAR; W];
        let mut pri = [4u8; W];
        if dc & 0x1000 != 0 { sprites(b, dc, y, &mut col, &mut pri) }
        for p in (0..4u8).rev() {
            for bg in (0..4usize).rev() {
                if dc & (0x100 << bg) == 0 || (b.io16(8 + bg * 2) & 3) as u8 != p { continue }
                match (mode, bg) {
                    (0, _) | (1, 0) | (1, 1) => text_bg(b, bg, y, &mut out),
                    (1, 2) | (2, 2) | (2, 3) => affine_bg(b, bg, y, &mut out),
                    (3..=5, 2) => bitmap(b, mode, dc, y, &mut out),
                    _ => {}
                }
            }
            for x in 0..W { if pri[x] == p { out[x] = col[x] } }
        }
        fade(b, &mut out);
    }
    fb[y * W..(y + 1) * W].copy_from_slice(&out);
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn modo3() {
        let mut b = Bus::new(&[]); let mut fb = alloc::vec![9u16; W * H];
        b.write16(0x0600_0000, 0xFC1F); render(&b, &mut fb); assert_eq!(fb[0], 0); // DISPCNT desligado
        b.set_io16(DISPCNT, 0x0403); render(&b, &mut fb); assert_eq!((fb[0], fb[1]), (0x7C1F, 0));
    }
    #[test] fn modo0_tile() {
        let mut b = Bus::new(&[]); let mut fb = alloc::vec![0u16; W * H];
        b.write16(0x0500_0002, 0x001F);
        b.write16(0x0600_4000, 0x0001); // mapa: tile 1
        b.write16(0x0600_0020, 0x0001); // tile 1: so o primeiro pixel
        b.set_io16(8, 0x0800);
        b.set_io16(DISPCNT, 0x0100); render(&b, &mut fb);
        assert_eq!((fb[0], fb[1]), (0x001F, 0));
    }
}
