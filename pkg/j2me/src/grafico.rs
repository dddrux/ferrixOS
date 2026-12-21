//! Rasterizador em software do lcdui: buffer ARGB 0xAARRGGBB, clip, translate, linhas, retangulos, arcos, triangulos, texto e imagens.
//! Logica pura (sem VM): testavel no PC. Coordenadas das funcoes `*_` ja estao em pixels do buffer (o chamador soma o translate).
use crate::fonte::{Fonte, GRANDE, MEDIA, PEQUENA};
use alloc::vec::Vec;

pub const HCENTER: i32 = 1; pub const VCENTER: i32 = 2; pub const LEFT: i32 = 4; pub const RIGHT: i32 = 8;
pub const TOP: i32 = 16; pub const BOTTOM: i32 = 32; pub const BASELINE: i32 = 64;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Img { pub w: i32, pub h: i32, pub px: Vec<u32>, pub mutavel: bool }
impl Img {
    pub fn nova(w: i32, h: i32, cor: u32) -> Img { Img { w, h, px: alloc::vec![cor; (w.max(0) as usize) * (h.max(0) as usize)], mutavel: true } }
    pub fn pega(&self, x: i32, y: i32) -> u32 { if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.px[(y * self.w + x) as usize] } }
}

/// Estado de um objeto `Graphics`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gfx { pub alvo: usize /* 0 = tela, n = imagem n-1 */, pub cor: u32, pub tx: i32, pub ty: i32, pub clip: (i32, i32, i32, i32) /* x, y, w, h (sem translate) */, pub fonte: usize, pub pontilhado: bool }
impl Gfx {
    pub fn novo(alvo: usize, w: i32, h: i32) -> Gfx { Gfx { alvo, cor: 0xFF000000, tx: 0, ty: 0, clip: (0, 0, w, h), fonte: 1, pontilhado: false } }
    pub fn reiniciar(&mut self, w: i32, h: i32) { *self = Gfx { alvo: self.alvo, ..Gfx::novo(self.alvo, w, h) } }
}
pub fn fonte(i: usize) -> &'static Fonte { match i { 0 => &PEQUENA, 2 => &GRANDE, _ => &MEDIA } }
pub fn largura_texto(f: usize, n: usize) -> i32 { fonte(f).w * n as i32 }

pub(crate) fn mistura(dst: u32, src: u32) -> u32 {
    let a = src >> 24;
    if a == 255 { return src } if a == 0 { return dst }
    // SWAR: R+B e G em dois registradores de 32 bits (sem divisao; /255 exato por (x+1+(x>>8))>>8 em cada canal de 16 bits)
    let (ia, rb_s, rb_d) = (255 - a, src & 0x00FF_00FF, dst & 0x00FF_00FF);
    let (g_s, g_d) = ((src >> 8) & 0xFF, (dst >> 8) & 0xFF);
    let x = rb_s * a + rb_d * ia; let x = x + 0x0001_0001 + ((x >> 8) & 0x00FF_00FF); let rb = (x >> 8) & 0x00FF_00FF;
    let y = g_s * a + g_d * ia; let g = (y + 1 + (y >> 8)) >> 8;
    0xFF00_0000 | rb | (g & 0xFF) << 8
}
/// Escreve um pixel respeitando o clip (em coordenadas do buffer) e o tamanho do buffer.
fn put(img: &mut Img, g: &Gfx, x: i32, y: i32, c: u32) {
    let (cx, cy, cw, ch) = g.clip; let (cx, cy) = (cx + g.tx, cy + g.ty);
    if x < cx || y < cy || x >= cx + cw || y >= cy + ch || x < 0 || y < 0 || x >= img.w || y >= img.h { return }
    let i = (y * img.w + x) as usize; img.px[i] = mistura(img.px[i], c);
}
/// Limites absolutos (x0, y0, x1, y1; fim exclusivo) em que se pode escrever: clip do Gfx com translate, dentro do buffer.
fn limites(img: &Img, g: &Gfx) -> (i32, i32, i32, i32) {
    let (cx, cy, cw, ch) = g.clip; let (cx, cy) = (cx + g.tx, cy + g.ty);
    (cx.max(0), cy.max(0), (cx + cw).min(img.w), (cy + ch).min(img.h))
}
fn cor(g: &Gfx) -> u32 { g.cor | 0xFF00_0000 }

