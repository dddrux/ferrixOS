//! F3D-2 (P13): textura com perspectiva (spans de 16 px), mipmaps, Z de 16 bits, Gouraud, fog,
//! culling por objeto e render em blocos. Inteiros apenas. A saida e identica bit a bit para
//! qualquer tamanho de bloco e com a ocultacao ligada ou desligada (ha testes).
use super::{dist, raster, Fx, Mat4, Target, ONE};
use alloc::{vec, vec::Vec};

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Vertex { pub p: [Fx; 3], /** 16.16, ONE = uma textura inteira, |uv| <= 64 */ pub uv: [Fx; 2], pub rgb: [u8; 3] }

/// Luz direcional + ambiente, por vertice. `n` e `l` unitarios em 16.16, `amb` em 0..=256.
pub fn light(rgb: [u8; 3], n: [Fx; 3], l: [Fx; 3], amb: i32) -> [u8; 3] {
    let d = ((0..3).map(|k| n[k] as i64 * l[k] as i64).sum::<i64>() >> 16).clamp(0, ONE as i64) as i32;
    let amb = amb.clamp(0, 256);
    let k = amb + (((256 - amb) * d) >> 16);
    rgb.map(|c| ((c as i32 * k) >> 8) as u8)
}

/// Textura XRGB com cadeia de mipmaps (lados potencia de 2, ate 1024). Repete nas bordas.
pub struct Texture { levels: Vec<(Vec<u32>, u32, u32)> }
impl Texture {
    pub fn new(w: usize, h: usize, px: &[u32]) -> Option<Texture> {
        if !w.is_power_of_two() || !h.is_power_of_two() || w > 1024 || h > 1024 || px.len() != w * h { return None }
        let mut levels = vec![(px.to_vec(), w.trailing_zeros(), h.trailing_zeros())];
        loop {
            let (s, lw, lh) = levels.last().unwrap();
            let (lw, lh) = (*lw, *lh);
            if lw == 0 && lh == 0 { break }
            let (nw, nh) = (lw.saturating_sub(1), lh.saturating_sub(1));
            let (fx, fy) = ((lw > 0) as usize, (lh > 0) as usize);
            let mut d = Vec::with_capacity(1 << (nw + nh));
            for y in 0..1usize << nh { for x in 0..1usize << nw {
                let at = |i: usize, j: usize| s[(((y << fy) + j * fy) << lw) + (x << fx) + i * fx];
                let q = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                let ch = |sh: u32| ((q.iter().map(|c| c >> sh & 255).sum::<u32>() + 2) / 4) << sh;
                d.push(ch(16) | ch(8) | ch(0));
            }}
            levels.push((d, nw, nh));
        }
        Some(Texture { levels })
    }
    pub fn levels(&self) -> usize { self.levels.len() }
    pub fn len(&self) -> usize { self.levels[0].0.len() }
    /// Troca os texels sem alocar (textura de video) e refaz os mipmaps. `px` com o tamanho original.
    pub fn update(&mut self, px: &[u32]) -> bool {
        if px.len() != self.levels[0].0.len() { return false }
        self.levels[0].0.copy_from_slice(px);
        for n in 1..self.levels.len() {
            let (a, b) = self.levels.split_at_mut(n);
            let (s, lw, lh) = &a[n - 1];
            let (d, nw, nh) = &mut b[0];
            let (fx, fy) = ((*lw > 0) as usize, (*lh > 0) as usize);
            for y in 0..1usize << *nh { for x in 0..1usize << *nw {
                let at = |i: usize, j: usize| s[(((y << fy) + j * fy) << *lw) + (x << fx) + i * fx];
                let q = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                let ch = |sh: u32| ((q.iter().map(|c| c >> sh & 255).sum::<u32>() + 2) / 4) << sh;
                d[(y << *nw) + x] = ch(16) | ch(8) | ch(0);
            }}
        }
        true
    }
}

