//! F3D: nucleo 3D por software em ponto fixo 16.16 (sem FPU, sem divisao por pixel).
//! Camera olha para +z (x direita, y cima). Face da frente = anti-horaria vista de fora.
//! P12: cor chapada por triangulo, sem Z-buffer (P13).

pub mod r2;
pub type Fx = i32;
pub const ONE: Fx = 1 << 16;
pub fn fx(v: i32) -> Fx { v << 16 }
pub fn mul(a: Fx, b: Fx) -> Fx { sat((a as i64 * b as i64) >> 16) }
fn sat(v: i64) -> i32 { v.clamp(i32::MIN as i64, i32::MAX as i64) as i32 }

/// Seno; o angulo e em voltas 16.16 (ONE = 360 graus). Erro < 0,001.
pub fn sin(a: Fx) -> Fx {
    let a = a & 0xFFFF;
    let (neg, a) = (a >= 0x8000, a & 0x7FFF);
    let a = if a > 0x4000 { 0x8000 - a } else { a };
    let x = (a as i64) << 2; // 0..1 = 0..90 graus
    let x2 = (x * x) >> 16;
    // polinomio impar de grau 5 para sin(x*pi/2), com f(1) = 1
    let r = ((x * (102944 - ((x2 * (42334 - ((x2 * 4926) >> 16))) >> 16))) >> 16) as i32;
    if neg { -r } else { r }
}
pub fn cos(a: Fx) -> Fx { sin(a.wrapping_add(0x4000)) }

/// Matriz 4x4 por linhas; vetores em coluna (`a.then(b)` aplica `a` e depois `b`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [[Fx; 4]; 4]);
impl Mat4 {
    pub const ID: Mat4 = Mat4([[ONE, 0, 0, 0], [0, ONE, 0, 0], [0, 0, ONE, 0], [0, 0, 0, ONE]]);
    pub fn then(&self, b: &Mat4) -> Mat4 {
        let mut m = [[0; 4]; 4];
        for i in 0..4 { for j in 0..4 { m[i][j] = sat((0..4).map(|k| b.0[i][k] as i64 * self.0[k][j] as i64).sum::<i64>() >> 16) } }
        Mat4(m)
    }
    pub fn translate(x: Fx, y: Fx, z: Fx) -> Mat4 { let mut m = Self::ID; m.0[0][3] = x; m.0[1][3] = y; m.0[2][3] = z; m }
    pub fn scale(x: Fx, y: Fx, z: Fx) -> Mat4 { let mut m = Self::ID; m.0[0][0] = x; m.0[1][1] = y; m.0[2][2] = z; m }
    fn rot(i: usize, j: usize, a: Fx) -> Mat4 { let (s, c) = (sin(a), cos(a)); let mut m = Self::ID; m.0[i][i] = c; m.0[j][j] = c; m.0[i][j] = -s; m.0[j][i] = s; m }
    pub fn rot_x(a: Fx) -> Mat4 { Self::rot(1, 2, a) }
    pub fn rot_y(a: Fx) -> Mat4 { Self::rot(2, 0, a) }
    pub fn rot_z(a: Fx) -> Mat4 { Self::rot(0, 1, a) }
    /// `focal` = cot(fov_y/2); `aspect` = largura/altura; 0 < near < far. Saida: 0 <= z <= w.
    pub fn perspective(focal: Fx, aspect: Fx, near: Fx, far: Fx) -> Mat4 {
        let q = sat(((far as i64) << 16) / (far - near).max(1) as i64);
        let mut m = Mat4([[0; 4]; 4]);
        m.0[0][0] = sat(((focal as i64) << 16) / aspect.max(1) as i64);
        m.0[1][1] = focal;
        m.0[2][2] = q; m.0[2][3] = -mul(q, near);
        m.0[3][2] = ONE;
        m
    }
    pub fn apply(&self, p: [Fx; 3]) -> [Fx; 4] {
        let r = |i: usize| sat(((0..3).map(|k| self.0[i][k] as i64 * p[k] as i64).sum::<i64>() >> 16) + self.0[i][3] as i64);
        [r(0), r(1), r(2), r(3)]
    }
}