pub fn fill_rect(img: &mut Img, g: &Gfx, x: i32, y: i32, w: i32, h: i32) {
    if w <= 0 || h <= 0 { return }
    let (x, y) = (x + g.tx, y + g.ty); let (cx, cy, cw, ch) = g.clip;
    let x0 = x.max(cx + g.tx).max(0); let y0 = y.max(cy + g.ty).max(0);
    let x1 = (x + w).min(cx + g.tx + cw).min(img.w); let y1 = (y + h).min(cy + g.ty + ch).min(img.h);
    let c = cor(g);
    if x0 < x1 { for yy in y0..y1 { let o = (yy * img.w) as usize; crate::simd::preencher(&mut img.px[o + x0 as usize..o + x1 as usize], c) } }
}
pub fn draw_line(img: &mut Img, g: &Gfx, x0: i32, y0: i32, x1: i32, y1: i32) {
    let (mut x, mut y) = (x0 + g.tx, y0 + g.ty); let (xe, ye) = (x1 + g.tx, y1 + g.ty);
    let (dx, dy) = ((xe - x).abs(), -(ye - y).abs()); let (sx, sy) = (if x < xe { 1 } else { -1 }, if y < ye { 1 } else { -1 });
    let mut err = dx + dy; let c = cor(g); let mut n = 0;
    loop {
        if !g.pontilhado || n % 2 == 0 { put(img, g, x, y, c) } n += 1;
        if x == xe && y == ye { break }
        let e2 = 2 * err;
        if e2 >= dy { err += dy; x += sx } if e2 <= dx { err += dx; y += sy }
    }
}
/// MIDP: drawRect desenha (w+1) x (h+1) pixels.
pub fn draw_rect(img: &mut Img, g: &Gfx, x: i32, y: i32, w: i32, h: i32) {
    if w < 0 || h < 0 { return }
    draw_line(img, g, x, y, x + w, y); draw_line(img, g, x, y + h, x + w, y + h);
    if h > 1 { draw_line(img, g, x, y + 1, x, y + h - 1); draw_line(img, g, x + w, y + 1, x + w, y + h - 1); }
}
/// Pixel (px,py) esta dentro da elipse inscrita em (x,y,w,h) e no setor [ini, ini+arco] (graus, anti-horario a partir das 3h)?
fn no_setor(x: i32, y: i32, w: i32, h: i32, ini: i32, arco: i32, px: i32, py: i32) -> bool {
    let (a, b) = (w as f32 / 2.0, h as f32 / 2.0); if a <= 0.0 || b <= 0.0 { return false }
    let (dx, dy) = (px as f32 + 0.5 - (x as f32 + a), (y as f32 + b) - (py as f32 + 0.5));
    if (dx / a) * (dx / a) + (dy / b) * (dy / b) > 1.0 { return false }
    if arco.abs() >= 360 { return true }
    let ang = libm_atan2(dy / b, dx / a).to_degrees(); let ang = if ang < 0.0 { ang + 360.0 } else { ang };
    let (i, f) = if arco >= 0 { (ini, ini + arco) } else { (ini + arco, ini) };
    let d = ang - i.rem_euclid(360) as f32; let rel = ((d % 360.0) + 360.0) % 360.0;
    rel <= (f - i) as f32
}
pub fn fill_arc(img: &mut Img, g: &Gfx, x: i32, y: i32, w: i32, h: i32, ini: i32, arco: i32) {
    if w <= 0 || h <= 0 { return }
    // circulo/elipse cheios (o caso comum): por linha, em inteiros; antes eram divisoes em float por pixel
    if arco.unsigned_abs() >= 360 && w <= 4096 && h <= 4096 {
        let (ww, hh, c) = ((w as i64) * (w as i64), (h as i64) * (h as i64), cor(g));
        let mut i = w / 2; // primeira coluna de dentro: anda pouco de uma linha para a outra
        for j in 0..h {
            let dy = (2 * j + 1 - h) as i64;
            let dentro = |i: i32| { let dx = (2 * i + 1 - w) as i64; dx * dx * hh + dy * dy * ww <= ww * hh };
            while i > 0 && dentro(i - 1) { i -= 1 }
            while i < (w + 1) / 2 && !dentro(i) { i += 1 }
            for px in i..w - i { put(img, g, x + px + g.tx, y + j + g.ty, c) }
        }
        return
    }
    for py in y..y + h { for px in x..x + w { if no_setor(x, y, w, h, ini, arco, px, py) { put(img, g, px + g.tx, py + g.ty, cor(g)) } } }
}
pub fn draw_arc(img: &mut Img, g: &Gfx, x: i32, y: i32, w: i32, h: i32, ini: i32, arco: i32) {
    if w < 0 || h < 0 { return }
    let (a, b) = (w as f32 / 2.0, h as f32 / 2.0); let (cx, cy) = (x as f32 + a, y as f32 + b);
    let passos = ((w + h).max(8) * 2) as i32; let mut ant: Option<(i32, i32)> = None;
    for k in 0..=passos {
        let t = (ini as f32 + arco as f32 * k as f32 / passos as f32).to_radians();
        let p = ((cx + a * libm_cos(t) + 0.0) as i32, (cy - b * libm_sin(t)) as i32);
        if let Some(q) = ant { draw_line(img, g, q.0, q.1, p.0, p.1) } else { put(img, g, p.0 + g.tx, p.1 + g.ty, cor(g)) }
        ant = Some(p);
    }
}
pub fn fill_round_rect(img: &mut Img, g: &Gfx, x: i32, y: i32, w: i32, h: i32, aw: i32, ah: i32) {
    let (aw, ah) = (aw.min(w).max(0), ah.min(h).max(0)); let (rx, ry) = (aw / 2, ah / 2);
    fill_rect(img, g, x + rx, y, w - 2 * rx, h); fill_rect(img, g, x, y + ry, rx, h - 2 * ry); fill_rect(img, g, x + w - rx, y + ry, rx, h - 2 * ry);
    for (cx, cy, ini) in [(x, y, 90), (x + w - aw, y, 0), (x, y + h - ah, 180), (x + w - aw, y + h - ah, 270)] { fill_arc(img, g, cx, cy, aw, ah, ini, 90) }
}
pub fn draw_round_rect(img: &mut Img, g: &Gfx, x: i32, y: i32, w: i32, h: i32, aw: i32, ah: i32) {
    let (aw, ah) = (aw.min(w).max(0), ah.min(h).max(0)); let (rx, ry) = (aw / 2, ah / 2);
    draw_line(img, g, x + rx, y, x + w - rx, y); draw_line(img, g, x + rx, y + h, x + w - rx, y + h);
    draw_line(img, g, x, y + ry, x, y + h - ry); draw_line(img, g, x + w, y + ry, x + w, y + h - ry);
    for (cx, cy, ini) in [(x, y, 90), (x + w - aw, y, 0), (x, y + h - ah, 180), (x + w - aw, y + h - ah, 270)] { draw_arc(img, g, cx, cy, aw, ah, ini, 90) }
}
pub fn fill_triangle(img: &mut Img, g: &Gfx, x1: i32, y1: i32, x2: i32, y2: i32, x3: i32, y3: i32) {
    let ar = (x2 - x1) as i64 * (y3 - y1) as i64 - (x3 - x1) as i64 * (y2 - y1) as i64; if ar == 0 { return }
    let sg: i64 = if ar > 0 { 1 } else { -1 };
    let (lx0, ly0, lx1, ly1) = limites(img, g); let c = cor(g);
    let (ty0, ty1) = (y1.min(y2).min(y3).max(ly0 - g.ty), y1.max(y2).max(y3).min(ly1 - g.ty - 1));
    let (tx0, tx1) = (x1.min(x2).min(x3).max(lx0 - g.tx), x1.max(x2).max(x3).min(lx1 - g.tx - 1));
    // aresta (a->b): e(x,y) = (bx-ax)(y-ay) - (by-ay)(x-ax) = A*x + C; cobre onde sg*e >= 0 (mesma regra de antes, calculada por linha)
    let ed = [(x2, y2, x3, y3), (x3, y3, x1, y1), (x1, y1, x2, y2)];
    for y in ty0..=ty1 {
        let (mut lo, mut hi) = (tx0 as i64, tx1 as i64);
        for &(ax, ay, bx, by) in &ed {
            let a = -sg * (by - ay) as i64; let k = sg * ((bx - ax) as i64 * (y - ay) as i64 + (by - ay) as i64 * ax as i64);
            if a == 0 { if k < 0 { lo = hi + 1 } } else if a > 0 { lo = lo.max((-k).div_euclid(a) + if (-k).rem_euclid(a) != 0 { 1 } else { 0 }) } else { hi = hi.min(k.div_euclid(-a)) }
        }
        if lo <= hi { let o = ((y + g.ty) * img.w) as usize; img.px[o + (lo as i32 + g.tx) as usize..=o + (hi as i32 + g.tx) as usize].fill(c) }
    }
}
/// Posicao do canto superior esquerdo para um retangulo `w x h` ancorado em (x, y).
pub fn ancorar(x: i32, y: i32, w: i32, h: i32, anc: i32, base: i32) -> (i32, i32) {
    let ax = if anc & HCENTER != 0 { x - w / 2 } else if anc & RIGHT != 0 { x - w } else { x };
    let ay = if anc & VCENTER != 0 { y - h / 2 } else if anc & BOTTOM != 0 { y - h } else if anc & BASELINE != 0 { y - base } else { y };
    (ax, ay)
}
pub fn draw_texto(img: &mut Img, g: &Gfx, s: &[u16], x: i32, y: i32, anc: i32) {
    let f = fonte(g.fonte); let (mut px, py) = ancorar(x, y, f.w * s.len() as i32, f.h, anc, f.base); px += g.tx; let py = py + g.ty;
    let (lx0, ly0, lx1, ly1) = limites(img, g); let c = cor(g); let w = img.w;
    for &ch in s {
        if px + f.w > lx0 && px < lx1 {
            let gl = f.glifo(ch as u32);
            // colunas visiveis [r0, r1) do glifo; so os bits acesos dentro delas (leading_zeros) em vez de testar cada coluna
            let (r0, r1) = ((lx0 - px).max(0) as u32, ((lx1 - px).min(f.w)) as u32);
            let vis = (0xFFFFu32 >> r0) & !(0xFFFFu32 >> r1);
            for (ry, &linha) in gl.iter().enumerate() {
                let yy = py + ry as i32; if linha == 0 || yy < ly0 || yy >= ly1 { continue }
                let (o, mut m) = ((yy * w) as usize, linha as u32 & vis);
                while m != 0 { let rx = m.leading_zeros() - 16; m &= !(0x8000u32 >> rx); img.px[o + (px + rx as i32) as usize] = c }
            }
        }
        px += f.w;
    }
}
/// Copia a regiao (sx,sy,w,h) de `src` para (dx,dy) com uma das 8 transformacoes do Sprite/MIDP (0 = nenhuma).
pub fn draw_regiao(img: &mut Img, g: &Gfx, src: &Img, sx: i32, sy: i32, w: i32, h: i32, trans: i32, x: i32, y: i32, anc: i32) {
    if w <= 0 || h <= 0 || sx < 0 || sy < 0 || sx + w > src.w || sy + h > src.h { return }
    let gira = matches!(trans, 4 | 5 | 6 | 7); let (dw, dh) = if gira { (h, w) } else { (w, h) };
    let (ox, oy) = ancorar(x, y, dw, dh, anc, 0); let (ox, oy) = (ox + g.tx, oy + g.ty);
    // clip calculado uma vez (antes: teste de clip + match por pixel)
    let (cx, cy, cw, ch) = g.clip; let (cx, cy) = (cx + g.tx, cy + g.ty);
    let x0 = (cx.max(0) - ox).max(0); let x1 = (cx + cw).min(img.w).saturating_sub(ox).min(dw);
    let y0 = (cy.max(0) - oy).max(0); let y1 = (cy + ch).min(img.h).saturating_sub(oy).min(dh);
    if x0 >= x1 || y0 >= y1 { return }
    let sw = src.w as isize;
    // (u0, v0, ux, uy, vx, vy): u = u0 + ux*dx + uy*dy, v = v0 + vx*dx + vy*dy; o indice na origem vira base + passo_x*dx + passo_y*dy (sem `match` por pixel)
    let (u0, v0, ux, uy, vx, vy): (i32, i32, i32, i32, i32, i32) = match trans {
        1 => (0, h - 1, 1, 0, 0, -1), 2 => (w - 1, 0, -1, 0, 0, 1), 3 => (w - 1, h - 1, -1, 0, 0, -1),
        4 => (0, 0, 0, 1, 1, 0), 5 => (0, h - 1, 0, 1, -1, 0), 6 => (w - 1, 0, 0, -1, 1, 0), 7 => (w - 1, h - 1, 0, -1, -1, 0), _ => (0, 0, 1, 0, 0, 1) };
    let (px_, py_) = (sw * vx as isize + ux as isize, sw * vy as isize + uy as isize);
    let base = (sy + v0) as isize * sw + (sx + u0) as isize + px_ * x0 as isize + py_ * y0 as isize;
    let n = (x1 - x0) as usize; let dpx = img.px.as_mut_ptr(); let spx = src.px.as_ptr();
    // todos os indices ficam dentro de `src` (regiao validada no inicio) e de `img` (clip limitado ao buffer)
    for r in 0..(y1 - y0) as isize {
        let mut si = base + py_ * r; let mut d = unsafe { dpx.add(((oy + y0) as isize + r) as usize * img.w as usize + (ox + x0) as usize) };
        // linha de origem contigua (trans 0/1) e toda opaca (fundos, tiles): copia direta (rep movs) em vez de testar pixel a pixel
        if px_ == 1 { unsafe {
            let sp = spx.offset(si);
            if *sp >> 24 == 255 && *sp.add(n - 1) >> 24 == 255 {
                let mut acc = 0xFFFF_FFFFu32; for k in 0..n { acc &= *sp.add(k) }
                if acc >> 24 == 255 { core::ptr::copy_nonoverlapping(sp, d, n); continue }
            }
        } }
        // trans 0/1 (origem contigua): grupos de 8 pixels (SSE2 se o kernel salva o estado; ver simd.rs)
        if px_ == 1 { unsafe { crate::simd::linha_sprite(spx.offset(si), d, n) } continue }
        for _ in 0..n { unsafe {
            let c = *spx.offset(si); let a = c >> 24;
            if a == 255 { *d = c } else if a != 0 { *d = mistura(*d, c) }
            si += px_; d = d.add(1);
        } }
    }
}
/// drawRGB: `dados` com stride `scan`, a partir de `off`; sem alfa os pixels sao opacos.
pub fn draw_rgb(img: &mut Img, g: &Gfx, dados: &[i32], off: i32, scan: i32, x: i32, y: i32, w: i32, h: i32, alfa: bool) {
    let (lx0, ly0, lx1, ly1) = limites(img, g); let (ox, oy) = (x + g.tx, y + g.ty);
    let (i0, i1) = ((lx0 - ox).max(0), (lx1 - ox).min(w)); let (j0, j1) = ((ly0 - oy).max(0), (ly1 - oy).min(h));
    if i0 >= i1 || j0 >= j1 { return }
    for j in j0..j1 {
        let drow = ((oy + j) * img.w + ox) as usize;
        for i in i0..i1 {
            let k = off + j * scan + i; let Some(&v) = (if k >= 0 { dados.get(k as usize) } else { None }) else { continue };
            let c = if alfa { v as u32 } else { v as u32 | 0xFF00_0000 };
            let a = c >> 24; if a == 0 { continue }
            let d = &mut img.px[drow + i as usize]; *d = if a == 255 { c } else { mistura(*d, c) };
        }
    }
}