#[derive(Clone, Copy)]
pub struct Fog { pub color: u32, pub start: Fx, pub end: Fx }
pub struct Object<'a> { pub mvp: Mat4, pub verts: &'a [Vertex], pub idx: &'a [u16], pub tex: Option<&'a Texture> }
/// Copia um bloco pronto para o destino: (dst, pitch_dst, src, pitch_src, largura, altura).
pub type CopyFn = fn(&mut [u32], usize, &[u32], usize, usize, usize);
pub fn copy_scalar(d: &mut [u32], dp: usize, s: &[u32], sp: usize, w: usize, h: usize) {
    for y in 0..h { d[y * dp..y * dp + w].copy_from_slice(&s[y * sp..y * sp + w]) }
}
pub struct Opts { pub clear: u32, pub fog: Option<Fog>, pub cull: bool, pub occlusion: bool, pub tile: usize, pub copy: CopyFn, /** desenha por cima do que ja esta no destino (ignora `clear`) */ pub load: bool }
impl Default for Opts {
    fn default() -> Opts { Opts { clear: 0, fog: None, cull: true, occlusion: true, tile: 64, copy: copy_scalar, load: false } }
}
#[derive(Default, Debug)]
pub struct Stats { pub triangles: usize, pub objects_culled: usize, /** pares triangulo x bloco pulados */ pub occluded: usize }

// atributos interpolados na tela
const Z: usize = 0; const Q: usize = 1; const U: usize = 2; const V: usize = 3;
const R: usize = 4; const F: usize = 7; const NA: usize = 8;
const FR: u32 = 8; // bits fracionarios dos gradientes

struct Tri<'a> { p: [(i32, i32); 3], a0: [i64; NA], gx: [i64; NA], gy: [i64; NA], lo: [i64; NA], hi: [i64; NA], tex: Option<&'a Texture>, obj: u32 }
impl Tri<'_> {
    #[inline(always)]
    fn at(&self, k: usize, x: i64, y: i64) -> i64 {
        let dx = self.gx[k].saturating_mul(x * 16 + 8 - self.p[0].0 as i64) >> 4;
        let dy = self.gy[k].saturating_mul(y * 16 + 8 - self.p[0].1 as i64) >> 4;
        (self.a0[k] << FR).saturating_add(dx).saturating_add(dy)
    }
    #[inline(always)]
    fn get(&self, k: usize, acc: i64) -> i64 { (acc >> FR).clamp(self.lo[k], self.hi[k]) }
    /// (u, v) com correcao de perspectiva no pixel (x, y); unica divisao, feita a cada 16 px.
    fn uv(&self, x: i64, y: i64) -> (i64, i64) {
        let q = self.get(Q, self.at(Q, x, y)).max(1);
        let f = |k: usize| ((self.at(k, x, y) >> FR) << 8) / q;
        (f(U), f(V))
    }
}

/// Vertice em espaco de recorte: x y z w (16.16, 0 <= z <= w dentro), u v (16.16), r g b (0..=255).
pub type CV = [i32; 9]; // x y z w u v r g b
const MAXV: usize = 9;
fn clip(tri: [CV; 3]) -> ([CV; MAXV], usize) {
    let mut poly = [[0; 9]; MAXV];
    poly[..3].copy_from_slice(&tri);
    let mut n = 3;
    for plane in 0..6 {
        let mut out = [[0; 9]; MAXV];
        let mut m = 0;
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let d = |v: &CV| dist(&[v[0], v[1], v[2], v[3]], plane);
            let (da, db) = (d(&a), d(&b));
            if da >= 0 && m < MAXV { out[m] = a; m += 1; }
            if (da >= 0) != (db >= 0) && m < MAXV {
                let (i0, o, d0, d1) = if da >= 0 { (a, b, da, db) } else { (b, a, db, da) };
                let t = (d0 << 16) / (d0 - d1);
                for k in 0..9 { out[m][k] = (i0[k] as i64 + (((o[k] as i64 - i0[k] as i64) * t) >> 16)) as i32 }
                m += 1;
            }
        }
        poly = out; n = m;
        if n < 3 { return (poly, 0) }
    }
    (poly, n)
}

