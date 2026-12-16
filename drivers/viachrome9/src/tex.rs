//! Texturas com mapeamento UV perspectivamente correto e iluminação difusa plana.
use crate::math::{Mat4, Vec4};
use crate::mesh::Cull;
use crate::{Ctx3d, Surface};

pub struct Texture<'a> { pub data: &'a [u32], pub w: usize, pub h: usize }
impl<'a> Texture<'a> {
    /// Amostragem nearest com repetição (wrap).
    pub fn sample(&self, u: f32, v: f32) -> u32 {
        let f = |t: f32| { let r = t - (t as i32) as f32; if r < 0.0 { r + 1.0 } else { r } };
        if self.w == 0 || self.h == 0 { return 0; }
        let x = ((f(u) * self.w as f32) as usize).min(self.w - 1);
        let y = ((f(v) * self.h as f32) as usize).min(self.h - 1);
        self.data.get(y * self.w + x).copied().unwrap_or(0)
    }
}

pub struct TexVertex { pub pos: [f32; 3], pub uv: [f32; 2] }

#[derive(Clone, Copy)]
struct Cv { p: Vec4, uv: [f32; 2] }
#[derive(Clone, Copy, Default)]
struct Sv { x: f32, y: f32, z: f32, iw: f32, uw: f32, vw: f32 }

/// Escala os canais de `c` por `l` (0..=1).
pub fn shade(c: u32, l: f32) -> u32 {
    let l = l.clamp(0.0, 1.0);
    let k = |s: u32| (((c >> s) & 255) as f32 * l) as u32;
    (k(16) << 16) | (k(8) << 8) | k(0)
}

fn lerp(a: &Cv, b: &Cv, t: f32) -> Cv {
    let l = |x: f32, y: f32| x + (y - x) * t;
    Cv { p: Vec4::new(l(a.p.x, b.p.x), l(a.p.y, b.p.y), l(a.p.z, b.p.z), l(a.p.w, b.p.w)), uv: [l(a.uv[0], b.uv[0]), l(a.uv[1], b.uv[1])] }
}

impl<'a> Ctx3d<'a> {
    /// Malha texturada. `light` (0..=1) multiplica a cor amostrada.
    pub fn draw_mesh_tex(&mut self, s: &mut Surface, verts: &[TexVertex], idx: &[u16], mvp: &Mat4, cull: Cull, tex: &Texture, light: f32) {
        let (sw, sh) = (s.w, s.h);
        for t in idx.chunks_exact(3) {
            let (Some(a), Some(b), Some(c)) = (verts.get(t[0] as usize), verts.get(t[1] as usize), verts.get(t[2] as usize)) else { continue }; // índice inválido: ignora
            let mk = |a: &TexVertex| Cv { p: mvp.apply(Vec4::new(a.pos[0], a.pos[1], a.pos[2], 1.0)), uv: a.uv };
            let v: [Cv; 3] = [mk(a), mk(b), mk(c)];
            let mut out = [v[0]; 4]; let mut n = 0;
            for i in 0..3 {
                let (a, b) = (&v[i], &v[(i + 1) % 3]);
                let (da, db) = (a.p.z + a.p.w, b.p.z + b.p.w);
                if da >= 0.0 && n < 4 { out[n] = *a; n += 1; }
                if (da >= 0.0) != (db >= 0.0) && n < 4 { out[n] = lerp(a, b, da / (da - db)); n += 1; }
            }
            if n < 3 || out[..n].iter().any(|c| c.p.w < 1e-6) { continue; }
            let sv: [Sv; 4] = core::array::from_fn(|i| { let c = &out[i.min(n - 1)]; let iw = 1.0 / c.p.w;
                Sv { x: (c.p.x * iw * 0.5 + 0.5) * sw as f32, y: (1.0 - (c.p.y * iw * 0.5 + 0.5)) * sh as f32,
                     z: c.p.z * iw * 0.5 + 0.5, iw, uw: c.uv[0] * iw, vw: c.uv[1] * iw } });
            for k in 1..n - 1 { self.tri_tex(s, sv[0], sv[k], sv[k + 1], cull, tex, light); }
        }
    }

