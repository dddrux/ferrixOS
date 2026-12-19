//! Decodificador de imagens sem alloc (logica pura, testada no PC): PPM/PGM (P6/P5), BMP 24/32 bits e JPEG baseline (Huffman, 1 ou 3 componentes,
//! subamostragem ate 2x2). Saida em pixels 0x00RRGGBB, linha a linha. PNG e JPEG progressivo ainda nao.
pub const MAXPIX: usize = 8_000_000;
/// Limite so do cabecalho JPEG (a decodificacao reduzida aceita fotos maiores que MAXPIX; quem chama confere o tamanho de saida).
pub const MAXJPEG: usize = 120_000_000;
fn le16(d: &[u8], o: usize) -> usize { d.get(o).map_or(0, |&a| a as usize) | (d.get(o + 1).map_or(0, |&a| a as usize) << 8) }
fn le32(d: &[u8], o: usize) -> u32 { le16(d, o) as u32 | (le16(d, o + 2) as u32) << 16 }
fn be16(d: &[u8], o: usize) -> usize { (d.get(o).map_or(0, |&a| a as usize) << 8) | d.get(o + 1).map_or(0, |&a| a as usize) }
fn dim_ok(w: usize, h: usize) -> bool { w > 0 && h > 0 && w <= 16384 && h <= 16384 && w * h <= MAXPIX }