fn outside(o: &Object) -> (bool, i32) {
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for v in o.verts { for k in 0..3 { lo[k] = lo[k].min(v.p[k]); hi[k] = hi[k].max(v.p[k]) } }
    if o.verts.is_empty() { return (true, 0) }
    let c: [[Fx; 4]; 8] = core::array::from_fn(|i| o.mvp.apply(core::array::from_fn(|k| if i >> k & 1 != 0 { hi[k] } else { lo[k] })));
    ((0..6).any(|p| c.iter().all(|v| dist(v, p) < 0)), c.iter().map(|v| v[3]).min().unwrap())
}

fn setup<'a>(v: [&CV; 3], w: usize, h: usize, fog: Option<Fog>, tex: Option<&'a Texture>, obj: u32) -> Option<Tri<'a>> {
    let wmin = v.iter().map(|c| c[3].max(1) as i64).min().unwrap();
    let mut p = [(0, 0); 3];
    let mut a = [[0i64; NA]; 3];
    for i in 0..3 {
        let c = v[i];
        let cw = c[3].max(1) as i64;
        let m = |x: i64, size: usize| ((x + cw).clamp(0, 2 * cw) * size as i64 * 8 / cw) as i32;
        p[i] = (m(c[0] as i64, w), m(-(c[1] as i64), h));
        let q = ((wmin << 20) / cw).max(1);
        let (tw, th) = tex.map_or((0, 0), |t| (t.levels[0].1, t.levels[0].2));
        let fogk = fog.map_or(0, |f| ((cw - f.start as i64).clamp(0, (f.end - f.start).max(1) as i64) * 256) / (f.end - f.start).max(1) as i64);
        a[i] = [(c[2] as i64).clamp(0, cw) * 65534 * 16 / cw, q,
            (((c[4] as i64) << tw) * q) >> 8, (((c[5] as i64) << th) * q) >> 8,
            (c[6] as i64) << 8, (c[7] as i64) << 8, (c[8] as i64) << 8, fogk << 8];
    }
    let (x1, y1) = ((p[1].0 - p[0].0) as i64, (p[1].1 - p[0].1) as i64);
    let (x2, y2) = ((p[2].0 - p[0].0) as i64, (p[2].1 - p[0].1) as i64);
    let det = x1 * y2 - x2 * y1;
    if det == 0 { return None }
    let mut t = Tri { p, a0: a[0], gx: [0; NA], gy: [0; NA], lo: a[0], hi: a[0], tex, obj };
    for k in 0..NA {
        let (d1, d2) = (a[1][k] - a[0][k], a[2][k] - a[0][k]);
        t.gx[k] = ((d1 * y2 - d2 * y1) << (4 + FR)) / det;
        t.gy[k] = ((d2 * x1 - d1 * x2) << (4 + FR)) / det;
        t.lo[k] = a[0][k].min(a[1][k]).min(a[2][k]);
        t.hi[k] = a[0][k].max(a[1][k]).max(a[2][k]);
    }
    Some(t)
}