    fn tri_tex(&mut self, s: &mut Surface, a: Sv, b: Sv, c: Sv, cull: Cull, tex: &Texture, light: f32) {
        let edge = |p: &Sv, q: &Sv, x: f32, y: f32| (x - p.x) * (q.y - p.y) - (y - p.y) * (q.x - p.x);
        let area = edge(&a, &b, c.x, c.y);
        if area == 0.0 || (cull == Cull::Back && area <= 0.0) { return; }
        let minx = a.x.min(b.x).min(c.x).max(0.0) as usize;
        let miny = a.y.min(b.y).min(c.y).max(0.0) as usize;
        let maxx = (a.x.max(b.x).max(c.x).max(0.0) as usize + 1).min(s.w);
        let maxy = (a.y.max(b.y).max(c.y).max(0.0) as usize + 1).min(s.h);
        for y in miny..maxy { for x in minx..maxx {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (w0, w1, w2) = (edge(&b, &c, px, py) / area, edge(&c, &a, px, py) / area, edge(&a, &b, px, py) / area);
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue; }
            let z = w0 * a.z + w1 * b.z + w2 * c.z;
            let zi = y * s.w + x;
            if zi >= self.zbuf.len() || z >= self.zbuf[zi] { continue; }
            let iw = w0 * a.iw + w1 * b.iw + w2 * c.iw;
            let (u, v) = ((w0 * a.uw + w1 * b.uw + w2 * c.uw) / iw, (w0 * a.vw + w1 * b.vw + w2 * c.vw) / iw);
            self.zbuf[zi] = z;
            s.put(x, y, shade(tex.sample(u, v), light));
        }}
    }
}

#[cfg(test)]
mod t {
    use super::*;
    const T: [u32; 4] = [0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00];
    fn quad(cull: Cull, light: f32) -> Vec<u32> {
        let (w, h) = (64, 64);
        let mut px = vec![0u32; w * h]; let mut zb = vec![0f32; w * h];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), w, h, w) };
        let mut c = Ctx3d { zbuf: &mut zb }; c.clear_depth();
        let v = |x: f32, y: f32, u: f32, vv: f32| TexVertex { pos: [x, y, 0.0], uv: [u, vv] };
        let q = [v(-1., -1., 0., 1.), v(1., -1., 1., 1.), v(1., 1., 1., 0.), v(-1., 1., 0., 0.)];
        let m = Mat4::perspective(1.0, 1.0, 0.1, 50.0).mul(&Mat4::translate(0., 0., -3.));
        c.draw_mesh_tex(&mut s, &q, &[0, 1, 2, 0, 2, 3], &m, cull, &Texture { data: &T, w: 2, h: 2 }, light);
        px
    }
    #[test] fn quadrantes() {
        let px = quad(Cull::Back, 1.0);
        // y de tela cresce para baixo; uv.v=0 no topo -> topo-esq vermelho, topo-dir verde, baixo-esq azul, baixo-dir amarelo
        assert_eq!(px[26 * 64 + 26], 0xFF0000); assert_eq!(px[26 * 64 + 38], 0x00FF00);
        assert_eq!(px[38 * 64 + 26], 0x0000FF); assert_eq!(px[38 * 64 + 38], 0xFFFF00);
        assert_eq!(px[0], 0);
    }
    #[test] fn luz() { assert_eq!(quad(Cull::Back, 0.5)[26 * 64 + 26] >> 16, 127); assert_eq!(shade(0xFFFFFF, 2.0), 0xFFFFFF); }
    #[test] fn indice_invalido_nao_panica() {
        let mut px = vec![0u32; 64]; let mut zb = vec![0f32; 64];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), 8, 8, 8) }; let mut c = Ctx3d { zbuf: &mut zb }; c.clear_depth();
        let q = [TexVertex { pos: [0.; 3], uv: [0.; 2] }];
        c.draw_mesh_tex(&mut s, &q, &[0, 1, 2], &Mat4::I, Cull::None, &Texture { data: &T, w: 2, h: 2 }, 1.0);
    }
    #[test] fn textura_degenerada() {
        assert_eq!(Texture { data: &[], w: 0, h: 0 }.sample(0.5, 0.5), 0);
        assert_eq!(Texture { data: &T[..1], w: 2, h: 2 }.sample(0.9, 0.9), 0); // buffer menor que w*h
        let _ = Texture { data: &T, w: 2, h: 2 }.sample(f32::NAN, f32::INFINITY); // só não pode dar panic
    }
    #[test] fn wrap() { let t = Texture { data: &T, w: 2, h: 2 }; assert_eq!(t.sample(1.25, 0.25), t.sample(0.25, 0.25)); assert_eq!(t.sample(-0.75, 0.25), t.sample(0.25, 0.25)); }
}
