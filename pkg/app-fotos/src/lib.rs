//! Visualizador de fotos do rdesk: JPEG baseline, BMP, PPM/PGM (decodificador em `libferrix::imagem`, testado no PC).
//! Teclas: setas esq/dir, PgUp/PgDn, espaco, Backspace, Home/End = trocar de foto da pasta; + e - = zoom; 0 = ajustar a janela; 1 = 100%;
//! setas cima/baixo e Shift+esq/dir = rolar quando ampliada. Mouse: clique no 1/3 esquerdo/direito = anterior/proxima, no meio = ajustar/100%; roda = zoom.
#![cfg_attr(not(test), no_std)]
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, desktop::caminho, icones::ids as ic, imagem::{self, ajustar, eh_imagem, MAXPIX}, sys, tela::Tela};

#[cfg(target_arch = "x86")]
const NMAX: usize = 48;
#[cfg(target_arch = "x86")]
const NL: usize = 40;
#[cfg(target_arch = "x86")]
const ZOOMS: [usize; 4] = [0, 100, 200, 400];
#[cfg(target_arch = "x86")]
const BARRA: usize = 20;
#[cfg(target_arch = "x86")]
const TB: usize = 30; // barra de ferramentas (estilo IrfanView, so o que funciona)
#[cfg(target_arch = "x86")]
const BT: [(usize, u8); 6] = [(4, ic::ABRIR), (36, ic::ANTERIOR), (64, ic::PROXIMA), (156, ic::ZOOM_MAIS), (184, ic::ZOOM_MENOS), (212, ic::AJUSTAR)];
#[cfg(target_arch = "x86")]
const PEDACO: usize = 32 << 10; // bytes lidos do arquivo por volta do desktop
#[cfg(target_arch = "x86")]
const LINHAS: usize = 4; // fileiras de MCU decodificadas por volta (a foto desce aos poucos)
#[cfg(target_arch = "x86")]
/// Carga em andamento: fase 1 = lendo o arquivo, 2 = decodificando o JPEG de cima para baixo (0 = nada).
struct Carga { fase: u8, cheia: bool, fd: i32, buf: *mut u32, mapa: usize, sz: usize, n: usize, prog: *mut imagem::Prog, pm: usize }
#[cfg(target_arch = "x86")]
impl Carga { const NADA: Carga = Carga { fase: 0, cheia: false, fd: -1, buf: core::ptr::null_mut(), mapa: 0, sz: 0, n: 0, prog: core::ptr::null_mut(), pm: 0 }; }
#[cfg(target_arch = "x86")]
pub struct Fotos { ld: Carga, dir: [u8; 96], dl: usize, nomes: [[u8; NL]; NMAX], nl: [u8; NMAX], n: usize, i: usize, mem: *mut u32, mlen: usize, w: usize, h: usize, ow: usize, oh: usize, den: usize, zoom: usize, ox: i32, oy: i32, erro: &'static str }
#[cfg(target_arch = "x86")]
impl Fotos {
    fn vazio() -> Self { Fotos { ld: Carga::NADA, dir: [0; 96], dl: 0, nomes: [[0; NL]; NMAX], nl: [0; NMAX], n: 0, i: 0, mem: core::ptr::null_mut(), mlen: 0, w: 0, h: 0, ow: 0, oh: 0, den: 1, zoom: 0, ox: 0, oy: 0, erro: "Nenhuma imagem na pasta" } }
    /// Visualizador vazio (so a barra de ferramentas): a imagem vem pelo botao Abrir ou por duplo clique no Arquivos.
    pub fn novo() -> Self { let mut s = Self::vazio(); s.erro = ""; s }
    pub fn esta_vazio(&self) -> bool { self.n == 0 && self.mem.is_null() }
    /// Abre a imagem `caminho` (terminado em 0) e deixa as outras fotos da mesma pasta a um passo.
    pub fn abrir(caminho: &[u8]) -> Self {
        let c = if let [r @ .., 0] = caminho { r } else { caminho }; let p = c.iter().rposition(|&x| x == b'/').unwrap_or(0);
        let mut s = Self::pasta(&c[..p.max(1)]); let nome = &c[p + 1..];
        if let Some(k) = (0..s.n).find(|&k| &s.nomes[k][..s.nl[k] as usize] == nome) { s.i = k; s.carregar() } s
    }
    /// Abre a primeira foto da pasta `dir` (sem 0 final).
    pub fn pasta(dir: &[u8]) -> Self {
        let mut s = Self::vazio(); let l = dir.len().min(94); s.dir[..l].copy_from_slice(&dir[..l]); s.dl = l;
        let mut d = [0u8; 97]; d[..l].copy_from_slice(&dir[..l]);
        let (nomes, nl, n) = (&mut s.nomes, &mut s.nl, &mut s.n);
        sys::listar(&d[..l + 1], |nm, dir| if !dir && eh_imagem(nm) && nm.len() <= NL && *n < NMAX { nomes[*n][..nm.len()].copy_from_slice(nm); nl[*n] = nm.len() as u8; *n += 1 });
        for a in 1..s.n { let mut b = a; while b > 0 && s.nomes[b - 1][..s.nl[b - 1] as usize] > s.nomes[b][..s.nl[b] as usize] { s.nomes.swap(b - 1, b); s.nl.swap(b - 1, b); b -= 1 } }
        s.carregar(); s
    }
    fn liberar(&mut self) { self.parar_carga(); if !self.mem.is_null() { sys::munmap(self.mem, self.mlen); self.mem = core::ptr::null_mut() } self.w = 0; self.h = 0; self.den = 1 }
    fn carregar(&mut self) { self.carregar_den(false) }
    /// JPEG grande demais para a tela e decodificado a 1/2, 1/4 ou 1/8 (bem mais rapido); `cheia` = tamanho real (ao ampliar).
    fn carregar_den(&mut self, cheia: bool) {
        self.liberar(); self.zoom = 0; self.ox = 0; self.oy = 0; if self.n == 0 { self.erro = "Nenhuma imagem na pasta"; return }
        let mut o = [0u8; 128]; let cam = caminho(&self.dir[..self.dl], &self.nomes[self.i][..self.nl[self.i] as usize], &mut o);
        let Some((fd, buf, sz, mapa)) = sys::ler_ini(cam, 24 << 20) else { self.erro = "Nao consegui ler o arquivo (ou passa de 24 MB)"; return };
        self.ld = Carga { fase: 1, cheia, fd, buf, mapa, sz, n: 0, prog: core::ptr::null_mut(), pm: 0 }; self.erro = "Carregando...";
    }
    /// Cancela/encerra a carga em andamento (fecha o arquivo, solta o buffer e o decodificador). Nao mexe na imagem ja pronta.
    fn parar_carga(&mut self) {
        if self.ld.fase == 0 { return }
        sys::close(self.ld.fd as u32); if !self.ld.buf.is_null() { sys::munmap(self.ld.buf, self.ld.mapa) }
        if !self.ld.prog.is_null() { sys::munmap(self.ld.prog as *mut u32, self.ld.pm) } self.ld = Carga::NADA;
    }
    /// Um pedaco da carga por volta do desktop: fase 1 le PEDACO bytes do arquivo; fase 2 decodifica LINHAS fileiras do JPEG (de cima para baixo). `true` = a tela mudou.
    fn passo_carga(&mut self) -> bool {
        if self.ld.fase == 1 {
            let r = sys::ler_pedaco(self.ld.fd, self.ld.buf, self.ld.n, self.ld.sz, PEDACO);
            match r { Some(n) => self.ld.n = n, None => { self.parar_carga(); self.erro = "Nao consegui ler o arquivo"; return true } }
            return if self.ld.n < self.ld.sz { false } else { self.iniciar_decod() };
        }
        if self.ld.fase == 2 {
            let (buf, n, pr) = (self.ld.buf, self.ld.n, self.ld.prog);
            let d = unsafe { core::slice::from_raw_parts(buf as *const u8, n) };
            let out = unsafe { core::slice::from_raw_parts_mut(self.mem, self.w * self.h) };
            let lin = unsafe { (*pr).passo(d, out, LINHAS) };
            if lin >= self.h { self.parar_carga() }
            return true;
        }
        false
    }
    /// Arquivo todo lido: confere o formato, escolhe a reducao e prepara a imagem. JPEG segue para a fase 2; BMP/PPM saem prontos aqui.
    fn iniciar_decod(&mut self) -> bool {
        let (buf, n, cheia) = (self.ld.buf, self.ld.n, self.ld.cheia);
        let d = unsafe { core::slice::from_raw_parts(buf as *const u8, n) };
        let Some((w, h)) = imagem::info(d) else { self.parar_carga(); self.erro = "Formato nao suportado (use JPEG baseline, BMP, PPM)"; return true };
        let jpg = d.starts_with(&[0xFF, 0xD8]); let mut den = 1usize;
        if jpg {
            if !cheia { while den < 8 && w / (den * 2) >= 1280 && h / (den * 2) >= 720 { den *= 2 } } // so reduz quando sobra resolucao para a tela
            while den < 8 && { let (a, b) = imagem::dim_esc(w, h, den); a * b > MAXPIX } { den *= 2 }
        }
        let (dw, dh) = imagem::dim_esc(w, h, den);
        if dw * dh > MAXPIX { self.parar_carga(); self.erro = "Imagem grande demais"; return true }
        let Some(px) = sys::mmap_anon(dw * dh * 4) else { self.parar_carga(); self.erro = "Sem memoria para a imagem"; return true };
        let ruim = "Arquivo corrompido ou JPEG progressivo (nao suportado)";
        if jpg {
            let Some(pr) = imagem::Prog::novo(d, den) else { sys::munmap(px, dw * dh * 4); self.parar_carga(); self.erro = ruim; return true };
            let tam = core::mem::size_of::<imagem::Prog>();
            let Some(pp) = sys::mmap_anon(tam) else { sys::munmap(px, dw * dh * 4); self.parar_carga(); self.erro = "Sem memoria para a imagem"; return true };
            unsafe { core::ptr::write(pp as *mut imagem::Prog, pr) } self.ld.prog = pp as *mut imagem::Prog; self.ld.pm = tam; self.ld.fase = 2;
        } else {
            let out = unsafe { core::slice::from_raw_parts_mut(px, dw * dh) };
            if imagem::decodificar(d, out) { self.parar_carga() } else { sys::munmap(px, dw * dh * 4); self.parar_carga(); self.erro = ruim; return true }
        }
        self.mem = px; self.mlen = dw * dh * 4; self.w = dw; self.h = dh; self.ow = w; self.oh = h; self.den = den; self.erro = ""; true
    }
    /// Antes de ampliar: se a foto esta reduzida, decodifica de novo no tamanho real (mantendo zoom/posicao).
    fn quer_cheia(&mut self) {
        if self.den > 1 && self.ow * self.oh <= MAXPIX { let (z, x, y) = (self.zoom, self.ox, self.oy); self.carregar_den(true); self.zoom = z; self.ox = x; self.oy = y }
    }
    fn ir(&mut self, d: i32) { if self.n < 2 { return } self.i = (self.i as i32 + d).rem_euclid(self.n as i32) as usize; self.carregar() }
    fn zoom_passo(&mut self, d: i32) { if d > 0 { self.quer_cheia() } let k = ZOOMS.iter().position(|&z| z == self.zoom).unwrap_or(0) as i32; self.zoom = ZOOMS[(k + d).clamp(0, 3) as usize]; self.ox = 0; self.oy = 0 }
}
#[cfg(target_arch = "x86")]
impl Drop for Fotos { fn drop(&mut self) { self.liberar() } }
#[cfg(target_arch = "x86")]
fn num(o: &mut [u8; 96], p: &mut usize, v: usize) { let mut t = [0u8; 10]; let mut n = 0; let mut v = v; loop { t[n] = b'0' + (v % 10) as u8; n += 1; v /= 10; if v == 0 { break } } while n > 0 && *p < 96 { n -= 1; o[*p] = t[n]; *p += 1 } }
#[cfg(target_arch = "x86")]
fn txt(o: &mut [u8; 96], p: &mut usize, s: &[u8]) { for &c in s { if *p < 96 { o[*p] = c; *p += 1 } } }
#[cfg(target_arch = "x86")]
impl Aplicativo for Fotos {
    fn titulo(&self) -> &'static str { "Fotos" }
    fn tamanho(&self) -> (i32, i32) { (640, 460) }
    fn desenhar(&self, t: &mut Tela, a: Area, c: &Ctx) {
        let Area { x, y, w, h } = a; let (rw, rh) = (w, h.saturating_sub(BARRA + TB)); t.rect(x, y, w, h, 0x0c1016); let (y0, y) = (y, y + TB);
        if self.mem.is_null() { let m = self.erro; t.texto(x + w.saturating_sub(m.len() * 8) / 2, y + rh / 2, m, 0xc0c8d4) }
        else {
            let s = if self.zoom == 0 { ajustar(self.w, self.h, rw, rh) } else { self.zoom }; let (sw, sh) = (self.w * s / 100, self.h * s / 100);
            let (dw, dh) = (sw.min(rw), sh.min(rh)); let (dx0, dy0) = (x + (rw - dw) / 2, y + (rh - dh) / 2);
            let vx = if sw > rw { ((sw - rw) as i32 / 2 + self.ox).clamp(0, (sw - rw) as i32) as usize } else { 0 };
            let vy = if sh > rh { ((sh - rh) as i32 / 2 + self.oy).clamp(0, (sh - rh) as i32) as usize } else { 0 };
            let px = unsafe { core::slice::from_raw_parts(self.mem, self.w * self.h) };
            let passo = ((100u64 << 16) / s as u64) as u32; let f0 = ((vx as u64 * 100 << 16) / s as u64) as u32;
            for dy in 0..dh {
                let sy = ((vy + dy) * 100 / s).min(self.h - 1); let lin = &px[sy * self.w..(sy + 1) * self.w];
                let (mut fx, mut ini, mut cor, mut len) = (f0, 0usize, lin[((f0 >> 16) as usize).min(self.w - 1)], 0usize);
                for k in 0..dw { let v = lin[((fx >> 16) as usize).min(self.w - 1)]; fx = fx.wrapping_add(passo);
                    if v == cor { len += 1 } else { t.rect(dx0 + ini, dy0 + dy, len, 1, cor); ini = k; cor = v; len = 1 } }
                t.rect(dx0 + ini, dy0 + dy, len, 1, cor);
            }
        }
        // barra de ferramentas: so botoes que funcionam (Abrir, anterior/proxima + contador, zoom +/-, ajustar)
        let (c1, c2) = (0x2a3544, 0x1c2530); t.degrade(x, y0, w, TB, c1, c2); t.rect(x, y0 + TB - 1, w, 1, 0x0c1016);
        let (nav, img) = (self.n > 1, !self.mem.is_null());
        for &(bx, id) in BT.iter() {
            t.icone(id, 22, x + bx + 2, y0 + 4);
            let off = match id { ic::ANTERIOR | ic::PROXIMA => !nav, ic::ABRIR => false, _ => !img };
            if off { t.degrade_alfa(x + bx, y0 + 2, 26, 26, 0x222c3a, 0x222c3a, 150) }
        }
        for sx in [32, 152] { t.rect(x + sx, y0 + 5, 1, 20, 0x0c1016); t.rect(x + sx + 1, y0 + 5, 1, 20, 0x3a4658) }
        t.rect(x + 94, y0 + 4, 52, 22, 0x4a5260); t.rect(x + 95, y0 + 5, 50, 20, 0x10151c);
        if self.n > 0 { let (mut b, mut p) = ([0u8; 96], 0usize); num(&mut b, &mut p, self.i + 1); txt(&mut b, &mut p, b"/"); num(&mut b, &mut p, self.n);
            let s = core::str::from_utf8(&b[..p]).unwrap_or("?"); t.texto(x + 94 + (52usize.saturating_sub(s.len() * 8)) / 2, y0 + 7, s, 0xdde3ea) }
        // barra de status
        let yb = y + rh; t.rect(x, yb, w, BARRA, 0x1c2530); t.rect(x, yb, w, 1, c.acc);
        let (mut b, mut p) = ([0u8; 96], 0usize);
        if self.n > 0 { txt(&mut b, &mut p, &self.nomes[self.i][..self.nl[self.i] as usize]); }
        if !self.mem.is_null() { txt(&mut b, &mut p, b"  "); num(&mut b, &mut p, self.ow); txt(&mut b, &mut p, b"x"); num(&mut b, &mut p, self.oh);
            txt(&mut b, &mut p, b"  "); num(&mut b, &mut p, (if self.zoom == 0 { ajustar(self.w, self.h, rw, rh) } else { self.zoom }) / self.den.max(1)); txt(&mut b, &mut p, b"%") }
        if self.n > 0 { txt(&mut b, &mut p, b"  "); num(&mut b, &mut p, self.i + 1); txt(&mut b, &mut p, b"/"); num(&mut b, &mut p, self.n) }
        let s = core::str::from_utf8(&b[..p]).unwrap_or("?"); let s = &s[..s.len().min(w.saturating_sub(8) / 8)]; t.texto(x + 6, yb + 2, s, 0xdde3ea);
    }
    fn tecla(&mut self, cd: u16, shift: bool, _ctrl: bool) -> Efeito {
        match cd {
            106 if !shift => self.ir(1), 109 | 57 => self.ir(1), 105 if !shift => self.ir(-1), 104 | 14 => self.ir(-1),
            102 => { self.i = 0; self.carregar() } 107 => { if self.n > 0 { self.i = self.n - 1; self.carregar() } }
            13 | 78 => self.zoom_passo(1), 12 | 74 => self.zoom_passo(-1), 11 => { self.zoom = 0; self.ox = 0; self.oy = 0 } 2 => { self.quer_cheia(); self.zoom = 100; self.ox = 0; self.oy = 0 }
            103 => self.oy -= 64, 108 => self.oy += 64, 105 => self.ox -= 64, 106 => self.ox += 64,
            24 => return Efeito::AbrirArquivos, // O
            _ => return Efeito::Nada,
        }
        Efeito::Mudou
    }
    fn clique(&mut self, rx: i32, ry: i32, cw: i32, ch: i32) -> Efeito {
        if ry < TB as i32 {
            for &(bx, id) in BT.iter() { if rx >= bx as i32 && rx < bx as i32 + 26 {
                match id { ic::ABRIR => return Efeito::AbrirArquivos, ic::ANTERIOR => self.ir(-1), ic::PROXIMA => self.ir(1),
                    _ if self.mem.is_null() => return Efeito::Nada,
                    ic::ZOOM_MAIS => self.zoom_passo(1), ic::ZOOM_MENOS => self.zoom_passo(-1), _ => { self.zoom = 0; self.ox = 0; self.oy = 0 } }
                return Efeito::Mudou } }
            return Efeito::Nada
        }
        if ry >= ch - BARRA as i32 || self.mem.is_null() { return Efeito::Nada }
        if rx < cw / 3 { self.ir(-1) } else if rx > cw * 2 / 3 { self.ir(1) } else { if self.zoom == 0 { self.quer_cheia() } self.zoom = if self.zoom == 0 { 100 } else { 0 }; self.ox = 0; self.oy = 0 }
        Efeito::Mudou
    }
    fn roda(&mut self, sobe: bool) -> Efeito { self.zoom_passo(if sobe { 1 } else { -1 }); Efeito::Mudou }
    fn tick(&mut self) -> Efeito { if self.ld.fase != 0 && self.passo_carga() { Efeito::Mudou } else { Efeito::Nada } }
    fn ativo(&self) -> bool { self.ld.fase != 0 }
}
