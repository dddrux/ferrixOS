//! Texto no framebuffer com a fonte 8x8 embutida (sem alloc). Útil para logs no kernel.
use crate::font_data::FONT8X8;
use crate::Surface;
use core::fmt;

pub const GW: usize = 8;
pub const GH: usize = 8;

impl Surface {
    /// Desenha um caractere ASCII (não-ASCII vira '?') ampliado `scale` vezes.
    /// `bg = None` deixa o fundo transparente.
    pub fn draw_char(&mut self, x: usize, y: usize, ch: char, fg: u32, bg: Option<u32>, scale: usize) {
        let g = &FONT8X8[if (ch as u32) < 128 { ch as usize } else { b'?' as usize }];
        for (row, bits) in g.iter().enumerate() {
            for col in 0..GW {
                let on = bits >> col & 1 == 1;
                let c = if on { Some(fg) } else { bg };
                if let Some(c) = c { self.fill(x + col * scale, y + row * scale, scale, scale, c) }
            }
        }
    }
    /// Desenha uma string; `\n` quebra linha. Retorna (x, y) após o último caractere.
    pub fn draw_text(&mut self, x: usize, y: usize, s: &str, fg: u32, bg: Option<u32>, scale: usize) -> (usize, usize) {
        let (mut cx, mut cy) = (x, y);
        for ch in s.chars() {
            if ch == '\n' { cx = x; cy += GH * scale; continue; }
            self.draw_char(cx, cy, ch, fg, bg, scale);
            cx += GW * scale;
        }
        (cx, cy)
    }
}

/// Console de texto simples: `write!(con, ...)` com quebra de linha e rolagem por cópia.
pub struct Console<'b> { pub s: &'b mut Surface, pub fg: u32, pub bg: u32, pub scale: usize, col: usize, row: usize }

impl<'b> Console<'b> {
    pub fn new(s: &'b mut Surface, fg: u32, bg: u32, scale: usize) -> Self {
        Self { s, fg, bg, scale: scale.max(1), col: 0, row: 0 }
    }
    fn cols(&self) -> usize { self.s.w / (GW * self.scale) }
    fn rows(&self) -> usize { self.s.h / (GH * self.scale) }
    fn newline(&mut self) {
        self.col = 0;
        if self.row + 1 < self.rows() { self.row += 1; return; }
        // rola uma linha de texto para cima
        let lh = GH * self.scale;
        let (w, pitch) = (self.s.w, self.s.pitch);
        for y in 0..self.s.h.saturating_sub(lh) {
            unsafe { core::ptr::copy(self.s.ptr.add((y + lh) * pitch), self.s.ptr.add(y * pitch), w) }
        }
        let h = self.s.h; let bg = self.bg;
        self.s.fill(0, h - lh, w, lh, bg);
    }
}

impl<'b> fmt::Write for Console<'b> {
    fn write_str(&mut self, t: &str) -> fmt::Result {
        if self.cols() == 0 || self.rows() == 0 { return Ok(()); } // tela menor que um glifo
        for ch in t.chars() {
            if ch == '\n' { self.newline(); continue; }
            if self.col >= self.cols() { self.newline(); }
            let (x, y) = (self.col * GW * self.scale, self.row * GH * self.scale);
            let (fg, bg, sc) = (self.fg, Some(self.bg), self.scale);
            self.s.draw_char(x, y, ch, fg, bg, sc);
            self.col += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod t {
    use super::*; use core::fmt::Write;
    #[test] fn glifo_e_escala() {
        let mut px = vec![0u32; 32 * 32];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), 32, 32, 32) };
        s.draw_char(0, 0, 'A', 1, Some(2), 1);
        let on = px[..8 * 32].iter().filter(|&&p| p == 1).count();
        assert!(on > 10 && on < 40, "{on}");
        assert_eq!(px[7 * 32 + 0..7 * 32 + 8].iter().filter(|&&p| p == 2).count() + px[7 * 32..7 * 32 + 8].iter().filter(|&&p| p == 1).count(), 8);
        let mut px2 = vec![0u32; 32 * 32];
        let mut s2 = unsafe { Surface::new(px2.as_mut_ptr(), 32, 32, 32) };
        s2.draw_char(0, 0, 'A', 1, None, 2);
        assert_eq!(px2.iter().filter(|&&p| p == 1).count(), on * 4);
        assert_eq!(px2[31 * 32 + 31], 0); // fundo transparente
    }
    #[test] fn texto_e_console_rola() {
        let mut px = vec![0u32; 32 * 16];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), 32, 16, 32) };
        let (x, y) = s.draw_text(0, 0, "ab\nc", 1, None, 1);
        assert_eq!((x, y), (8, 8));
        let mut con = Console::new(&mut s, 7, 0, 1); // 4 colunas x 2 linhas
        write!(con, "AAAA\nBBBB\nCCCC").unwrap(); // força rolagem
        assert!(px[0..8].iter().any(|&p| p == 7)); // linha 0 agora é "BBBB"
        assert!(px[8 * 32..9 * 32].iter().any(|&p| p == 7)); // linha 1 é "CCCC"
    }
    #[test] fn console_degenerado() {
        let mut px = vec![0u32; 4 * 4]; let mut s = unsafe { Surface::new(px.as_mut_ptr(), 4, 4, 4) };
        let mut c = Console::new(&mut s, 1, 0, 0); write!(c, "abc\ndef").unwrap(); // tela < glifo e escala 0: sem panic
    }
    #[test] fn nao_ascii() { let mut px = vec![0u32; 64]; let mut s = unsafe { Surface::new(px.as_mut_ptr(), 8, 8, 8) };
        s.draw_char(0, 0, 'é', 1, None, 1); let a = px.clone(); px.fill(0);
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), 8, 8, 8) }; s.draw_char(0, 0, '?', 1, None, 1); assert_eq!(a, px); }
}
