//! Console de texto VGA 80x25 em 0xB8000 (rolagem simples).
const BUF: *mut u16 = 0xB8000 as *mut u16;
use crate::fb;
/// Colunas x linhas do console: 80x25 em modo texto; com framebuffer, a tela inteira (ex.: 160x48 em 1280x768).
pub fn dims() -> (usize, usize) { if fb::active() { fb::dims() } else { (80, 25) } }
/// Celula `i` da tela: texto VGA em 0xB8000 ou, com framebuffer ligado, o desenho em `fb`.
fn wr(i: usize, v: u16) { if fb::active() { fb::put(i, v) } else { unsafe { BUF.add(i).write_volatile(v) } } }
fn rd(i: usize) -> u16 { if fb::active() { fb::get(i) } else { unsafe { BUF.add(i).read_volatile() } } }
pub struct Vga { row: usize, col: usize, attr: u16 }
impl Vga {
    pub const fn new() -> Self { Vga { row: 0, col: 0, attr: 0x0700 } }
    pub fn set_color(&mut self, fg: u8, bg: u8) { self.attr = ((bg as u16) << 12) | ((fg as u16) << 8) }
    pub fn clear(&mut self) { let (w, h) = dims(); for i in 0..w * h { wr(i, self.attr | b' ' as u16) } self.row = 0; self.col = 0 }
    fn scroll(&mut self) {
        let (w, h) = dims();
        if fb::active() { fb::scroll(1, self.attr | b' ' as u16) } else {
            for i in 0..w * (h - 1) { wr(i, rd(i + w)) }
            for i in w * (h - 1)..w * h { wr(i, self.attr | b' ' as u16) }
        }
        self.row = h - 1;
    }
    pub fn put(&mut self, b: u8) {
        let (w, h) = dims();
        match b {
            b'\n' => { self.col = 0; self.row += 1 }
            b'\r' => self.col = 0,
            8 => { if self.col > 0 { self.col -= 1; wr(self.row * w + self.col, self.attr | b' ' as u16) } }
            _ => {
                if self.col == w { self.col = 0; self.row += 1 }
                if self.row == h { self.scroll() }
                wr(self.row * w + self.col, self.attr | b as u16);
                self.col += 1;
            }
        }
        if self.row == h { self.scroll() }
    }
}
impl Vga {
    pub fn cell(&mut self, row: usize, col: usize, b: u8, attr: u8) { let (w, h) = dims(); if row < h && col < w { wr(row * w + col, (attr as u16) << 8 | b as u16) } }
}
impl Vga {
    /// Move o cursor piscante de hardware para a posicao de escrita.
    pub fn cursor(&self) {
        let (w, h) = dims();
        if fb::active() { fb::set_cursor(self.row.min(h - 1), self.col.min(w - 1)); return }
        let pos = (self.row * w + self.col).min(w * h - 1) as u16;
        unsafe { use crate::arch::outb; outb(0x3D4, 0x0F); outb(0x3D5, pos as u8); outb(0x3D4, 0x0E); outb(0x3D5, (pos >> 8) as u8) }
    }
}
impl Vga {
    pub fn pos(&self) -> (usize, usize) { (self.row, self.col) }
    pub fn set_pos(&mut self, row: usize, col: usize) { let (w, h) = dims(); self.row = row.min(h - 1); self.col = col.min(w - 1) }
    pub fn snapshot(&self, out: &mut [u16]) { let (w, h) = dims(); for i in 0..(w * h).min(out.len()) { out[i] = rd(i) } }
    pub fn load(&mut self, src: &[u16], row: usize, col: usize) { let (w, h) = dims(); for i in 0..(w * h).min(src.len()) { wr(i, src[i]) } self.set_pos(row, col) }
    pub fn show_cursor(&self, on: bool) { if fb::active() { fb::show_cursor(on); return } unsafe { use crate::arch::{inb, outb}; outb(0x3D4, 0x0A); let v = inb(0x3D5); outb(0x3D5, if on { v & !0x20 } else { v | 0x20 }) } }
}