/// Largura e altura da imagem (sem decodificar), ou None se o formato nao e suportado.
pub fn info(d: &[u8]) -> Option<(usize, usize)> {
    if d.starts_with(b"BM") { return bmp(d).map(|b| (b.0, b.1)) }
    if d.starts_with(b"P5") || d.starts_with(b"P6") { return pnm(d).map(|b| (b.0, b.1)) }
    if d.starts_with(&[0xFF, 0xD8]) { return jpeg(d, None) }
    None
}
/// Dimensoes de saida de `decodificar_esc` com divisor `den` (1, 2, 4 ou 8).
pub fn dim_esc(w: usize, h: usize, den: usize) -> (usize, usize) { ((w + den - 1) / den, (h + den - 1) / den) }
/// So JPEG: decodifica a 1/`den` do tamanho (den = 2, 4 ou 8; usa so os coeficientes de baixa frequencia, bem mais rapido). `out` precisa de `dim_esc` pixels.
/// Devolve as dimensoes decodificadas, ou None (outro formato, progressivo, `out` pequeno).
pub fn decodificar_esc(d: &[u8], out: &mut [u32], den: usize) -> Option<(usize, usize)> {
    if !d.starts_with(&[0xFF, 0xD8]) || !(den == 2 || den == 4 || den == 8) { return None }
    let (w, h) = jpeg(d, None)?; let (ow, oh) = dim_esc(w, h, den); if out.len() < ow * oh { return None }
    jpeg_n(d, Some(out), 8 / den, None)?; Some((ow, oh))
}
/// Decodifica para `out` (precisa de w*h pixels). Devolve false se o formato/arquivo nao serve.
pub fn decodificar(d: &[u8], out: &mut [u32]) -> bool {
    let Some((w, h)) = info(d) else { return false }; if out.len() < w * h { return false }
    if d.starts_with(b"BM") { let Some((w, h, off, bpp, topo)) = bmp(d) else { return false }; let st = (w * bpp + 31) / 32 * 4;
        for y in 0..h { let ry = if topo { y } else { h - 1 - y }; let l = &d[off + ry * st..]; for x in 0..w { let p = &l[x * bpp / 8..]; out[y * w + x] = (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32 } } return true }
    if d.starts_with(b"P5") || d.starts_with(b"P6") { let Some((w, h, off, rgb)) = pnm(d) else { return false }; let n = if rgb { 3 } else { 1 };
        for k in 0..w * h { let p = &d[off + k * n..]; out[k] = if rgb { (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32 } else { p[0] as u32 * 0x010101 } } return true }
    jpeg(d, Some(out)).is_some()
}
fn pnum(d: &[u8], p: &mut usize) -> Option<usize> {
    loop { while *p < d.len() && d[*p].is_ascii_whitespace() { *p += 1 } if *p < d.len() && d[*p] == b'#' { while *p < d.len() && d[*p] != b'\n' { *p += 1 } } else { break } }
    let i = *p; let mut v = 0usize; while *p < d.len() && d[*p].is_ascii_digit() { v = v.saturating_mul(10).saturating_add((d[*p] - b'0') as usize); *p += 1 } if *p == i { None } else { Some(v) }
}
/// (w, h, inicio dos dados, colorido)
fn pnm(d: &[u8]) -> Option<(usize, usize, usize, bool)> {
    let rgb = d.get(1) == Some(&b'6'); let mut p = 2; let (w, h, mx) = (pnum(d, &mut p)?, pnum(d, &mut p)?, pnum(d, &mut p)?);
    if mx == 0 || mx > 255 || !dim_ok(w, h) { return None } p += 1;
    if d.len() < p + w * h * if rgb { 3 } else { 1 } { return None } Some((w, h, p, rgb))
}
/// (w, h, inicio dos pixels, bytes por pixel, de cima para baixo)
fn bmp(d: &[u8]) -> Option<(usize, usize, usize, usize, bool)> {
    if d.len() < 54 || le32(d, 14) < 40 { return None }
    let (w, hr, bpp, comp, off) = (le32(d, 18) as i32, le32(d, 22) as i32, le16(d, 28), le32(d, 30), le32(d, 10) as usize);
    if w <= 0 || hr == 0 || !(bpp == 24 || bpp == 32) || !(comp == 0 || comp == 3) { return None }
    let (w, h) = (w as usize, hr.unsigned_abs() as usize); if !dim_ok(w, h) { return None }
    let st = (w * bpp + 31) / 32 * 4; if off.checked_add(st * h)? > d.len() { return None } Some((w, h, off, bpp / 8, hr < 0))
}

// ---------------------------------------------------------------- JPEG baseline
const ZZ: [u8; 64] = [0,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63];
const T: [[i32; 8]; 8] = [
    [1448, 1448, 1448, 1448, 1448, 1448, 1448, 1448],
    [2009, 1703, 1138, 400, -400, -1138, -1703, -2009],
    [1892, 784, -784, -1892, -1892, -784, 784, 1892],
    [1703, -400, -2009, -1138, 1138, 2009, 400, -1703],
    [1448, -1448, -1448, 1448, 1448, -1448, -1448, 1448],
    [1138, -2009, 400, 1703, -1703, -400, 2009, -1138],
    [784, -1892, 1892, -784, -784, 1892, -1892, 784],
    [400, -1138, 1703, -2009, 2009, -1703, 1138, -400],
];

#[derive(Clone, Copy)]
struct Huff { cnt: [u8; 17], sim: [u8; 256], min: [i32; 17], max: [i32; 17], ptr: [i32; 17], fast: [u16; 512] }
impl Huff {
    const V: Huff = Huff { cnt: [0; 17], sim: [0; 256], min: [0; 17], max: [-1; 17], ptr: [0; 17], fast: [0; 512] };
    fn montar(&mut self) { let (mut c, mut k) = (0i32, 0i32); for l in 1..=16 { self.ptr[l] = k; self.min[l] = c; c += self.cnt[l] as i32; k += self.cnt[l] as i32; self.max[l] = if self.cnt[l] > 0 { c - 1 } else { -1 }; c <<= 1 }
        // atalho: codigos de ate 9 bits resolvidos com 1 consulta (len<<8 | simbolo; 0 = codigo longo)
        self.fast = [0; 512];
        for l in 1..=9usize { for i in 0..self.cnt[l] as i32 { let (cod, k) = (self.min[l] + i, (self.ptr[l] + i) as usize); if cod < 0 || k >= 256 { continue }
            let (a, b) = ((cod as usize) << (9 - l), ((cod as usize) + 1) << (9 - l)); if b > 512 { continue } for e in a..b { self.fast[e] = (l as u16) << 8 | self.sim[k] as u16 } } } }
}
struct Bits<'a> { d: &'a [u8], p: usize, acc: u32, n: u32 } // acc alinhado a esquerda, n = bits validos
impl Bits<'_> {
    fn prox(&mut self) -> u32 { match self.d.get(self.p) { Some(&b) if b != 0xFF => { self.p += 1; b as u32 } Some(_) if self.d.get(self.p + 1) == Some(&0) => { self.p += 2; 0xFF } _ => 0 } } // marcador: entrega zeros sem avancar
    #[inline] fn enche(&mut self) { while self.n <= 24 { let b = self.prox(); self.acc |= b << (24 - self.n); self.n += 8 } }
    #[inline] fn pula(&mut self, k: u32) { self.acc <<= k; self.n -= k }
    fn recv(&mut self, s: u32) -> i32 { if s == 0 { return 0 } self.enche(); let v = (self.acc >> (32 - s)) as i32; self.pula(s); v }
    fn huff(&mut self, h: &Huff) -> u32 {
        self.enche(); let e = h.fast[(self.acc >> 23) as usize];
        if e != 0 { self.pula((e >> 8) as u32); return (e & 255) as u32 }
        for l in 10..=16usize { let c = (self.acc >> (32 - l)) as i32; if c <= h.max[l] { self.pula(l as u32); return h.sim.get((h.ptr[l] + c - h.min[l]) as usize).copied().unwrap_or(0) as u32 } }
        self.pula(16); 0
    }
    fn reiniciar(&mut self) { self.n = 0; self.acc = 0; while self.p + 1 < self.d.len() && !(self.d[self.p] == 0xFF && (0xD0..=0xD7).contains(&self.d[self.p + 1])) { self.p += 1 } self.p += 2 }
}
fn estende(v: i32, s: u32) -> i32 { if s == 0 { 0 } else if v < 1 << (s - 1) { v - (1 << s) + 1 } else { v } }
fn bloco(b: &mut Bits, dc: &Huff, ac: &Huff, q: &[u16; 64], pred: &mut i32, f: &mut [i32; 64]) {
    *f = [0; 64]; let s = b.huff(dc) & 15; let v = b.recv(s); *pred += estende(v, s); f[0] = *pred * q[0] as i32;
    let mut k = 1usize;
    while k < 64 { let rs = b.huff(ac); let (r, s) = ((rs >> 4) as usize, rs & 15);
        if s == 0 { if r == 15 { k += 16; continue } break }
        k += r; if k > 63 { break } let v = b.recv(s); f[ZZ[k] as usize] = estende(v, s) * q[k] as i32; k += 1 }
}
const TR: [[[i32; 4]; 4]; 3] = [[[1448, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]], [[1448, 1448, 0, 0], [1448, -1448, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]], [[1448, 1448, 1448, 1448], [1892, 784, -784, -1892], [1448, -1448, -1448, 1448], [784, -1892, 1892, -784]]]; // bases da IDCT reduzida de 1, 2 e 4 pontos (mesma forma de T)
/// IDCT reduzida: usa so os n*n coeficientes de baixa frequencia e gera um bloco n*n (n = 1, 2 ou 4) em `o[..n*n]`.
fn idct_n(f: &[i32; 64], n: usize, o: &mut [u8; 64]) {
    let tb = &TR[if n == 1 { 0 } else if n == 2 { 1 } else { 2 }]; let mut t = [0i32; 16];
    for v in 0..n { for x in 0..n { let mut s = 0; for u in 0..n { s += tb[u][x] * f[v * 8 + u] } t[v * n + x] = s >> 12 } }
    for y in 0..n { for x in 0..n { let mut s = 0; for v in 0..n { s += tb[v][y] * t[v * n + x] } o[y * n + x] = ((s >> 12) + 128).clamp(0, 255) as u8 } }
}
fn idct(f: &[i32; 64], o: &mut [u8; 64]) {
    if f[1..].iter().all(|&v| v == 0) { let v = (((T[0][0] * ((T[0][0] * f[0]) >> 12)) >> 12) + 128).clamp(0, 255) as u8; *o = [v; 64]; return } // so DC (muito comum)
    let (mut t, mut nz) = ([0i32; 64], 0u8);
    for v in 0..8 { if f[v * 8..v * 8 + 8].iter().all(|&a| a == 0) { continue } nz |= 1 << v; for x in 0..8 { let mut s = 0; for u in 0..8 { s += T[u][x] * f[v * 8 + u] } t[v * 8 + x] = s >> 12 } }
    for y in 0..8 { for x in 0..8 { let mut s = 0; for v in 0..8 { if nz >> v & 1 != 0 { s += T[v][y] * t[v * 8 + x] } } o[y * 8 + x] = ((s >> 12) + 128).clamp(0, 255) as u8 } }
}
#[derive(Clone, Copy)]
struct Comp { id: u8, h: usize, v: usize, tq: usize, td: usize, ta: usize, pred: i32 }
/// Le o JPEG. Sem `out` so devolve (w, h); com `out` decodifica (so baseline).
fn jpeg(d: &[u8], out: Option<&mut [u32]>) -> Option<(usize, usize)> { jpeg_n(d, out, 8, None) }
/// `esc` = tamanho do bloco de saida por bloco 8x8 (8 = tamanho real, 4 = 1/2, 2 = 1/4, 1 = 1/8). Devolve sempre a largura/altura ORIGINAIS.
fn jpeg_n(d: &[u8], mut out: Option<&mut [u32]>, esc: usize, mut sai: Option<&mut Option<Prog>>) -> Option<(usize, usize)> {
    let (mut p, mut q, mut hu, mut ri) = (2usize, [[1u16; 64]; 4], [Huff::V; 4], 0usize);
    let (mut cs, mut nc, mut w, mut h) = ([Comp { id: 0, h: 1, v: 1, tq: 0, td: 0, ta: 0, pred: 0 }; 3], 0usize, 0usize, 0usize);
    loop {
        while p + 1 < d.len() && !(d[p] == 0xFF && d[p + 1] != 0 && d[p + 1] != 0xFF) { p += 1 }
        if p + 3 >= d.len() { return None } let m = d[p + 1]; p += 2;
        if m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) { continue } if m == 0xD9 { return None }
        let l = be16(d, p); if l < 2 || p + l > d.len() { return None } let sg = &d[p + 2..p + l]; let mut i = 0;
        match m {
            0xDB => while i < sg.len() { let (pq, tq) = (sg[i] >> 4, (sg[i] & 3) as usize); i += 1;
                for k in 0..64 { if pq == 0 { q[tq][k] = *sg.get(i)? as u16; i += 1 } else { q[tq][k] = be16(sg, i) as u16; i += 2 } } },
            0xC4 => while i + 17 <= sg.len() { let (tc, th) = ((sg[i] >> 4) as usize & 1, (sg[i] & 1) as usize); let t = &mut hu[tc * 2 + th]; t.cnt[1..=16].copy_from_slice(&sg[i + 1..i + 17]);
                let tot: usize = t.cnt.iter().map(|&c| c as usize).sum(); i += 17; if tot > 256 || i + tot > sg.len() { return None } t.sim[..tot].copy_from_slice(&sg[i..i + tot]); i += tot; t.montar() },
            0xDD => ri = be16(sg, 0),
            0xC0 | 0xC1 | 0xC2 => {
                if m == 0xC2 && (out.is_some() || sai.is_some()) { return None }
                if sg.len() < 6 || sg[0] != 8 { return None } h = be16(sg, 1); w = be16(sg, 3); nc = sg[5] as usize;
                if !(w > 0 && h > 0 && w <= 16384 && h <= 16384 && w * h <= MAXJPEG) || !(nc == 1 || nc == 3) || sg.len() < 6 + nc * 3 { return None }
                for c in 0..nc { let (hv, tq) = (sg[7 + c * 3], (sg[8 + c * 3] & 3) as usize); cs[c] = Comp { id: sg[6 + c * 3], h: (hv >> 4) as usize, v: (hv & 15) as usize, tq, td: 0, ta: 0, pred: 0 };
                    if !(1..=2).contains(&cs[c].h) || !(1..=2).contains(&cs[c].v) { return None } if nc == 1 { cs[c].h = 1; cs[c].v = 1 } }
                if out.is_none() && sai.is_none() { return Some((w, h)) }
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            0xDA => {
                if nc == 0 || sg.len() < 1 + nc * 2 || sg[0] as usize != nc { return None }
                for c in 0..nc { let k = cs[..nc].iter().position(|x| x.id == sg[1 + c * 2])?; cs[k].td = (sg[2 + c * 2] >> 4) as usize & 1; cs[k].ta = (sg[2 + c * 2] & 15) as usize & 1 }
                let mut pr = Prog { w, h, esc, nc, ri, cs, q, hu, p: p + l, acc: 0, n: 0, cont: 0, my: 0 };
                if let Some(s) = sai.take() { *s = Some(pr); return Some((w, h)) }
                pr.passo(d, out.take()?, usize::MAX); return Some((w, h));
            }
            _ => {}
        }
        p += l;
    }
}
/// Decodificacao do JPEG que continua de onde parou: `passo` faz algumas linhas de MCU por chamada (a foto aparece de cima para baixo).
pub struct Prog { w: usize, h: usize, esc: usize, nc: usize, ri: usize, cs: [Comp; 3], q: [[u16; 64]; 4], hu: [Huff; 4], p: usize, acc: u32, n: u32, cont: usize, my: usize }
impl Prog {
    /// Le os cabecalhos (baseline) e deixa tudo pronto; `den` = 1, 2, 4 ou 8 (reducao, como `decodificar_esc`).
    pub fn novo(d: &[u8], den: usize) -> Option<Prog> {
        if !d.starts_with(&[0xFF, 0xD8]) || !matches!(den, 1 | 2 | 4 | 8) { return None }
        let mut s = None; jpeg_n(d, None, 8 / den, Some(&mut s))?; s
    }
    /// Largura e altura da saida (ja reduzida).
    pub fn dim(&self) -> (usize, usize) { ((self.w * self.esc + 7) / 8, (self.h * self.esc + 7) / 8) }
    /// Decodifica ate `linhas` fileiras de MCU para `out` e devolve quantas linhas da saida ja estao prontas (== altura quando acabou).
    pub fn passo(&mut self, d: &[u8], out: &mut [u32], mut linhas: usize) -> usize {
    let (w, h, n, ri, q, hu, nc) = (self.w, self.h, self.esc, self.ri, &self.q, &self.hu, self.nc); let cs = &mut self.cs[..nc];
    let (hm, vm) = (cs.iter().map(|c| c.h).max().unwrap_or(1), cs.iter().map(|c| c.v).max().unwrap_or(1));
    let (mw, mh) = (8 * hm, 8 * vm); let (ow, oh, mwn, mhn) = ((w * n + 7) / 8, (h * n + 7) / 8, hm * n, vm * n); if out.len() < ow * oh { return oh } let (mut sx, mut sy) = ([0usize; 3], [0usize; 3]); for (i, c) in cs.iter().enumerate() { sx[i] = (hm / c.h.max(1)).saturating_sub(1); sy[i] = (vm / c.v.max(1)).saturating_sub(1) } let (nx, ny) = ((w + mw - 1) / mw, (h + mh - 1) / mh);
    let mut b = Bits { d, p: self.p, acc: self.acc, n: self.n }; let (mut f, mut s8, mut buf) = ([0i32; 64], [0u8; 64], [[0u8; 256]; 3]); let mut cont = self.cont;
    while self.my < ny && linhas > 0 { let my = self.my; for mx in 0..nx {
        if ri > 0 && cont > 0 && cont % ri == 0 { b.reiniciar(); for c in cs.iter_mut() { c.pred = 0 } } cont += 1;
        for (ci, c) in cs.iter_mut().enumerate() { for by in 0..c.v { for bx in 0..c.h {
            bloco(&mut b, &hu[c.td], &hu[2 + c.ta], &q[c.tq], &mut c.pred, &mut f); if n == 8 { idct(&f, &mut s8) } else { idct_n(&f, n, &mut s8) }
            for y in 0..n { let o = (by * n + y) * 16 + bx * n; buf[ci][o..o + n].copy_from_slice(&s8[y * n..y * n + n]) } } } }
        for py in 0..mhn { let y = my * mhn + py; if y >= oh { break } for px in 0..mwn { let x = mx * mwn + px; if x >= ow { break }
            let g = |ci: usize| buf[ci][(py >> sy[ci]) * 16 + (px >> sx[ci])] as i32;
            out[y * ow + x] = if nc == 1 { g(0) as u32 * 0x010101 } else { let (yy, cb, cr) = (g(0), g(1) - 128, g(2) - 128);
                let r = (yy + ((91881 * cr) >> 16)).clamp(0, 255); let gg = (yy - ((22554 * cb + 46802 * cr) >> 16)).clamp(0, 255); let bl = (yy + ((116130 * cb) >> 16)).clamp(0, 255);
                (r as u32) << 16 | (gg as u32) << 8 | bl as u32 }; } }
    } self.my += 1; linhas -= 1; }
    self.p = b.p; self.acc = b.acc; self.n = b.n; self.cont = cont;
    if self.my >= ny { oh } else { (self.my * mhn).min(oh) }
    }
}

