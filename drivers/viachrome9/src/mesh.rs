//! Malhas indexadas: transformação, clipping do plano near, culling de faces e desenho.
use crate::math::{Mat4, Vec4};
use crate::{Ctx3d, Surface, Vertex};

pub struct LitVertex { pub pos: [f32; 3], pub normal: [f32; 3], pub color: [f32; 3] }
/// `to_light`: vetor unitário da superfície PARA a luz. `ambient` em 0..=1.
pub struct Light { pub to_light: [f32; 3], pub ambient: f32 }

pub struct VertexIn { pub pos: [f32; 3], pub color: [f32; 3] }

#[derive(Clone, Copy, PartialEq)]
pub enum Cull { None, Back }

struct Clip { p: Vec4, c: [f32; 3] }

fn lerp(a: &Clip, b: &Clip, t: f32) -> Clip {
    let l = |x: f32, y: f32| x + (y - x) * t;
    Clip { p: Vec4::new(l(a.p.x,b.p.x), l(a.p.y,b.p.y), l(a.p.z,b.p.z), l(a.p.w,b.p.w)),
           c: [l(a.c[0],b.c[0]), l(a.c[1],b.c[1]), l(a.c[2],b.c[2])] }
}

fn to_screen(c: &Clip, w: usize, h: usize) -> Vertex {
    let iw = 1.0 / c.p.w;
    Vertex { x: (c.p.x * iw * 0.5 + 0.5) * w as f32, y: (1.0 - (c.p.y * iw * 0.5 + 0.5)) * h as f32,
             z: c.p.z * iw * 0.5 + 0.5, r: c.c[0], g: c.c[1], b: c.c[2] }
}

impl<'a> Ctx3d<'a> {
    /// Desenha uma malha indexada (índices de 3 em 3) com MVP; recorta no plano near.
    pub fn draw_mesh(&mut self, s: &mut Surface, verts: &[VertexIn], idx: &[u16], mvp: &Mat4, cull: Cull) {
        self.draw_with(s, idx, mvp, cull, &|i| verts.get(i).map(|v| (v.pos, v.color)));
    }

    /// Malha com normais: iluminação difusa por vértice (Gouraud).
    /// `model` leva do objeto ao mundo (escala uniforme); `vp` = projeção * câmera.
    pub fn draw_mesh_lit(&mut self, s: &mut Surface, verts: &[LitVertex], idx: &[u16], model: &Mat4, vp: &Mat4, cull: Cull, light: &Light) {
        let mvp = vp.mul(model);
        self.draw_with(s, idx, &mvp, cull, &|i| {
            let v = verts.get(i)?;
            let n = model.apply(Vec4::new(v.normal[0], v.normal[1], v.normal[2], 0.0));
            let l = crate::math::sqrt(n.x * n.x + n.y * n.y + n.z * n.z);
            let d = if l > 0.0 { (n.x * light.to_light[0] + n.y * light.to_light[1] + n.z * light.to_light[2]) / l } else { 0.0 };
            let k = light.ambient + (1.0 - light.ambient) * if d > 0.0 { d } else { 0.0 };
            Some((v.pos, [v.color[0] * k, v.color[1] * k, v.color[2] * k]))
        });
    }

    /// Desenha triângulos com MVP; cores vêm de `get(i)` = (posição, cor) do vértice `i`.
    fn draw_with(&mut self, s: &mut Surface, idx: &[u16], mvp: &Mat4, cull: Cull, get: &dyn Fn(usize) -> Option<([f32; 3], [f32; 3])>) {
        let (sw, sh) = (s.w, s.h);
        for t in idx.chunks_exact(3) {
            let (Some(a), Some(b), Some(c)) = (get(t[0] as usize), get(t[1] as usize), get(t[2] as usize)) else { continue }; // índice inválido: ignora o triângulo
            let mk = |(pos, color): ([f32; 3], [f32; 3])| Clip { p: mvp.apply(Vec4::new(pos[0], pos[1], pos[2], 1.0)), c: color };
            let v: [Clip; 3] = [mk(a), mk(b), mk(c)];
            // clip contra z >= -w (near): Sutherland-Hodgman, no máx. 4 vértices
            let mut out: [Option<Clip>; 4] = [None, None, None, None]; let mut n = 0;
            for i in 0..3 {
                let (a, b) = (&v[i], &v[(i + 1) % 3]);
                let (da, db) = (a.p.z + a.p.w, b.p.z + b.p.w);
                if da >= 0.0 && n < 4 { out[n] = Some(Clip { p: a.p, c: a.c }); n += 1; }
                if (da >= 0.0) != (db >= 0.0) && n < 4 { out[n] = Some(lerp(a, b, da / (da - db))); n += 1; }
            }
            if n < 3 || out.iter().flatten().any(|c| c.p.w < 1e-6) { continue; }
            let sv: [Vertex; 4] = core::array::from_fn(|i| out[i.min(n - 1)].as_ref().map(|c| to_screen(c, sw, sh)).unwrap_or_default());
            for k in 1..n - 1 {
                let (a, b, c) = (sv[0], sv[k], sv[k + 1]);
                let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                if cull == Cull::Back && area >= 0.0 { continue; } // y de tela invertido: frente = área negativa
                self.triangle(s, a, b, c);
            }
        }
    }
}

