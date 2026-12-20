//! App arquivos: logica pura (testavel no PC) + interface `Aplicativo` para o rdesk.
#![cfg_attr(not(test), no_std)]

// ---------------------------------------------------------------- Arquivos
pub const AN: usize = 64;
pub struct Arq { p: [u8; 96], pl: usize, nome: [[u8; 64]; AN], nl: [u8; AN], pub dir: [bool; AN], pub n: usize, pub topo: usize }
impl Arq {
    pub const fn vazio() -> Arq { Arq { p: [0; 96], pl: 0, nome: [[0; 64]; AN], nl: [0; AN], dir: [false; AN], n: 0, topo: 0 } }
    pub fn ir(&mut self, c: &str) { let l = c.len().min(95); self.p[..l].copy_from_slice(&c.as_bytes()[..l]); self.pl = l; self.limpar() }
    pub fn caminho(&self) -> &str { core::str::from_utf8(&self.p[..self.pl]).unwrap_or("/") }
    pub fn limpar(&mut self) { self.n = 0; self.topo = 0 }
    pub fn subir(&mut self) { let l = self.p[..self.pl].iter().rposition(|&c| c == b'/').unwrap_or(0); self.pl = l.max(1); self.limpar() }
    pub fn adicionar(&mut self, nome: &[u8], dir: bool) {
        if self.n >= AN || nome == b"." || nome == b".." { return }
        let l = nome.len().min(64); self.nome[self.n][..l].copy_from_slice(&nome[..l]); self.nl[self.n] = l as u8; self.dir[self.n] = dir; self.n += 1;
    }
    pub fn nome(&self, j: usize) -> &str { core::str::from_utf8(&self.nome[j][..self.nl[j] as usize]).unwrap_or("?") }
    /// Escreve "caminho/nome\0" de `j` em `o`; devolve o tamanho com o 0, ou 0 se nao couber.
    pub fn caminho_de(&self, j: usize, o: &mut [u8; 128]) -> usize {
        let (a, b) = (&self.p[..self.pl], &self.nome[j][..self.nl[j] as usize]);
        let barra = if a == b"/" { 0 } else { 1 };
        if a.len() + barra + b.len() + 1 > 128 { return 0 }
        o[..a.len()].copy_from_slice(a); if barra == 1 { o[a.len()] = b'/' }
        o[a.len() + barra..a.len() + barra + b.len()].copy_from_slice(b); o[a.len() + barra + b.len()] = 0; a.len() + barra + b.len() + 1
    }
    /// Entra na pasta `j`; `false` se o caminho ficaria longo demais.
    pub fn entrar(&mut self, j: usize) -> bool {
        let mut o = [0u8; 128]; let n = self.caminho_de(j, &mut o);
        if n == 0 || n - 1 > 95 { return false }
        self.p[..n - 1].copy_from_slice(&o[..n - 1]); self.pl = n - 1; self.limpar(); true
    }
}

// ---------------------------------------------------------------- menu "Abrir com" (logica pura)
pub const PW: i32 = 156; // largura do popup
pub const PIH: i32 = 18; // altura do titulo e de cada item
pub const ITENS: [&str; 5] = ["Abrir (padrao)", "Notas (texto)", "Fotos", "GBA", "J2ME"]; // 0 = padrao; 1.. = AbrirCom(k - 1)
pub const PH: i32 = PIH * (ITENS.len() as i32 + 1);
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Acerto { Fora, Titulo, Item(usize) }
/// Posicao (relativa a area cliente) do popup aberto por um clique direito em (rx, ry): cabe sempre dentro de cw x ch.
pub fn popup_pos(rx: i32, ry: i32, cw: i32, ch: i32) -> (i32, i32) { (rx.min(cw - PW).max(0), ry.min(ch - PH).max(0)) }
/// O que esta em (rx, ry) para um popup em (px, py).
pub fn popup_acerto(px: i32, py: i32, rx: i32, ry: i32) -> Acerto {
    if rx < px || rx >= px + PW || ry < py || ry >= py + PH { return Acerto::Fora }
    if ry < py + PIH { Acerto::Titulo } else { Acerto::Item(((ry - py - PIH) / PIH) as usize) }
}