#[inline(always)]
fn span<const TEX: bool, const FOG: bool>(t: &Tri, fogc: u32, x0: usize, x1: usize, y: usize, px: &mut [u32], zb: &mut [u16], covered: &mut usize) {
    let (gx0, gy) = (x0 as i64, y as i64);
    let mut acc: [i64; NA] = core::array::from_fn(|k| t.at(k, gx0, gy));
    let mut i = 0;
    let mut x = gx0;
    while x < x1 as i64 {
        // segmentos presos a grade global de 16 px: o resultado nao depende do bloco
        let base = x & !15;
        let end = (base + 16).min(x1 as i64);
        let (mut u, mut v, mut du, mut dv) = (0i64, 0i64, 0i64, 0i64);
        let mut lv: (&[u32], u32, u32, u32) = (&[], 0, 0, 0);
        if TEX {
            let (a, b) = (t.uv(base, gy), t.uv(base + 16, gy));
            (du, dv) = ((b.0 - a.0) >> 4, (b.1 - a.1) >> 4);
            (u, v) = (a.0 + du * (x - base), a.1 + dv * (x - base));
            let c = t.uv(base, gy + 1);
            let rho = du.abs().max(dv.abs()).max((c.0 - a.0).abs()).max((c.1 - a.1).abs()) >> 16;
            let tex = t.tex.unwrap();
            let l = ((64 - (rho as u64).leading_zeros()) as usize).saturating_sub(1).min(tex.levels.len() - 1);
            let (d, lw, lh) = &tex.levels[l];
            lv = (d, *lw, *lh, l as u32);
        }
        for _ in x..end {
            let z = (t.get(Z, acc[Z]) >> 4) as u16;
            if z < zb[i] {
                *covered += (zb[i] == u16::MAX) as usize;
                zb[i] = z;
                let mut c = [t.get(R, acc[R]) as u32 >> 8, t.get(R + 1, acc[R + 1]) as u32 >> 8, t.get(R + 2, acc[R + 2]) as u32 >> 8];
                if TEX {
                    let (d, lw, lh, l) = lv;
                    let tx = (u >> (16 + l)) as usize & ((1 << lw) - 1);
                    let ty = (v >> (16 + l)) as usize & ((1 << lh) - 1);
                    let s = d[(ty << lw) + tx];
                    c = [((s >> 16 & 255) * (c[0] + 1)) >> 8, ((s >> 8 & 255) * (c[1] + 1)) >> 8, ((s & 255) * (c[2] + 1)) >> 8];
                }
                let mut o = c[0] << 16 | c[1] << 8 | c[2];
                if FOG {
                    let f = t.get(F, acc[F]) as u32 >> 8;
                    let rb = ((o & 0xFF00FF) * (256 - f) + (fogc & 0xFF00FF) * f) >> 8 & 0xFF00FF;
                    let g = ((o & 0xFF00) * (256 - f) + (fogc & 0xFF00) * f) >> 8 & 0xFF00;
                    o = rb | g;
                }
                px[i] = o;
            }
            i += 1;
            for k in [Z, R, R + 1, R + 2] { acc[k] = acc[k].wrapping_add(t.gx[k]) }
            if FOG { acc[F] = acc[F].wrapping_add(t.gx[F]) }
            if TEX { u += du; v += dv }
        }
        x = end;
    }
}

