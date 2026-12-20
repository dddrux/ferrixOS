//! Tela de 32 bpp: /dev/fb0 mapeado + back buffer em memoria anonima. Desenha no back buffer; `mostrar` copia um retangulo para o fb.
//! O cursor do mouse e desenhado direto no fb (por cima) e apagado recopiando o retangulo do back buffer.
use crate::{cor::mistura, icones, sys::{self, Fb}};
static CUR: &[u8] = include_bytes!("../../../userland/cursor.dat"); // seta do capitaine-cursors (tools/mkcursor.py): [w,h,hx,hy] + RGBA
fn cur() -> (usize, usize, usize, usize) { (CUR[0] as usize, CUR[1] as usize, CUR[2] as usize, CUR[3] as usize) }
pub struct Tela { pub w: usize, pub h: usize, pitch: usize, fb: *mut u32, buf: *mut u32, fonte: [u8; 4096], _fb: Fb, clip: [usize; 4] }
impl Tela {
    pub fn abrir() -> Option<Tela> {
        let fb = Fb::abrir()?;
        let (mut v, mut f) = ([0u32; 40], [0u32; 17]);
        if sys::ioctl_pub(fb.0, 0x4600, v.as_mut_ptr() as u32) < 0 || sys::ioctl_pub(fb.0, 0x4602, f.as_mut_ptr() as u32) < 0 { return None }
        let (w, h, bpp, pitch) = (v[0] as usize, v[1] as usize, v[6], f[11] as usize);
        if bpp != 32 || w == 0 || h == 0 { return None }
        let mut fonte = [0u8; 4096];
        if sys::ioctl_pub(fb.0, 0x46F0, fonte.as_mut_ptr() as u32) < 0 { return None }
        let (px, buf) = (sys::mmap_dev(fb.0, pitch * h)?, sys::mmap_anon(w * h * 4)?);
        Some(Tela { w, h, pitch, fb: px, buf, fonte, _fb: fb, clip: [0, 0, w, h] })
    }
    #[inline] fn ponto(&mut self, x: usize, y: usize, c: u32) { unsafe { *self.buf.add(y * self.w + x) = c } }
    /// Area onde o desenho vale: [x0, y0, x1, y1] (x1/y1 exclusivos), sempre dentro da tela. Fora dela nada e pintado.
    pub fn recorte(&mut self, c: [usize; 4]) { self.clip = [c[0].min(self.w), c[1].min(self.h), c[2].min(self.w), c[3].min(self.h)] }
    pub fn clip(&self) -> [usize; 4] { self.clip }
    pub fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) {
        let [x0, y0, x1, y1] = self.clip;
        for j in y.max(y0)..(y + h).min(y1) { for i in x.max(x0)..(x + w).min(x1) { self.ponto(i, j, c) } }
    }
    /// Degrade vertical de `a` (topo) para `b` (base).
    pub fn degrade(&mut self, x: usize, y: usize, w: usize, h: usize, a: u32, b: u32) {
        for r in 0..h { self.rect(x, y + r, w, 1, mistura(a, b, r * 256 / h.max(1))) }
    }
    /// Copia (com recorte) o retangulo x,y,w,h de `src`, um buffer do tamanho da tela (w*h pixels).
    pub fn blit(&mut self, x: usize, y: usize, w: usize, h: usize, src: *const u32) {
        let [x0, y0, x1, y1] = self.clip; let (i0, i1) = (x.max(x0), (x + w).min(x1)); if i0 >= i1 { return }
        for j in y.max(y0)..(y + h).min(y1) { unsafe { core::ptr::copy_nonoverlapping(src.add(j * self.w + i0), self.buf.add(j * self.w + i0), i1 - i0) } }
    }
    /// Copia (com recorte) um bloco compacto w*h (linhas seguidas) para o back buffer em (x, y).
    pub fn copiar(&mut self, x: usize, y: usize, w: usize, h: usize, src: *const u32) {
        let [x0, y0, x1, y1] = self.clip; let (i0, i1) = (x.max(x0), (x + w).min(x1)); if i0 >= i1 { return }
        for j in y.max(y0)..(y + h).min(y1) { unsafe { core::ptr::copy_nonoverlapping(src.add((j - y) * w + (i0 - x)), self.buf.add(j * self.w + i0), i1 - i0) } }
    }
    /// Como `copiar`, mas estica o bloco sw*sh para dw*dh (vizinho mais proximo, com recorte).
    pub fn copiar_esc(&mut self, x: usize, y: usize, dw: usize, dh: usize, sw: usize, sh: usize, src: *const u32) {
        let [x0, y0, x1, y1] = self.clip; let (i0, i1) = (x.max(x0), (x + dw).min(x1));
        if i0 >= i1 || dw == 0 || dh == 0 || sw == 0 || sh == 0 { return }
        let step = ((sw << 16) / dw) as u32; let fx0 = ((i0 - x) as u32).wrapping_mul(step);
        for j in y.max(y0)..(y + dh).min(y1) {
            let row = unsafe { src.add(((j - y) * sh / dh).min(sh - 1) * sw) }; let d = unsafe { self.buf.add(j * self.w) }; let mut fx = fx0;
            for i in i0..i1 { unsafe { *d.add(i) = *row.add(((fx >> 16) as usize).min(sw - 1)) } fx = fx.wrapping_add(step) }
        }
    }
    /// Degrade vertical de `a` para `b` misturado com o que ja esta no back buffer (`alfa` 0..256 = opacidade): vidro fosco simples.
    pub fn degrade_alfa(&mut self, x: usize, y: usize, w: usize, h: usize, a: u32, b: u32, alfa: usize) {
        let [x0, y0, x1, y1] = self.clip;
        for r in 0..h { let j = y + r; if j < y0 || j >= y1 { continue } let c = mistura(a, b, r * 256 / h.max(1));
            for i in x.max(x0)..(x + w).min(x1) { let o = unsafe { *self.buf.add(j * self.w + i) }; self.ponto(i, j, mistura(o, c, alfa)) } }
    }
    /// Brilho circular (estilo Windows 7): mistura `cor` com o back buffer, mais forte no centro e some na borda (`forca` 0..256 no centro).
    pub fn brilho(&mut self, cx: usize, cy: usize, r: usize, cor: u32, forca: usize) {
        let [x0, y0, x1, y1] = self.clip; let r2 = (r * r) as i64;
        for j in cy.saturating_sub(r).max(y0)..(cy + r + 1).min(y1) { for i in cx.saturating_sub(r).max(x0)..(cx + r + 1).min(x1) {
            let (dx, dy) = (i as i64 - cx as i64, j as i64 - cy as i64); let d2 = dx * dx + dy * dy; if d2 >= r2 { continue }
            let f = 256 - (d2 * 256 / r2) as usize; let a = forca * f / 256 * f / 256; // queda quadratica: miolo forte, borda suave
            let o = unsafe { *self.buf.add(j * self.w + i) }; self.ponto(i, j, mistura(o, cor, a)) } }
    }
    /// Icone Oxygen `id` (ver `icones::ids`) com transparencia, numa caixa de `lado` x `lado` em (x, y); se o tamanho exato nao existir usa o mais proximo, centralizado.
    pub fn icone(&mut self, id: u8, lado: usize, x: usize, y: usize) {
        let Some(ic) = icones::achar(id, lado) else { return };
        let (x, y, [x0, y0, x1, y1]) = ((x + lado.saturating_sub(ic.lado) / 2), (y + lado.saturating_sub(ic.lado) / 2), self.clip);
        let (sl, big) = (ic.lado, ic.lado > lado && lado > 0); // so ha tamanho maior (ex.: lixeira sem 16): reduz por amostragem para caber na caixa
        ic.para_cada(|i, j, c| { if big && ((i > 0 && (i - 1) * lado / sl == i * lado / sl) || (j > 0 && (j - 1) * lado / sl == j * lado / sl)) { return } let (i, j) = if big { (i * lado / sl, j * lado / sl) } else { (i, j) }; let (px, py) = (x + i, y + j);
            if px >= x0 && px < x1 && py >= y0 && py < y1 { let o = unsafe { *self.buf.add(py * self.w + px) }; self.ponto(px, py, icones::sobre(o, c)) } });
    }
    pub fn texto(&mut self, x: usize, y: usize, s: &str, c: u32) {
        let [x0, y0, x1, y1] = self.clip;
        for (k, ch) in s.bytes().enumerate() {
            let px = x + k * 8; if px >= x1 { break } if px + 8 <= x0 { continue }
            for r in 0..16 { if y + r < y0 || y + r >= y1 { continue } let b = self.fonte[ch as usize * 16 + r]; for i in 0..8 { if b & (0x80 >> i) != 0 && px + i >= x0 && px + i < x1 { self.ponto(px + i, y + r, c) } } }
        }
    }
    /// Copia o retangulo do back buffer para o fb (apaga o cursor que estiver ali).
    pub fn mostrar(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let (x1, y1) = ((x + w).min(self.w), (y + h).min(self.h));
        for j in y..y1 { for i in x..x1 { unsafe { *self.fb.add(j * (self.pitch / 4) + i) = *self.buf.add(j * self.w + i) } } }
    }
    pub fn mostrar_tudo(&mut self) { self.mostrar(0, 0, self.w, self.h) }
    /// Seta do capitaine-cursors direto no fb, misturada (alfa) com o back buffer; (x, y) = ponto ativo.
    pub fn cursor(&mut self, x: usize, y: usize) {
        let (cw, ch, hx, hy) = cur();
        for j in 0..ch { for i in 0..cw {
            let (px, py) = (x + i, y + j); if px < hx || py < hy { continue } let (px, py) = (px - hx, py - hy);
            if px >= self.w || py >= self.h { continue }
            let o = 4 + (j * cw + i) * 4; let a = CUR[o + 3] as usize; if a == 0 { continue }
            let c = (CUR[o] as u32) << 16 | (CUR[o + 1] as u32) << 8 | CUR[o + 2] as u32;
            unsafe { let bg = *self.buf.add(py * self.w + px); *self.fb.add(py * (self.pitch / 4) + px) = if a == 255 { c } else { mistura(bg, c, a) } }
        } }
    }
    /// Apaga a seta que estava em (x, y) recopiando o back buffer.
    pub fn apagar_cursor(&mut self, x: usize, y: usize) { let (cw, ch, hx, hy) = cur(); self.mostrar(x.saturating_sub(hx), y.saturating_sub(hy), cw, ch) }
}
