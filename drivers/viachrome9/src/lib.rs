//! Driver portável (no_std, sem alloc) para VIA Chrome9 HC3 (PCI 1106:3371).
//! O kernel hospedeiro só implementa `Hal`. 3D: rasterizador por software
//! (depth buffer + Gouraud) sobre framebuffer linear; backend HW fica atrás de `Gpu`.
#![cfg_attr(not(test), no_std)]

pub const VIA_VENDOR: u16 = 0x1106;
pub const CHROME9_HC3: u16 = 0x3371;

/// Interface mínima que o seu kernel precisa fornecer.
pub trait Hal {
    fn pci_read32(&self, bus: u8, dev: u8, func: u8, off: u8) -> u32;
    fn pci_write32(&mut self, bus: u8, dev: u8, func: u8, off: u8, v: u32);
    /// Mapeia região física e devolve ponteiro virtual.
    fn map_phys(&mut self, phys: u64, len: usize) -> *mut u8;
    fn delay_us(&self, us: u32);
    /// Porta de I/O (x86). Necessária para o núcleo VGA (CRTC/SEQ).
    fn outb(&mut self, port: u16, v: u8);
    fn inb(&self, port: u16) -> u8;
}

pub mod hw;
pub mod accel;
pub mod timing;
pub mod math;
pub mod mesh;
pub mod tex;
pub mod fb;
pub mod font_data;
pub mod text;

#[derive(Debug, Clone, Copy)]
pub struct PciAddr { pub bus: u8, pub dev: u8, pub func: u8 }

/// Varre o barramento PCI atrás da GPU.
pub fn probe<H: Hal>(h: &H) -> Option<PciAddr> {
    for bus in 0..=255u8 { for dev in 0..32u8 {
        let id = h.pci_read32(bus, dev, 0, 0);
        if id & 0xFFFF == VIA_VENDOR as u32 && (id >> 16) as u16 == CHROME9_HC3 {
            return Some(PciAddr { bus, dev, func: 0 });
        }
    }}
    None
}

/// Superfície de pixels XRGB8888.
pub struct Surface { pub ptr: *mut u32, pub w: usize, pub h: usize, pub pitch: usize /*em pixels*/ }