/// Triangulos da cena, ja distribuidos pelos blocos. `render` usa isto; o backend do TinyGL tambem (vertices ja em espaco de recorte).
pub struct Frame<'a> { tris: Vec<Tri<'a>>, bins: Vec<Vec<u32>>, nx: usize, ny: usize, w: usize, h: usize }
impl<'a> Frame<'a> {
    pub fn new(t: &Target, o: &Opts) -> Frame<'a> {
        let ts = o.tile.max(1);
        let (nx, ny) = ((t.w + ts - 1) / ts, (t.h + ts - 1) / ts);
        Frame { tris: Vec::new(), bins: vec![Vec::new(); nx * ny], nx, ny, w: t.w, h: t.h }
    }
    pub fn add(&mut self, o: &Opts, v: [CV; 3], tex: Option<&'a Texture>, obj: u32) {
        let (poly, len) = clip(v);
        for k in 1..len.saturating_sub(1) {
            let Some(tri) = setup([&poly[0], &poly[k], &poly[k + 1]], self.w, self.h, o.fog, tex, obj) else { continue };
            let p = tri.p;
            let area = (p[1].0 - p[0].0) as i64 * (p[2].1 - p[0].1) as i64 - (p[2].0 - p[0].0) as i64 * (p[1].1 - p[0].1) as i64;
            if o.cull && area > 0 { continue }
            let (ts, nx, ny) = (o.tile, self.nx, self.ny);
            let range = |a: i32, b: i32, c: i32, max: usize| ((a.min(b).min(c) / 16) as usize / ts, ((a.max(b).max(c) / 16) as usize / ts).min(max - 1));
            let ((bx0, bx1), (by0, by1)) = (range(p[0].0, p[1].0, p[2].0, nx), range(p[0].1, p[1].1, p[2].1, ny));
            for by in by0..=by1 { for bx in bx0..=bx1 { self.bins[by * nx + bx].push(self.tris.len() as u32) } }
            self.tris.push(tri);
        }
    }
    pub fn finish(self, t: &mut Target, o: &Opts) -> Stats {
        let mut st = Stats { triangles: self.tris.len(), ..Stats::default() };
        let (ts, nx, ny, tris, bins) = (o.tile, self.nx, self.ny, self.tris, self.bins);
        let mut px = vec![0u32; ts * ts];
        let mut zb = vec![0u16; ts * ts];
        let fogc = o.fog.map_or(0, |f| f.color);
        for by in 0..ny { for bx in 0..nx {
            let (ox, oy) = (bx * ts, by * ts);
            let (w, h) = (ts.min(t.w - ox), ts.min(t.h - oy));
            if o.load { for y in 0..h { let s = (oy + y) * t.pitch + ox; px[y * ts..y * ts + w].copy_from_slice(&t.px[s..s + w]) } } else { px.fill(o.clear) }
            zb.fill(u16::MAX);
            let (mut covered, mut obj, mut zmax) = (0, u32::MAX, u16::MAX);
            for &id in &bins[by * nx + bx] {
                let tri = &tris[id as usize];
                if tri.obj != obj {
                    obj = tri.obj;
                    if o.occlusion && covered == w * h { zmax = (0..h).map(|y| *zb[y * ts..y * ts + w].iter().max().unwrap()).max().unwrap() }
                }
                if (tri.lo[Z] >> 4) as u16 >= zmax { st.occluded += 1; continue }
                let local = tri.p.map(|(x, y)| (x - ox as i32 * 16, y - oy as i32 * 16));
                raster(local, w, h, |y, x0, x1| {
                    let r = y * ts + x0..y * ts + x1;
                    let (p, z) = (&mut px[r.clone()], &mut zb[r]);
                    let (a, b, gy) = (x0 + ox, x1 + ox, y + oy);
                    match (tri.tex.is_some(), o.fog.is_some()) {
                        (false, false) => span::<false, false>(tri, fogc, a, b, gy, p, z, &mut covered),
                        (false, true) => span::<false, true>(tri, fogc, a, b, gy, p, z, &mut covered),
                        (true, false) => span::<true, false>(tri, fogc, a, b, gy, p, z, &mut covered),
                        (true, true) => span::<true, true>(tri, fogc, a, b, gy, p, z, &mut covered),
                    }
                });
            }
            (o.copy)(&mut t.px[oy * t.pitch + ox..], t.pitch, &px, ts, w, h);
        }}
        st
    }
}

pub fn render(t: &mut Target, objs: &[Object], o: &Opts) -> Stats {
    if !t.ok() || o.tile == 0 || o.tile > 256 { return Stats::default() }
    let mut culled = 0;
    let mut order: Vec<(i32, usize)> = Vec::new();
    for (n, ob) in objs.iter().enumerate() {
        let (out, near) = outside(ob);
        if out { culled += 1 } else { order.push((near, n)) }
    }
    order.sort_unstable(); // de perto para longe
    let mut fr = Frame::new(t, o);
    for (rank, &(_, n)) in order.iter().enumerate() {
        let ob = &objs[n];
        for ix in ob.idx.chunks_exact(3) {
            let get = |j: usize| ob.verts.get(ix[j] as usize).map(|v| {
                let c = ob.mvp.apply(v.p);
                [c[0], c[1], c[2], c[3], v.uv[0], v.uv[1], v.rgb[0] as i32, v.rgb[1] as i32, v.rgb[2] as i32]
            });
            let (Some(a), Some(b), Some(c)) = (get(0), get(1), get(2)) else { continue };
            fr.add(o, [a, b, c], ob.tex, rank as u32);
        }
    }
    let mut st = fr.finish(t, o);
    st.objects_culled = culled;
    st
}