/// Distancia (>= 0 = dentro) aos planos: near, far, esquerda, direita, baixo, cima.
fn dist(v: &[Fx; 4], plane: usize) -> i64 {
    let [x, y, z, w] = v.map(|c| c as i64);
    [z, w - z, w + x, w - x, w + y, w - y][plane]
}
/// Um triangulo cortado por 6 planos tem no maximo 9 vertices.
const MAXV: usize = 9;
fn clip(tri: [[Fx; 4]; 3]) -> ([[Fx; 4]; MAXV], usize) {
    let mut poly = [[0; 4]; MAXV];
    poly[..3].copy_from_slice(&tri);
    let mut n = 3;
    for plane in 0..6 {
        let mut out = [[0; 4]; MAXV];
        let mut m = 0;
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (da, db) = (dist(&a, plane), dist(&b, plane));
            if da >= 0 && m < MAXV { out[m] = a; m += 1; }
            if (da >= 0) != (db >= 0) && m < MAXV {
                // sempre de dentro para fora: a aresta compartilhada gera o mesmo ponto nos dois triangulos
                let (i0, o, d0, d1) = if da >= 0 { (a, b, da, db) } else { (b, a, db, da) };
                let t = (d0 << 16) / (d0 - d1);
                for k in 0..4 { out[m][k] = (i0[k] as i64 + (((o[k] as i64 - i0[k] as i64) * t) >> 16)) as i32 }
                m += 1;
            }
        }
        poly = out; n = m;
        if n < 3 { return (poly, 0) }
    }
    (poly, n)
}

/// Aresta em DDA exato: para cada linha da o primeiro x cujo centro esta a direita (ou sobre) a aresta.
struct Edge { q: i64, r: i64, dq: i64, dr: i64, den: i64 }
impl Edge {
    fn new(a: (i32, i32), b: (i32, i32), y: i64) -> Edge {
        let (dx, dy) = ((b.0 - a.0) as i64, (b.1 - a.1) as i64);
        let den = 16 * dy;
        let num = a.0 as i64 * dy + dx * (y * 16 + 8 - a.1 as i64) - 8 * dy;
        Edge { q: num.div_euclid(den), r: num.rem_euclid(den), dq: (16 * dx).div_euclid(den), dr: (16 * dx).rem_euclid(den), den }
    }
    fn next(&mut self) -> i64 {
        let x = self.q + (self.r != 0) as i64;
        self.q += self.dq; self.r += self.dr;
        if self.r >= self.den { self.r -= self.den; self.q += 1; }
        x
    }
}
/// primeira linha/coluna cujo centro >= v (28.4)
fn first(v: i32) -> i64 { (v as i64 + 7).div_euclid(16) }