/// Cubo unitário (8 vértices coloridos, 12 triângulos, antihorário visto de fora).
pub const CUBE_V: [VertexIn; 8] = [
    VertexIn { pos: [-1.,-1.,-1.], color: [1.,0.,0.] }, VertexIn { pos: [ 1.,-1.,-1.], color: [0.,1.,0.] },
    VertexIn { pos: [ 1., 1.,-1.], color: [0.,0.,1.] }, VertexIn { pos: [-1., 1.,-1.], color: [1.,1.,0.] },
    VertexIn { pos: [-1.,-1., 1.], color: [1.,0.,1.] }, VertexIn { pos: [ 1.,-1., 1.], color: [0.,1.,1.] },
    VertexIn { pos: [ 1., 1., 1.], color: [1.,1.,1.] }, VertexIn { pos: [-1., 1., 1.], color: [0.5,0.5,0.5] } ];
pub const CUBE_I: [u16; 36] = [4,5,6, 4,6,7, 1,0,3, 1,3,2, 0,4,7, 0,7,3, 5,1,2, 5,2,6, 3,7,6, 3,6,2, 0,1,5, 0,5,4];

#[cfg(test)]
mod t {
    use super::*; use crate::math::*;
    fn lit_quad(to_light: [f32; 3]) -> u32 {
        let (w, h) = (32, 32);
        let mut px = vec![0u32; w * h]; let mut zb = vec![0f32; w * h];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), w, h, w) };
        let mut c = Ctx3d { zbuf: &mut zb }; c.clear_depth();
        let v = |x: f32, y: f32| LitVertex { pos: [x, y, 0.0], normal: [0., 0., 1.], color: [1., 1., 1.] };
        let q = [v(-1., -1.), v(1., -1.), v(1., 1.), v(-1., 1.)];
        let vp = Mat4::perspective(1.0, 1.0, 0.1, 50.0).mul(&Mat4::translate(0., 0., -3.));
        c.draw_mesh_lit(&mut s, &q, &[0, 1, 2, 0, 2, 3], &Mat4::I, &vp, Cull::None, &Light { to_light, ambient: 0.2 });
        px[16 * 32 + 16] & 255
    }
    #[test] fn luz_com_normais() {
        assert_eq!(lit_quad([0., 0., 1.]), 255);   // de frente: intensidade total
        assert_eq!(lit_quad([0., 0., -1.]), 51);   // de costas: só ambiente (0.2*255)
        let m = lit_quad([0.6, 0., 0.8]); assert!(m > 200 && m < 255, "{m}"); // inclinada
    }
    fn render(cull: Cull, ang: f32) -> (Vec<u32>, usize) {
        let (w, h) = (96, 96);
        let mut px = vec![0u32; w * h]; let mut zb = vec![0f32; w * h];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), w, h, w) };
        let mut c = Ctx3d { zbuf: &mut zb }; c.clear_depth();
        let m = Mat4::perspective(1.0, 1.0, 0.1, 50.0).mul(&Mat4::translate(0., 0., -5.)).mul(&Mat4::rot_y(ang)).mul(&Mat4::rot_x(0.5));
        c.draw_mesh(&mut s, &CUBE_V, &CUBE_I, &m, cull);
        let n = px.iter().filter(|&&p| p != 0).count(); (px, n)
    }
    #[test] fn indice_invalido_nao_panica() {
        let (w, h) = (16, 16); let mut px = vec![0u32; w * h]; let mut zb = vec![0f32; w * h];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), w, h, w) }; let mut c = Ctx3d { zbuf: &mut zb }; c.clear_depth();
        c.draw_mesh(&mut s, &CUBE_V, &[0, 1, 200, 1, 2, 3], &Mat4::I, Cull::None);
    }
    #[test] fn nan_nao_panica() {
        let (w, h) = (16, 16); let mut px = vec![0u32; w * h]; let mut zb = vec![0f32; w * h];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), w, h, w) }; let mut c = Ctx3d { zbuf: &mut zb }; c.clear_depth();
        let v = [VertexIn { pos: [f32::NAN, 0., 0.], color: [1.; 3] }, VertexIn { pos: [1., 0., 0.], color: [1.; 3] }, VertexIn { pos: [0., f32::INFINITY, 0.], color: [1.; 3] }];
        c.draw_mesh(&mut s, &v, &[0, 1, 2, 2, 1, 0], &Mat4::I, Cull::None);
    }
    #[test] fn math() {
        assert!((sin(PI / 2.0) - 1.0).abs() < 0.01 && (cos(0.0) - 1.0).abs() < 0.01 && (sqrt(16.0) - 4.0).abs() < 0.001);
    }
    #[test] fn cubo_aparece_no_centro() { let (px, n) = render(Cull::Back, 0.7); assert!(n > 300, "{n}"); assert_ne!(px[48 * 96 + 48], 0); assert_eq!(px[0], 0); }
    #[test] fn culling_reduz_ou_igual() { let (_, a) = render(Cull::None, 0.7); let (_, b) = render(Cull::Back, 0.7); assert!(b <= a && b > 0); }
    #[test] fn near_clip_nao_quebra() {
        let (w, h) = (32, 32); let mut px = vec![0u32; w*h]; let mut zb = vec![0f32; w*h];
        let mut s = unsafe { Surface::new(px.as_mut_ptr(), w, h, w) }; let mut c = Ctx3d { zbuf: &mut zb }; c.clear_depth();
        let m = Mat4::perspective(1.0, 1.0, 0.1, 50.0).mul(&Mat4::translate(0., 0., -0.5));
        c.draw_mesh(&mut s, &CUBE_V, &CUBE_I, &m, Cull::None); // câmera dentro do cubo: cruza o near
    }
}
