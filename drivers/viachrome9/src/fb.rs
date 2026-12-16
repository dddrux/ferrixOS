//! Backbuffer em RAM com `present` para o framebuffer (evita flicker e leitura lenta de VRAM).
use crate::Surface;

pub struct BackBuffer<'a> { px: &'a mut [u32], w: usize, h: usize }

impl<'a> BackBuffer<'a> {
    /// `px` precisa ter ao menos w*h pixels (fornecido por você, sem alloc).
    pub fn new(px: &'a mut [u32], w: usize, h: usize) -> Option<Self> {
        if px.len() < w.checked_mul(h)? { None } else { Some(Self { px, w, h }) }
    }
    pub fn width(&self) -> usize { self.w }
    pub fn height(&self) -> usize { self.h }
    pub fn surface(&mut self) -> Surface { unsafe { Surface::new(self.px.as_mut_ptr(), self.w, self.h, self.w) } }
    pub fn clear(&mut self, c: u32) { for p in self.px[..self.w * self.h].iter_mut() { *p = c } }
    /// Copia o quadro inteiro para o framebuffer (linha a linha, respeitando o pitch).
    pub fn present(&self, front: &mut Surface) { self.present_rect(front, 0, 0, self.w, self.h) }
    /// Copia só um retângulo (útil para atualizações parciais).
    pub fn present_rect(&self, front: &mut Surface, x: usize, y: usize, w: usize, h: usize) {
        let x1 = (x + w).min(self.w).min(front.w);
        let y1 = (y + h).min(self.h).min(front.h);
        if x >= x1 { return; }
        for j in y..y1 {
            unsafe { core::ptr::copy_nonoverlapping(self.px.as_ptr().add(j * self.w + x), front.ptr.add(j * front.pitch + x), x1 - x) }
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn present_respeita_pitch() {
        let mut bb = vec![0u32; 16];
        let mut b = BackBuffer::new(&mut bb, 4, 4).unwrap();
        { let mut s = b.surface(); s.fill(0, 0, 4, 4, 5); s.put(3, 3, 9); }
        let mut front = vec![0u32; 6 * 4]; // pitch 6 > largura 4
        let mut f = unsafe { Surface::new(front.as_mut_ptr(), 4, 4, 6) };
        b.present(&mut f);
        assert_eq!(front[0], 5); assert_eq!(front[3 * 6 + 3], 9); assert_eq!(front[4], 0); // padding intacto
        let mut f2v = vec![0u32; 16];
        let mut f2 = unsafe { Surface::new(f2v.as_mut_ptr(), 4, 4, 4) };
        b.present_rect(&mut f2, 1, 1, 2, 2);
        assert_eq!(f2v[0], 0); assert_eq!(f2v[5], 5);
        assert!(BackBuffer::new(&mut vec![0u32; 3], 2, 2).is_none());
    }
}