impl Surface {
    /// # Safety
    /// `ptr` deve ser alinhado a 4 bytes e apontar para `h * pitch` pixels (u32) válidos
    /// para leitura e escrita durante toda a vida da `Surface`; `pitch >= w` (em pixels).
    pub unsafe fn new(ptr: *mut u32, w: usize, h: usize, pitch: usize) -> Self { Self { ptr, w, h, pitch } }
    #[inline] pub fn put(&mut self, x: usize, y: usize, c: u32) {
        if x < self.w && y < self.h { unsafe { *self.ptr.add(y * self.pitch + x) = c } }
    }
    /// Preenche por linhas (`slice::fill` = rep stosd), cortando na superficie.
    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) {
        if x >= self.w || y >= self.h { return; }
        let (x1, y1) = (x.saturating_add(w).min(self.w), y.saturating_add(h).min(self.h));
        for j in y..y1 { unsafe { core::slice::from_raw_parts_mut(self.ptr.add(j * self.pitch + x), x1 - x).fill(c) } }
    }
    /// Linha de Bresenham.
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        if y0 == y1 && y0 >= 0 { let (a, b) = (x0.min(x1).max(0) as usize, x0.max(x1)); if b >= 0 { self.fill(a, y0 as usize, (b as usize).saturating_sub(a).saturating_add(1), 1, c); } return; } // horizontal: 1 linha
        let (x0, y0, x1, y1) = (x0 as i64, y0 as i64, x1 as i64, y1 as i64); // i64: sem overflow
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        if dx > 1 << 16 || -dy > 1 << 16 { return; } // coordenadas absurdas: evita loop de bilhões de passos
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut e) = (x0, y0, dx + dy);
        loop {
            if x >= 0 && y >= 0 { self.put(x as usize, y as usize, c); }
            if x == x1 && y == y1 { break; }
            let e2 = 2 * e;
            if e2 >= dy { e += dy; x += sx; }
            if e2 <= dx { e += dx; y += sy; }
        }
    }
    /// Mistura `c` sobre o pixel com alpha 0..=255.
    pub fn blend(&mut self, x: usize, y: usize, c: u32, a: u32) {
        if x >= self.w || y >= self.h { return; }
        let d = unsafe { *self.ptr.add(y * self.pitch + x) };
        let m = |s: u32, t: u32| (s * a + t * (255 - a)) / 255;
        let o = (m((c >> 16) & 255, (d >> 16) & 255) << 16) | (m((c >> 8) & 255, (d >> 8) & 255) << 8) | m(c & 255, d & 255);
        self.put(x, y, o);
    }
    /// Copia por linhas (memmove), cortando na origem e no destino.
    pub fn blit(&mut self, src: &Surface, sx: usize, sy: usize, dx: usize, dy: usize, w: usize, h: usize) {
        if sx >= src.w || sy >= src.h || dx >= self.w || dy >= self.h { return; }
        let w = w.min(src.w - sx).min(self.w - dx);
        let h = h.min(src.h - sy).min(self.h - dy);
        for j in 0..h { unsafe { core::ptr::copy(src.ptr.add((sy + j) * src.pitch + sx), self.ptr.add((dy + j) * self.pitch + dx), w) } }
    }
    /// Copia ampliada/reduzida (vizinho mais proximo, exato: pixel i da origem = i*sw/dw) do retangulo (sx,sy,sw,sh) de `src`
    /// para (dx,dy,dw,dh) daqui; o que cai fora da superficie e cortado. Sem divisao por pixel (passo inteiro tipo Bresenham)
    /// e linhas de origem repetidas viram copia da linha ja pronta. Feito para emuladores (GBA 240x160 -> janela).
    pub fn blit_scaled(&mut self, src: &Surface, sx: usize, sy: usize, sw: usize, sh: usize, dx: usize, dy: usize, dw: usize, dh: usize) {
        if sw == 0 || sh == 0 || dw == 0 || dh == 0 || sx >= src.w || sy >= src.h || dx >= self.w || dy >= self.h { return; }
        let (sw, sh) = (sw.min(src.w - sx), sh.min(src.h - sy));
        let (vw, vh) = (dw.min(self.w - dx), dh.min(self.h - dy));
        let (qs, rs) = (sw / dw, sw % dw);
        let mut prev = usize::MAX;
        for j in 0..vh {
            let srow = (j as u64 * sh as u64 / dh as u64) as usize;
            let d = unsafe { self.ptr.add((dy + j) * self.pitch + dx) };
            if srow == prev && j > 0 { unsafe { core::ptr::copy_nonoverlapping(d.sub(self.pitch) as *const u32, d, vw) } continue; }
            let s = unsafe { src.ptr.add((sy + srow) * src.pitch + sx) as *const u32 };
            let (mut q, mut r) = (0usize, 0usize);
            for i in 0..vw { unsafe { *d.add(i) = *s.add(q) } r += rs; q += qs; if r >= dw { r -= dw; q += 1; } }
            prev = srow;
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Vertex { pub x: f32, pub y: f32, pub z: f32, pub r: f32, pub g: f32, pub b: f32 }

/// Contexto 3D por software; `zbuf` com w*h floats fornecido pelo chamador.
pub struct Ctx3d<'a> { pub zbuf: &'a mut [f32] }

impl<'a> Ctx3d<'a> {
    pub fn clear_depth(&mut self) { for z in self.zbuf.iter_mut() { *z = f32::MAX } }

    /// Vértices já em coordenadas de tela (x,y em pixels; z = profundidade).
    pub fn triangle(&mut self, s: &mut Surface, a: Vertex, b: Vertex, c: Vertex) {
        let edge = |p: &Vertex, q: &Vertex, x: f32, y: f32| (x - p.x) * (q.y - p.y) - (y - p.y) * (q.x - p.x);
        let area = edge(&a, &b, c.x, c.y);
        if area == 0.0 { return; }
        let minx = a.x.min(b.x).min(c.x).max(0.0) as usize;
        let miny = a.y.min(b.y).min(c.y).max(0.0) as usize;
        let maxx = (a.x.max(b.x).max(c.x).max(0.0) as usize + 1).min(s.w);
        let maxy = (a.y.max(b.y).max(c.y).max(0.0) as usize + 1).min(s.h);
        for y in miny..maxy { for x in minx..maxx {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = edge(&b, &c, px, py) / area;
            let w1 = edge(&c, &a, px, py) / area;
            let w2 = edge(&a, &b, px, py) / area;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }
            let z = w0 * a.z + w1 * b.z + w2 * c.z;
            let zi = y * s.w + x;
            if zi >= self.zbuf.len() || z >= self.zbuf[zi] { continue; }
            self.zbuf[zi] = z;
            let ch = |u: f32, v: f32, t: f32| ((w0 * u + w1 * v + w2 * t).clamp(0.0, 1.0) * 255.0) as u32;
            s.put(x, y, (ch(a.r, b.r, c.r) << 16) | (ch(a.g, b.g, c.g) << 8) | ch(a.b, b.b, c.b));
        }}
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn extremos_sem_overflow() {
        let mut px = vec![0u32; 16]; let mut s = unsafe { Surface::new(px.as_mut_ptr(), 4, 4, 4) };
        s.fill(usize::MAX - 1, usize::MAX - 1, usize::MAX, usize::MAX, 1);
        s.fill(0, 0, usize::MAX, usize::MAX, 2); assert!(px.iter().all(|&p| p == 2));
        let src = unsafe { Surface::new(px.as_mut_ptr(), 4, 4, 4) };
        s.blit(&src, usize::MAX, usize::MAX, usize::MAX, 0, usize::MAX, usize::MAX);
    }
    #[test] fn linha_extrema_sem_overflow() {
        let mut px = vec![0u32; 16]; let mut s = unsafe { Surface::new(px.as_mut_ptr(), 4, 4, 4) };
        s.line(0, 0, 3, 3, 1); s.line(3, 0, 0, 3, 2); // direções opostas
        assert_eq!(px[0], 1); assert_eq!(px[3], 2);
        s.line(i32::MIN, 0, 2, 0, 3); // não deve estourar (rápido: só testamos limites do cálculo)
    }
    #[test] fn linha_e_blend() {
        let mut px = vec![0u32; 64];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), 8, 8, 8) };
        s.line(0, 0, 7, 7, 9);
        assert_eq!(px[0], 9); assert_eq!(px[63], 9); assert_eq!(px[3 * 8 + 3], 9);
        s.blend(1, 0, 0xFF0000, 128);
        assert_eq!(px[1] >> 16, 128);
    }
}
#[cfg(test)]
mod t0 {
    use super::*;
    #[test] fn tri_depth() {
        let (w, h) = (64, 64);
        let mut px = vec![0u32; w * h];
        let mut zb = vec![0f32; w * h];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), w, h, w) };
        let mut c = Ctx3d { zbuf: &mut zb };
        c.clear_depth();
        let v = |x, y, z, r, g, b| Vertex { x, y, z, r, g, b };
        c.triangle(&mut s, v(5., 5., 0.5, 1., 0., 0.), v(60., 5., 0.5, 1., 0., 0.), v(5., 60., 0.5, 1., 0., 0.));
        c.triangle(&mut s, v(5., 5., 0.9, 0., 0., 1.), v(60., 5., 0.9, 0., 0., 1.), v(5., 60., 0.9, 0., 0., 1.));
        assert_eq!(px[10 * w + 10], 0xFF0000); // o mais próximo vence
    }
    #[test] fn fill() {
        let mut px = vec![0u32; 16];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), 4, 4, 4) };
        s.fill(1, 1, 2, 2, 7);
        assert_eq!(px[5], 7); assert_eq!(px[0], 0);
    }
}
#[cfg(test)]
mod t_acel {
    use super::*;
    fn surf(v: &mut Vec<u32>, w: usize, h: usize, p: usize) -> Surface { unsafe { Surface::new(v.as_mut_ptr(), w, h, p) } }
    #[test] fn fill_corta_e_respeita_pitch() {
        let mut v = vec![0u32; 6 * 4]; let mut s = surf(&mut v, 4, 4, 6);
        s.fill(2, 2, 100, 100, 7); s.fill(9, 0, 3, 3, 8);
        for y in 0..4 { for x in 0..6 { let e = if y >= 2 && (2..4).contains(&x) { 7 } else { 0 }; assert_eq!(v[y * 6 + x], e, "{x},{y}"); } }
    }
    #[test] fn linha_horizontal_rapida_igual_a_bresenham() {
        let mut a = vec![0u32; 64]; let mut b = vec![0u32; 64];
        surf(&mut a, 8, 8, 8).line(6, 3, -4, 3, 9); surf(&mut a, 8, 8, 8).line(2, 5, 40, 5, 4);
        { let mut s = surf(&mut b, 8, 8, 8); for x in 0..=6 { s.put(x, 3, 9); } for x in 2..8 { s.put(x, 5, 4); } }
        assert_eq!(a, b);
    }
    #[test] fn blit_corta_origem_e_destino() {
        let mut sv: Vec<u32> = (0..25).collect(); let src = surf(&mut sv, 5, 5, 5);
        let mut dv = vec![99u32; 16]; let mut d = surf(&mut dv, 4, 4, 4);
        d.blit(&src, 3, 3, 3, 3, 10, 10); // so cabe 1 pixel
        assert_eq!(dv[15], 18); assert_eq!(dv[14], 99);
    }
    fn ref_escala(src: &[u32], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u32> {
        let mut o = vec![0; dw * dh]; for y in 0..dh { for x in 0..dw { o[y * dw + x] = src[(y * sh / dh) * sw + x * sw / dw] } } o
    }
    #[test] fn blit_scaled_igual_a_formula() {
        let sv: Vec<u32> = (0..240 * 160u32).map(|i| i.wrapping_mul(2654435761)).collect();
        for &(dw, dh) in &[(480usize, 320usize), (333, 201), (240, 160), (700, 500), (100, 60), (1, 1), (241, 161)] {
            let mut s2 = sv.clone(); let src = surf(&mut s2, 240, 160, 240);
            let mut dv = vec![0u32; dw * dh]; let mut d = surf(&mut dv, dw, dh, dw);
            d.blit_scaled(&src, 0, 0, 240, 160, 0, 0, dw, dh);
            assert_eq!(dv, ref_escala(&sv, 240, 160, dw, dh), "{dw}x{dh}");
        }
    }
    #[test] fn blit_scaled_corta_no_destino_e_respeita_pitch() {
        let sv: Vec<u32> = (0..240 * 160u32).collect(); let mut s2 = sv.clone(); let src = surf(&mut s2, 240, 160, 240);
        let (dw, dh) = (480, 320); let mut dv = vec![7u32; 200 * 100]; let mut d = surf(&mut dv, 150, 100, 200); // janela maior que a tela
        d.blit_scaled(&src, 0, 0, 240, 160, 10, 5, dw, dh);
        let full = ref_escala(&sv, 240, 160, dw, dh);
        for y in 0..100 { for x in 0..200 { let e = if x >= 10 && x < 150 && y >= 5 { full[(y - 5) * dw + (x - 10)] } else { 7 }; assert_eq!(dv[y * 200 + x], e, "{x},{y}"); } }
        d.blit_scaled(&src, 0, 0, 0, 160, 0, 0, 10, 10); d.blit_scaled(&src, 999, 0, 5, 5, 0, 0, 10, 10); // sem efeito, sem panico
    }
}