// ---------------------------------------------------------------- interface grafica (so no Ferrix, nao entra nos testes do PC)
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, icones::ids as ic, tela::Tela};
#[cfg(target_arch = "x86")]
pub struct Arquivos { a: Arq, menu: Option<(usize, i32, i32)> } // menu = (arquivo, x, y) do popup "Abrir com"
#[cfg(target_arch = "x86")]
impl Arquivos {
    pub fn em(c: &str) -> Self { let mut a = Arq::vazio(); a.ir(c); let mut s = Arquivos { a, menu: None }; s.listar(); s }
    pub fn novo() -> Self { let mut a = Arq::vazio(); a.ir("/home/live"); let mut s = Arquivos { a, menu: None }; s.listar(); s }
    /// Programa padrao por extensao: .gba/.jar = emulador, imagem = Fotos, o resto = Notas.
    fn padrao(p: [u8; 128]) -> Efeito {
        let n = p.iter().position(|&c| c == 0).unwrap_or(127);
        if n > 4 && (p[n - 4..n].eq_ignore_ascii_case(b".gba") || p[n - 4..n].eq_ignore_ascii_case(b".jar")) { Efeito::AbrirRom(p) }
        else if libferrix::imagem::eh_imagem(&p[..n]) { Efeito::AbrirFoto(p) } else { Efeito::AbrirNotas(p) }
    }
    fn listar(&mut self) {
        let a = &mut self.a;
        let mut p = [0u8; 100]; let c = a.caminho().as_bytes(); let l = c.len().min(98); p[..l].copy_from_slice(&c[..l]);
        a.limpar(); self.menu = None;
        let a = &mut self.a;
        for quer in [true, false] { libferrix::sys::listar(&p, |nome, dir| if dir == quer { a.adicionar(nome, dir) }); } // pastas primeiro
    }
}
#[cfg(target_arch = "x86")]
impl Aplicativo for Arquivos {
    fn titulo(&self) -> &'static str { "Arquivos" }
    fn tamanho(&self) -> (i32, i32) { (420, 320) }
    fn desenhar(&self, t: &mut Tela, a: Area, c: &Ctx) {
        let Area { x, y, w, h } = a; let q = &self.a;
        t.rect(x, y, w, 18, 0x14181e); t.icone(ic::SUBIR, 16, x + 4, y + 1); t.texto(x + 26, y + 1, q.caminho(), 0xe0e8f0);
        for k in 0..(h - 20) / 16 {
            let j = q.topo + k; if j >= q.n { break }
            let (yy, d) = (y + 22 + 16 * k, q.dir[j]);
            if self.menu.map_or(false, |m| m.0 == j) { t.rect(x + 2, yy - 1, w.saturating_sub(4), 16, 0x26323f) }
            t.icone(if d { ic::PASTA } else { ic::ARQUIVO }, 16, x + 4, yy);
            t.texto(x + 24, yy, q.nome(j), if d { c.claro } else { 0xe0e8f0 });
        }
        if let Some((_, px, py)) = self.menu { // popup "Abrir com"
            let (bx, by) = (x + px as usize, y + py as usize); let (pw, ph, ih) = (PW as usize, PH as usize, PIH as usize);
            t.rect(bx - 1, by - 1, pw + 2, ph + 2, 0x0c1016); t.rect(bx, by, pw, ph, 0x1c2530);
            t.degrade(bx, by, pw, ih, 0x2a3544, 0x1c2530); t.texto(bx + 6, by + 1, "Abrir com", 0xdde3ea);
            for (k, nm) in ITENS.iter().enumerate() { t.texto(bx + 8, by + ih + ih * k + 1, nm, if k == 0 { c.claro } else { 0xe0e8f0 }) }
        }
    }
    fn tecla(&mut self, cd: u16, _shift: bool, _ctrl: bool) -> Efeito {
        match cd {
            1 => if self.menu.take().is_some() { Efeito::Mudou } else { Efeito::Nada }, // Esc fecha o popup
            14 => { self.a.subir(); self.listar(); Efeito::Mudou } // Backspace
            108 => { if self.a.topo + 1 < self.a.n { self.a.topo += 1 } Efeito::Mudou } // seta para baixo
            103 => { self.a.topo = self.a.topo.saturating_sub(1); Efeito::Mudou } // seta para cima
            _ => Efeito::Nada,
        }
    }
    fn clique(&mut self, rx: i32, ry: i32, _cw: i32, _ch: i32) -> Efeito {
        if let Some((j, px, py)) = self.menu.take() { // popup aberto: clicar num item abre; clicar fora so fecha
            return match popup_acerto(px, py, rx, ry) {
                Acerto::Item(k) => { let mut p = [0u8; 128]; if self.a.caminho_de(j, &mut p) == 0 { return Efeito::Mudou }
                    if k == 0 { Self::padrao(p) } else { Efeito::AbrirCom(k as u8 - 1, p) } }
                Acerto::Titulo => { self.menu = Some((j, px, py)); Efeito::Nada }
                Acerto::Fora => Efeito::Mudou,
            };
        }
        let a = &mut self.a;
        if ry < 18 { a.subir(); self.listar(); return Efeito::Mudou }
        if ry < 22 { return Efeito::Nada }
        let j = a.topo + ((ry - 22) / 16) as usize; let _ = rx;
        if j >= a.n { return Efeito::Nada }
        if a.dir[j] { if a.entrar(j) { self.listar() } return Efeito::Mudou }
        let mut p = [0u8; 128];
        if a.caminho_de(j, &mut p) == 0 { Efeito::Nada } else { Self::padrao(p) }
    }
    fn clique_direito(&mut self, rx: i32, ry: i32, cw: i32, ch: i32) -> Efeito {
        let antes = self.menu.take().is_some(); let a = &self.a;
        let j = if ry >= 22 { a.topo + ((ry - 22) / 16) as usize } else { usize::MAX };
        if j >= a.n || a.dir[j] { return if antes { Efeito::Mudou } else { Efeito::Nada } } // so arquivos tem "Abrir com"
        let (px, py) = popup_pos(rx, ry, cw, ch); self.menu = Some((j, px, py)); Efeito::Mudou
    }
    fn roda(&mut self, sobe: bool) -> Efeito {
        self.menu = None; let a = &mut self.a;
        a.topo = if sobe { a.topo.saturating_sub(3) } else { (a.topo + 3).min(a.n.saturating_sub(1)) };
        Efeito::Mudou
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn arquivos() {
        let mut a = Arq::vazio(); a.ir("/home/live"); a.adicionar(b".", true); a.adicionar(b"docs", true); a.adicionar(b"x.txt", false);
        assert_eq!(a.n, 2); assert_eq!(a.nome(0), "docs"); let mut o = [0u8; 128]; let n = a.caminho_de(1, &mut o); assert_eq!(&o[..n], b"/home/live/x.txt\0");
        assert!(a.entrar(0)); assert_eq!(a.caminho(), "/home/live/docs"); assert_eq!(a.n, 0);
        a.subir(); assert_eq!(a.caminho(), "/home/live"); a.subir(); a.subir(); assert_eq!(a.caminho(), "/"); a.subir(); assert_eq!(a.caminho(), "/");
        a.adicionar(b"bin", true); assert!(a.entrar(0)); assert_eq!(a.caminho(), "/bin");
    }
    #[test] fn nome_longo_inteiro() { // antes cortava em 28: o caminho ficava errado e o arquivo nao abria
        let nm = b"Bounce_Tales_240x320_Nokia_2700_Classic_andrew-lviv.net.jar"; let mut a = Arq::vazio(); a.ir("/home/live/extras"); a.adicionar(nm, false);
        let mut o = [0u8; 128]; let n = a.caminho_de(0, &mut o); assert_eq!(&o[..n - 1], [b"/home/live/extras/".as_slice(), nm].concat().as_slice());
    }
    #[test] fn popup_cabe_e_acerta() {
        assert_eq!(popup_pos(10, 20, 400, 300), (10, 20)); assert_eq!(popup_pos(390, 295, 400, 300), (400 - PW, 300 - PH)); assert_eq!(popup_pos(0, 0, 100, 50), (0, 0));
        assert_eq!(popup_acerto(10, 20, 9, 25), Acerto::Fora); assert_eq!(popup_acerto(10, 20, 20, 25), Acerto::Titulo);
        assert_eq!(popup_acerto(10, 20, 20, 20 + PIH), Acerto::Item(0)); assert_eq!(popup_acerto(10, 20, 20, 20 + PIH * 5 + 3), Acerto::Item(4));
        assert_eq!(popup_acerto(10, 20, 20, 20 + PH), Acerto::Fora); assert_eq!(popup_acerto(10, 20, 10 + PW, 30), Acerto::Fora);
    }
}