#[cfg(test)] mod t { use super::*;
    fn perto(a: u32, r: (i32, i32, i32), tol: i32) -> bool { ((a >> 16 & 255) as i32 - r.0).abs() <= tol && ((a >> 8 & 255) as i32 - r.1).abs() <= tol && ((a & 255) as i32 - r.2).abs() <= tol }
    #[test] fn jpeg_wall() { let d = include_bytes!("../../../userland/wall.jpg"); assert_eq!(info(d), Some((1280, 720)));
        let mut o = std::vec![0u32; 1280 * 720]; assert!(decodificar(d, &mut o));
        for ((x, y), r) in [((0, 0), (11, 0, 4)), ((640, 360), (245, 251, 213)), ((1279, 719), (50, 64, 73)), ((100, 500), (13, 11, 16)), ((900, 100), (65, 141, 216)), ((333, 222), (17, 50, 23))] {
            assert!(perto(o[y * 1280 + x], r, 14), "({x},{y}) = {:06x} esperado {:?}", o[y * 1280 + x], r) } }
    #[test] fn jpeg_aos_poucos_igual_ao_inteiro() { let d = include_bytes!("../../../userland/wall.jpg"); let (w, h) = info(d).unwrap();
        for den in [1usize, 2, 4, 8] { let (ow, oh) = dim_esc(w, h, den); let mut a = std::vec![0u32; ow * oh];
            if den == 1 { assert!(decodificar(d, &mut a)) } else { decodificar_esc(d, &mut a, den).unwrap(); }
            let mut b = std::vec![0u32; ow * oh]; let mut p = Prog::novo(d, den).unwrap(); assert_eq!(p.dim(), (ow, oh)); let mut ult = 0;
            loop { let l = p.passo(d, &mut b, 3); assert!(l >= ult); ult = l; if l >= oh { break } }
            assert_eq!(a, b, "den {den}") }
        assert!(Prog::novo(b"P6\n1 1\n255\nabc", 1).is_none() && Prog::novo(d, 3).is_none()) }
    #[test] fn jpeg_reduzido() { let d = include_bytes!("../../../userland/wall.jpg"); let (w, h) = info(d).unwrap(); let mut cheio = std::vec![0u32; w * h]; assert!(decodificar(d, &mut cheio));
        for den in [2usize, 4, 8] { let (ow, oh) = dim_esc(w, h, den); let mut o = std::vec![0u32; ow * oh]; assert_eq!(decodificar_esc(d, &mut o, den), Some((ow, oh)));
            let (mut soma, mut n) = (0u64, 0u64);
            for y in 0..oh { for x in 0..ow { let (mut a, mut c) = ([0u32; 3], 0u32);
                for yy in y * den..((y + 1) * den).min(h) { for xx in x * den..((x + 1) * den).min(w) { let p = cheio[yy * w + xx]; a[0] += p >> 16 & 255; a[1] += p >> 8 & 255; a[2] += p & 255; c += 1 } }
                let q = o[y * ow + x]; for (k, sh) in [16, 8, 0].iter().enumerate() { soma += ((a[k] / c) as i64 - (q >> sh & 255) as i64).unsigned_abs(); n += 1 } } }
            assert!(soma / n <= 4, "den {den}: erro medio {}", soma / n) }
        assert!(decodificar_esc(d, &mut [0u32; 4], 2).is_none() && decodificar_esc(d, &mut [0u32; 99999], 3).is_none() && decodificar_esc(b"P6\n1 1\n255\nabc", &mut [0u32; 4], 2).is_none()) }
    #[test] fn ppm_p6_e_p5() { let d = b"P6\n# c\n2 1\n255\n\xff\x00\x00\x00\x00\xff"; assert_eq!(info(d), Some((2, 1))); let mut o = [0u32; 2]; assert!(decodificar(d, &mut o)); assert_eq!(o, [0xff0000, 0x0000ff]);
        let g = b"P5 1 1 255 \x80"; let mut o = [0u32; 1]; assert!(decodificar(g, &mut o)); assert_eq!(o[0], 0x808080) }
    #[test] fn bmp_24_de_baixo_para_cima() { let mut d = std::vec![0u8; 54]; d[..2].copy_from_slice(b"BM"); d[10] = 54; d[14] = 40; d[18] = 1; d[22] = 2; d[28] = 24;
        d.extend_from_slice(&[1, 2, 3, 0, 9, 8, 7, 0]); // linha de baixo (B,G,R), depois a de cima; stride 4
        let mut o = [0u32; 2]; assert!(decodificar(&d, &mut o)); assert_eq!(o, [0x070809, 0x030201]) }
    #[test] fn rejeita_lixo() { assert!(info(b"").is_none() && info(b"PNG").is_none() && info(b"P6\n99999 99999\n255\n").is_none() && info(&[0xFF, 0xD8, 0xFF, 0xD9]).is_none()); let mut o = [0u32; 4]; assert!(!decodificar(b"BM", &mut o)) }
}

