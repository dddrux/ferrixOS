//! App arquivos: logica pura (testavel no PC) + interface `Aplicativo` para o rdesk.
#![cfg_attr(not(test), no_std)]

// ---------------------------------------------------------------- Arquivos
pub const AN: usize = 64;
pub struct Arq { p: [u8; 96], pl: usize, nome: [[u8; 28]; AN], nl: [u8; AN], pub dir: [bool; AN], pub n: usize, pub topo: usize }
impl Arq {
    pub const fn vazio() -> Arq { Arq { p: [0; 96], pl: 0, nome: [[0; 28]; AN], nl: [0; AN], dir: [false; AN], n: 0, topo: 0 } }
    pub fn ir(&mut self, c: &str) { let l = c.len().min(95); self.p[..l].copy_from_slice(&c.as_bytes()[..l]); self.pl = l; self.limpar() }
    pub fn caminho(&self) -> &str { core::str::from_utf8(&self.p[..self.pl]).unwrap_or("/") }
    pub fn limpar(&mut self) { self.n = 0; self.topo = 0 }
    pub fn subir(&mut self) { let l = self.p[..self.pl].iter().rposition(|&c| c == b'/').unwrap_or(0); self.pl = l.max(1); self.limpar() }
    pub fn adicionar(&mut self, nome: &[u8], dir: bool) {
        if self.n >= AN || nome == b"." || nome == b".." { return }
        let l = nome.len().min(28); self.nome[self.n][..l].copy_from_slice(&nome[..l]); self.nl[self.n] = l as u8; self.dir[self.n] = dir; self.n += 1;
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

// ---------------------------------------------------------------- interface grafica (so no Ferrix, nao entra nos testes do PC)
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, icones::ids as ic, tela::Tela};
#[cfg(target_arch = "x86")]
pub struct Arquivos { a: Arq }
#[cfg(target_arch = "x86")]
impl Arquivos {
    pub fn em(c: &str) -> Self { let mut a = Arq::vazio(); a.ir(c); let mut s = Arquivos { a }; s.listar(); s }
    pub fn novo() -> Self { let mut a = Arq::vazio(); a.ir("/home/live"); let mut s = Arquivos { a }; s.listar(); s }
    fn listar(&mut self) {
        let a = &mut self.a;
        let mut p = [0u8; 100]; let c = a.caminho().as_bytes(); let l = c.len().min(98); p[..l].copy_from_slice(&c[..l]);
        a.limpar();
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
            t.icone(if d { ic::PASTA } else { ic::ARQUIVO }, 16, x + 4, yy);
            t.texto(x + 24, yy, q.nome(j), if d { c.claro } else { 0xe0e8f0 });
        }
    }
    fn tecla(&mut self, cd: u16, _shift: bool, _ctrl: bool) -> Efeito {
        match cd {
            14 => { self.a.subir(); self.listar(); Efeito::Mudou } // Backspace
            108 => { if self.a.topo + 1 < self.a.n { self.a.topo += 1 } Efeito::Mudou } // seta para baixo
            103 => { self.a.topo = self.a.topo.saturating_sub(1); Efeito::Mudou } // seta para cima
            _ => Efeito::Nada,
        }
    }
    fn clique(&mut self, rx: i32, ry: i32, _cw: i32, _ch: i32) -> Efeito {
        let a = &mut self.a;
        if ry < 18 { a.subir(); self.listar(); return Efeito::Mudou }
        if ry < 22 { return Efeito::Nada }
        let j = a.topo + ((ry - 22) / 16) as usize; let _ = rx;
        if j >= a.n { return Efeito::Nada }
        if a.dir[j] { if a.entrar(j) { self.listar() } return Efeito::Mudou }
        let mut p = [0u8; 128];
        if a.caminho_de(j, &mut p) == 0 { Efeito::Nada } else if { let n = p.iter().position(|&c| c == 0).unwrap_or(127); n > 4 && p[n - 4..n].eq_ignore_ascii_case(b".gba") } { Efeito::AbrirRom(p) } else if libferrix::imagem::eh_imagem(&p[..p.iter().position(|&c| c == 0).unwrap_or(127)]) { Efeito::AbrirFoto(p) } else { Efeito::AbrirNotas(p) }
    }
    fn roda(&mut self, sobe: bool) -> Efeito {
        let a = &mut self.a;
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
}