/// Desenha triangulos ja em espaco de recorte (sem objetos nem ordenacao): usado pelo backend do TinyGL.
pub fn render_tris<'a>(t: &mut Target, tris: &[([CV; 3], Option<&'a Texture>)], o: &Opts) -> Stats {
    if !t.ok() || o.tile == 0 || o.tile > 256 { return Stats::default() }
    let mut fr = Frame::new(t, o);
    for (v, tex) in tris { fr.add(o, *v, *tex, 0) }
    fr.finish(t, o)
}

/// Benchmark comum ao PC e ao kernel. `now` devolve microssegundos.
pub mod bench {
    use super::*;
    use alloc::{format, string::String};
    fn vt(x: Fx, y: Fx, z: Fx, u: Fx, v: Fx, rgb: [u8; 3]) -> Vertex { Vertex { p: [x, y, z], uv: [u, v], rgb } }
    fn time(now: &dyn Fn() -> u64, mut f: impl FnMut()) -> (u64, u64) {
        let t0 = now();
        let mut n = 0;
        loop { f(); n += 1; let dt = now() - t0; if dt >= 1_500_000 { return (n, dt) } }
    }
    pub fn run(w: usize, h: usize, copy: CopyFn, now: &dyn Fn() -> u64) -> String {
        let mut buf = vec![0u32; w * h];
        let texels: Vec<u32> = (0..256 * 256).map(|i| if (i ^ i >> 8) & 32 != 0 { 0xE0C080 } else { 0x405080 }).collect();
        let tex = Texture::new(256, 256, &texels).unwrap();
        let proj = Mat4::perspective(ONE, ONE, ONE / 2, 64 * ONE);
        // preenchimento: um quad inclinado cobrindo a tela
        let e = ONE * 399 / 100;
        let quad = [vt(-2 * ONE, -2 * ONE, 2 * ONE, 0, 0, [255; 3]), vt(2 * ONE, -2 * ONE, 2 * ONE, 4 * ONE, 0, [255, 128, 128]),
            vt(e, e, 4 * ONE, 4 * ONE, 4 * ONE, [128, 255, 128]), vt(-e, e, 4 * ONE, 0, 4 * ONE, [128, 128, 255])];
        let qi = [0u16, 2, 1, 0, 3, 2];
        let fog = Some(Fog { color: 0x8090A0, start: 2 * ONE, end: 8 * ONE });
        let mut out = format!("f3dbench {}x{}, blocos de 64\n", w, h);
        for (name, t, f) in [("gouraud+z        ", None, None), ("textura+mip+z    ", Some(&tex), None), ("textura+mip+z+fog", Some(&tex), fog)] {
            let objs = [Object { mvp: proj, verts: &quad, idx: &qi, tex: t }];
            let o = Opts { fog: f, cull: false, copy, ..Opts::default() };
            let (n, us) = time(now, || { render(&mut Target { px: &mut buf, w, h, pitch: w }, &objs, &o); });
            let pps = n * (w * h) as u64 * 1000 / us;
            out += &format!("  {}  {:>6}.{:02} Mpx/s  {:>4} fps\n", name, pps / 1000, pps % 1000 / 10, n * 1_000_000 / us);
        }
        // triangulos: grade 40x40 = 3200 triangulos pequenos
        const G: i32 = 40;
        let mut v = Vec::new(); let mut ix = Vec::new();
        for y in 0..=G { for x in 0..=G { v.push(vt((x - G / 2) * ONE / 24, (y - G / 2) * ONE / 24, ONE, 0, 0, [(x * 6) as u8, (y * 6) as u8, 200])) } }
        for y in 0..G { for x in 0..G { let a = (y * (G + 1) + x) as u16; let b = a + G as u16 + 1; ix.extend_from_slice(&[a, b + 1, a + 1, a, b, b + 1]) } }
        let objs = [Object { mvp: proj, verts: &v, idx: &ix, tex: None }];
        let o = Opts { cull: false, copy, ..Opts::default() };
        let mut tris = 0;
        let (n, us) = time(now, || { tris = render(&mut Target { px: &mut buf, w, h, pitch: w }, &objs, &o).triangles as u64; });
        out += &format!("  triangulos         {:>7} tri/s  ({} por quadro)\n", n * tris * 1_000_000 / us, tris);
        out
    }
}