/// Extensao de imagem que o visualizador abre (jpg, jpeg, bmp, ppm, pgm; sem diferenciar maiusculas; aceita 0 no final).
pub fn eh_imagem(n: &[u8]) -> bool {
    let n = if let [r @ .., 0] = n { r } else { n }; let Some(p) = n.iter().rposition(|&c| c == b'.') else { return false };
    let mut e = [0u8; 4]; let x = &n[p + 1..]; if x.len() > 4 { return false } for (i, &c) in x.iter().enumerate() { e[i] = c.to_ascii_lowercase() }
    matches!(&e[..x.len()], b"jpg" | b"jpeg" | b"bmp" | b"ppm" | b"pgm")
}
/// Zoom (%) que faz `w x h` caber em `rw x rh` (so reduz; nunca passa de 100).
pub fn ajustar(w: usize, h: usize, rw: usize, rh: usize) -> usize { (rw * 100 / w.max(1)).min(rh * 100 / h.max(1)).clamp(1, 100) }
#[cfg(test)] mod t2 { use super::*;
    #[test] fn extensoes() { assert!(eh_imagem(b"/a/b.JPG\0") && eh_imagem(b"x.jpeg") && eh_imagem(b"w.ppm") && !eh_imagem(b"notas.txt") && !eh_imagem(b"jpg") && !eh_imagem(b"a.jpgx")) }
    #[test] fn ajuste() { assert_eq!(ajustar(1280, 720, 640, 400), 50); assert_eq!(ajustar(100, 100, 640, 400), 100); assert_eq!(ajustar(10000, 10, 10, 10), 1) }
}