/// Rasteriza um triangulo em coordenadas de tela 28.4, chamando `span(y, x0, x1)` (x1 exclusivo).
/// Regra topo-esquerda no centro do pixel: triangulos vizinhos nao repetem nem deixam buracos.
pub fn raster(mut p: [(i32, i32); 3], w: usize, h: usize, mut span: impl FnMut(usize, usize, usize)) {
    p.sort_unstable_by_key(|v| v.1);
    let [a, b, c] = p;
    let (top, mid, bot) = (first(a.1), first(b.1), first(c.1));
    for (from, to, s0, s1) in [(top, mid, a, b), (mid, bot, b, c)] {
        let (from, to) = (from.max(0), to.min(h as i64));
        if from >= to { continue }
        let (mut long, mut short) = (Edge::new(a, c, from), Edge::new(s0, s1, from));
        for y in from..to {
            let (l, s) = (long.next(), short.next());
            let (x0, x1) = (l.min(s).clamp(0, w as i64), l.max(s).clamp(0, w as i64));
            if x0 < x1 { span(y as usize, x0 as usize, x1 as usize) }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Viewport { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
/// Framebuffer XRGB8888 em memoria; `pitch` em pixels.
pub struct Target<'a> { pub px: &'a mut [u32], pub w: usize, pub h: usize, pub pitch: usize }
impl Target<'_> {
    fn ok(&self) -> bool { self.w > 0 && self.h > 0 && self.w <= 4096 && self.h <= 4096 && self.pitch >= self.w && self.pitch.checked_mul(self.h).map_or(false, |n| n <= self.px.len()) }
    pub fn clear(&mut self, c: u32) { if self.ok() { for y in 0..self.h { self.px[y * self.pitch..y * self.pitch + self.w].fill(c) } } }
}

pub struct Context { pub viewport: Viewport, pub mvp: Mat4, pub cull: bool }
impl Context {
    pub fn new(w: i32, h: i32) -> Context { Context { viewport: Viewport { x: 0, y: 0, w, h }, mvp: Mat4::ID, cull: true } }
    fn screen(&self, v: [Fx; 4]) -> (i32, i32) {
        let vp = self.viewport;
        let w = v[3].max(1) as i64;
        let m = |c: i64, size: i32| ((c + w).clamp(0, 2 * w) * size.clamp(0, 4096) as i64 * 8 / w) as i32; // 28.4
        (vp.x.clamp(-4096, 4096) * 16 + m(v[0] as i64, vp.w), vp.y.clamp(-4096, 4096) * 16 + m(-(v[1] as i64), vp.h))
    }
    /// Desenha triangulos indexados; `colors[i]` e a cor do triangulo i (repete se faltar).
    /// Indices fora do buffer sao ignorados. Devolve quantos triangulos apareceram.
    pub fn draw(&self, t: &mut Target, verts: &[[Fx; 3]], idx: &[u16], colors: &[u32]) -> usize {
        if !t.ok() || colors.is_empty() { return 0 }
        let mut drawn = 0;
        for (n, i) in idx.chunks_exact(3).enumerate() {
            let (Some(&a), Some(&b), Some(&c)) = (verts.get(i[0] as usize), verts.get(i[1] as usize), verts.get(i[2] as usize)) else { continue };
            let (poly, len) = clip([self.mvp.apply(a), self.mvp.apply(b), self.mvp.apply(c)]);
            if len < 3 { continue }
            let mut s = [(0, 0); MAXV];
            for k in 0..len { s[k] = self.screen(poly[k]) }
            // area com sinal do poligono; y da tela cresce para baixo, frente = negativa
            let area: i64 = (0..len).map(|k| { let (p, q) = (s[k], s[(k + 1) % len]); p.0 as i64 * q.1 as i64 - q.0 as i64 * p.1 as i64 }).sum();
            if area == 0 || (self.cull && area > 0) { continue }
            let color = colors[n % colors.len()];
            let mut hit = false;
            for k in 1..len - 1 {
                raster([s[0], s[k], s[k + 1]], t.w, t.h, |y, x0, x1| { hit = true; t.px[y * t.pitch + x0..y * t.pitch + x1].fill(color) });
            }
            drawn += hit as usize;
        }
        drawn
    }
}

/// Cubo de lado 2 centrado na origem (12 triangulos, faces para fora).
pub const CUBE_V: [[Fx; 3]; 8] = [[-ONE, -ONE, -ONE], [ONE, -ONE, -ONE], [ONE, ONE, -ONE], [-ONE, ONE, -ONE], [-ONE, -ONE, ONE], [ONE, -ONE, ONE], [ONE, ONE, ONE], [-ONE, ONE, ONE]];
pub const CUBE_I: [u16; 36] = [0,1,2, 0,2,3, 5,4,7, 5,7,6, 1,5,6, 1,6,2, 4,0,3, 4,3,7, 3,2,6, 3,6,7, 4,5,1, 4,1,0];
pub const CUBE_C: [u32; 12] = [0xE05050, 0xE05050, 0x50E050, 0x50E050, 0x5080E0, 0x5080E0, 0xE0E050, 0xE0E050, 0xE050E0, 0xE050E0, 0x50E0E0, 0x50E0E0];

#[cfg(test)]
mod t {
    use super::*;
    use std::{vec, vec::Vec};
    fn rnd(s: &mut u64, n: u64) -> i32 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n) as i32 }

    #[test] fn seno() {
        for i in -2000..2000i32 {
            let a = i * 97;
            let want = (a as f64 / 65536.0 * core::f64::consts::TAU).sin();
            assert!((sin(a) as f64 / 65536.0 - want).abs() < 0.001, "{a}");
        }
    }
    #[test] fn leque_cobre_cada_pixel_uma_vez() {
        let mut s = 0x1234_5678u64;
        for _ in 0..500 {
            const N: usize = 32;
            let e = N as i32 * 16;
            let c = (16 + rnd(&mut s, e as u64 - 32), 16 + rnd(&mut s, e as u64 - 32));
            let m = rnd(&mut s, e as u64);
            let ring = [(0, 0), (m, 0), (e, 0), (e, m), (e, e), (m, e), (0, e), (0, m)];
            let mut hits = vec![0u8; N * N];
            for k in 0..ring.len() { raster([c, ring[k], ring[(k + 1) % ring.len()]], N, N, |y, a, b| for x in a..b { hits[y * N + x] += 1 }) }
            assert!(hits.iter().all(|&h| h == 1), "centro {c:?} meio {m}");
        }
    }
    #[test] fn igual_a_funcao_de_aresta() {
        let mut s = 0xABCDu64;
        for _ in 0..3000 {
            const N: i64 = 24;
            let p: Vec<(i32, i32)> = (0..3).map(|_| (rnd(&mut s, 500) - 60, rnd(&mut s, 500) - 60)).collect();
            let mut got = [false; (N * N) as usize];
            raster([p[0], p[1], p[2]], N as usize, N as usize, |y, a, b| for x in a..b { got[y * N as usize + x] = true });
            let v: Vec<(i64, i64)> = p.iter().map(|&(x, y)| (x as i64, y as i64)).collect();
            let area = (v[1].0 - v[0].0) * (v[2].1 - v[0].1) - (v[1].1 - v[0].1) * (v[2].0 - v[0].0);
            for y in 0..N { for x in 0..N {
                let (cx, cy) = (x * 16 + 8, y * 16 + 8);
                let inside = area != 0 && (0..3).all(|k| {
                    let (mut a, mut b) = (v[k], v[(k + 1) % 3]);
                    if area < 0 { core::mem::swap(&mut a, &mut b) }
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let f = dx * (cy - a.1) - dy * (cx - a.0);
                    f > 0 || (f == 0 && (dy < 0 || (dy == 0 && dx > 0)))
                });
                assert_eq!(got[(y * N + x) as usize], inside, "{p:?} pixel {x},{y}");
            }}
        }
    }
    fn scene(z: i32, ry: Fx, cull: bool) -> (usize, Vec<u32>) {
        let mut px = vec![0u32; 64 * 48];
        let mut c = Context::new(64, 48);
        c.cull = cull;
        c.mvp = Mat4::rot_y(ry).then(&Mat4::translate(0, 0, fx(z))).then(&Mat4::perspective(fx(2), fx(4) / 3, ONE / 2, fx(100)));
        let n = c.draw(&mut Target { px: &mut px, w: 64, h: 48, pitch: 64 }, &CUBE_V, &CUBE_I, &CUBE_C);
        (n, px)
    }
    #[test] fn cubo_de_frente_e_culling() {
        let (n, px) = scene(5, 0, true);
        assert_eq!(n, 2); // so a face da frente
        assert_eq!(px[24 * 64 + 32], CUBE_C[0]);
        assert_eq!(px[0], 0);
        assert_eq!(scene(5, ONE / 8, true).0, 4); // duas faces
    }
    #[test] fn corte_nao_quebra() {
        assert_eq!(scene(-10, 0, false).0, 0); // atras da camera
        for z in -3..6 { for a in 0..16 { scene(z, a * ONE / 16, false); } }
        let (n, px) = scene(1, ONE / 16, false); // atravessa o near e as bordas
        assert!(n > 0 && px.iter().any(|&p| p != 0));
    }
    #[test] fn entradas_invalidas() {
        let mut px = vec![0u32; 10];
        let c = Context::new(64, 48);
        assert_eq!(c.draw(&mut Target { px: &mut px, w: 64, h: 48, pitch: 64 }, &CUBE_V, &CUBE_I, &CUBE_C), 0);
        assert_eq!(c.draw(&mut Target { px: &mut px, w: 5, h: 2, pitch: 5 }, &CUBE_V, &[0, 1, 99], &CUBE_C), 0);
    }
}