#[cfg(test)]
mod t {
    use super::*;
    use super::super::{fx, CUBE_I, CUBE_V};
    fn v(p: [Fx; 3], uv: [Fx; 2], rgb: [u8; 3]) -> Vertex { Vertex { p, uv, rgb } }
    fn draw(objs: &[Object], o: &Opts, w: usize, h: usize) -> (Vec<u32>, Stats) {
        let mut px = vec![0xDEADu32; w * h];
        let s = render(&mut Target { px: &mut px, w, h, pitch: w }, objs, o);
        (px, s)
    }
    fn quad(z: Fx, s: Fx, rgb: [u8; 3]) -> [Vertex; 4] {
        [v([-s, -s, z], [0, 0], rgb), v([s, -s, z], [ONE, 0], rgb), v([s, s, z], [ONE, ONE], rgb), v([-s, s, z], [0, ONE], rgb)]
    }
    const QI: [u16; 6] = [0, 2, 1, 0, 3, 2];
    fn proj() -> Mat4 { Mat4::perspective(ONE, ONE, ONE / 2, fx(64)) }
    fn obj<'a>(verts: &'a [Vertex]) -> Object<'a> { Object { mvp: proj(), verts, idx: &QI, tex: None } }

    #[test] fn z_independe_da_ordem() {
        let (a, b) = (quad(fx(3), fx(2), [255, 0, 0]), quad(fx(6), fx(5), [0, 255, 0]));
        let o = Opts { cull: false, ..Opts::default() };
        let x = draw(&[obj(&a), obj(&b)], &o, 96, 96).0;
        assert_eq!(x, draw(&[obj(&b), obj(&a)], &o, 96, 96).0);
        assert_eq!(x[48 * 96 + 48], 0xFF0000);
        assert_eq!(x[48 * 96 + 10], 0x00FF00);
    }
    #[test] fn blocos_nao_mudam_a_imagem() {
        let tx: Vec<u32> = (0..64 * 64).map(|i: u32| i.wrapping_mul(2654435761u32) & 0xFFFFFF).collect();
        let tex = Texture::new(64, 64, &tx).unwrap();
        let vs: Vec<Vertex> = CUBE_V.iter().enumerate().map(|(i, &p)| v(p, [(i as i32 & 1) * ONE, (i as i32 >> 1 & 1) * ONE], [255, 20 * i as u8 + 90, 200])).collect();
        for a in 0..8 {
            let mvp = Mat4::rot_y(a * 5000).then(&Mat4::rot_x(a * 3100)).then(&Mat4::translate(0, 0, fx(3))).then(&proj());
            let ob = [Object { mvp, verts: &vs, idx: &CUBE_I, tex: Some(&tex) }];
            let f = Some(Fog { color: 0x334455, start: fx(2), end: fx(5) });
            let big = draw(&ob, &Opts { tile: 256, fog: f, ..Opts::default() }, 203, 151).0;
            for tile in [16, 37, 64] { assert!(big == draw(&ob, &Opts { tile, fog: f, ..Opts::default() }, 203, 151).0, "bloco {tile}, angulo {a}") }
        }
    }
    #[test] fn ocultacao_pula_sem_mudar_a_imagem() {
        let (a, b) = (quad(fx(2), fx(3), [255, 0, 0]), quad(fx(20), fx(10), [0, 255, 0]));
        let objs = [obj(&b), obj(&a)];
        let on = draw(&objs, &Opts { cull: false, ..Opts::default() }, 128, 128);
        let off = draw(&objs, &Opts { cull: false, occlusion: false, ..Opts::default() }, 128, 128);
        assert!(on.1.occluded > 0 && off.1.occluded == 0);
        assert!(on.0 == off.0);
    }
    #[test] fn objeto_fora_do_campo() {
        let a = quad(fx(-5), ONE, [255; 3]);
        assert_eq!(draw(&[obj(&a)], &Opts::default(), 64, 64).1.objects_culled, 1);
    }
    #[test] fn perspectiva_bate_com_float() {
        // plano de z=1 (esquerda) a z=8 (direita); u vai de 0 a 1
        let vs = [v([-ONE, -ONE, ONE], [0, 0], [255; 3]), v([fx(8), -fx(8), fx(8)], [ONE, 0], [255; 3]),
            v([fx(8), fx(8), fx(8)], [ONE, ONE], [255; 3]), v([-ONE, fx(1), ONE], [0, ONE], [255; 3])];
        let tx: Vec<u32> = (0..256).map(|i| (i as u32) << 16).collect();
        let mut tex = Texture::new(256, 1, &tx).unwrap();
        tex.levels.truncate(1);
        let ob = [Object { mvp: proj(), verts: &vs, idx: &QI, tex: Some(&tex) }];
        let px = draw(&ob, &Opts { cull: false, ..Opts::default() }, 512, 512).0;
        for x in 8..500 {
            let sx = (x as f64 + 0.5) / 256.0 - 1.0;
            let s = (sx + 1.0) / (9.0 - 7.0 * sx); // x = -1+9s, z = 1+7s
            let got = (px[256 * 512 + x] >> 16) as f64;
            assert!((got - s * 256.0).abs() < 6.0, "x={x} got={got} want={}", s * 256.0);
        }
    }
    #[test] fn gouraud_e_fog() {
        let mut a = quad(fx(2), fx(3), [0; 3]);
        a[1].rgb = [255; 3]; a[2].rgb = [255; 3];
        let px = draw(&[obj(&a)], &Opts { cull: false, ..Opts::default() }, 128, 128).0;
        let r = |x: usize| px[64 * 128 + x] >> 16;
        assert!(r(5) < r(64) && r(64) < r(122));
        let f = Some(Fog { color: 0x123456, start: ONE / 2, end: ONE });
        assert_eq!(draw(&[obj(&a)], &Opts { cull: false, fog: f, ..Opts::default() }, 128, 128).0[64 * 128 + 64], 0x123456);
    }
    #[test] fn mipmaps_fazem_media() {
        let t = Texture::new(4, 2, &[0, 0x40, 0, 0x40, 0x40, 0x80, 0x40, 0x80]).unwrap();
        assert_eq!(t.levels(), 3);
        assert_eq!(t.levels[1].0, [0x40, 0x40]);
        assert!(Texture::new(3, 2, &[0; 6]).is_none());
    }
    #[test] fn luz() {
        let n = [0, 0, ONE];
        assert_eq!(light([200; 3], n, n, 64), [200; 3]);
        assert_eq!(light([200; 3], n, [0, 0, -ONE], 64), [50; 3]);
    }

    #[test]
    fn update_render_tris_e_load() {
        let a: Vec<u32> = (0..32).map(|i| i * 0x050301).collect();
        let b: Vec<u32> = (0..32).map(|i| 0x7f7f7f ^ (i * 0x070503)).collect();
        let mut t = Texture::new(8, 4, &a).unwrap();
        t.update(&b);
        assert!(t.levels == Texture::new(8, 4, &b).unwrap().levels);
        assert!(!t.update(&b[1..]));
        // triangulo de tela inteira em espaco de recorte, sobre fundo ja desenhado
        let w = 1 << 16;
        let v = |x: i32, y: i32| [x * w, y * w, w / 2, w, 0, 0, 255, 0, 0];
        let tri = ([v(-3, 3), v(-3, -3), v(3, 0)], None);
        let mut px = vec![0x00ff00u32; 64 * 64];
        let o = Opts { cull: false, load: true, ..Opts::default() };
        let st = render_tris(&mut Target { px: &mut px, w: 64, h: 64, pitch: 64 }, &[tri], &o);
        assert!(st.triangles >= 1);
        assert_eq!(px[32 * 64 + 32], 0xff0000);
        let mut px = vec![0x00ff00u32; 64 * 64];
        render_tris(&mut Target { px: &mut px, w: 64, h: 64, pitch: 64 }, &[], &o);
        assert!(px.iter().all(|&c| c == 0x00ff00)); // load sem triangulos preserva o fundo
    }
}