fn fabs(x: f32) -> f32 { if x < 0.0 { -x } else { x } }
// atan2/sin/cos sem libm (o crate e no_std): aproximacoes com erro < 0,01 rad, de sobra para pixels.
fn libm_sin(x: f32) -> f32 {
    let pi = core::f32::consts::PI; let mut t = x % (2.0 * pi); if t > pi { t -= 2.0 * pi } if t < -pi { t += 2.0 * pi }
    let b = 4.0 / pi; let c = -4.0 / (pi * pi); let y = b * t + c * t * fabs(t);
    0.225 * (y * fabs(y) - y) + y
}
fn libm_cos(x: f32) -> f32 { libm_sin(x + core::f32::consts::FRAC_PI_2) }
fn libm_atan(z: f32) -> f32 { // |erro| < 0,005 rad em [-1,1]
    let a = fabs(z); let r = if a <= 1.0 { a * (core::f32::consts::FRAC_PI_4 + 0.273 * (1.0 - a)) } else { let i = 1.0 / a; core::f32::consts::FRAC_PI_2 - i * (core::f32::consts::FRAC_PI_4 + 0.273 * (1.0 - i)) };
    if z < 0.0 { -r } else { r }
}
fn libm_atan2(y: f32, x: f32) -> f32 {
    let pi = core::f32::consts::PI;
    if x == 0.0 { return if y > 0.0 { pi / 2.0 } else if y < 0.0 { -pi / 2.0 } else { 0.0 } }
    let a = libm_atan(y / x); if x > 0.0 { a } else if y >= 0.0 { a + pi } else { a - pi }
}
