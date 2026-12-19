//! App terminal: logica pura (testavel no PC) + interface `Aplicativo` para o rdesk.
#![cfg_attr(not(test), no_std)]

// ---------------------------------------------------------------- Terminal (linhas do shell do kernel)
pub const PROMPT: &str = "live@ferrix:~$ ";
pub const TC: usize = 96; pub const TL: usize = 48;
pub struct Term { l: [[u8; TC]; TL], ll: [u8; TL], n: usize, esc: u8, pub ent: [u8; 80], pub el: usize }
impl Term {
    pub const fn novo() -> Term { Term { l: [[0; TC]; TL], ll: [0; TL], n: 0, esc: 0, ent: [0; 80], el: 0 } }
    fn nl(&mut self) { self.n += 1; self.ll[self.n % TL] = 0 }
    /// Saida do shell: quebra linha em TC colunas e descarta ESC[...x e controles.
    pub fn escrever(&mut self, d: &[u8]) {
        for &c in d {
            match (self.esc, c) {
                (0, 27) => self.esc = 1, (1, b'[') => self.esc = 2, (1, _) => self.esc = 0,
                (2, 0x40..=0x7e) => self.esc = 0, (2, _) => {}
                (_, 10) => self.nl(), (_, 13) => {}
                _ => {
                    let c = if (32..=126).contains(&c) { c } else if c == 9 { b' ' } else if c < 32 { continue } else { b'?' };
                    if self.ll[self.n % TL] as usize >= TC { self.nl() }
                    let (i, k) = (self.n % TL, self.ll[self.n % TL] as usize); self.l[i][k] = c; self.ll[i] += 1;
                }
            }
        }
    }
    pub fn limpar(&mut self) { self.n = 0; self.ll[0] = 0 }
    /// Teclou `c`; `true` se foi Enter (a linha esta em `ent[..el]`).
    pub fn tecla(&mut self, c: u8) -> bool {
        match c { 10 => return true, 8 => self.el = self.el.saturating_sub(1), 32..=126 => if self.el < 80 { self.ent[self.el] = c; self.el += 1 }, _ => {} }
        false
    }
    /// Passa a linha digitada para o historico (com o prompt) e limpa a entrada.
    pub fn enviar(&mut self) {
        if self.ll[self.n % TL] != 0 { self.nl() }
        let (ent, el) = (self.ent, self.el);
        self.escrever(PROMPT.as_bytes()); self.escrever(&ent[..el]); self.nl(); self.el = 0;
    }
    /// Ultimas `max` linhas do historico, da mais antiga para a mais nova (a linha corrente so se tiver texto).
    pub fn ultimas(&self, max: usize, mut f: impl FnMut(&str)) {
        let fim = if self.ll[self.n % TL] == 0 { self.n } else { self.n + 1 }; // exclusivo
        let tot = fim.min(TL).min(max); if tot == 0 { return }
        for k in fim - tot..fim { let i = k % TL; f(core::str::from_utf8(&self.l[i][..self.ll[i] as usize]).unwrap_or("?")) }
    }
}

// ---------------------------------------------------------------- interface grafica (so no Ferrix, nao entra nos testes do PC)
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, tela::Tela};
#[cfg(target_arch = "x86")]
pub struct Terminal { m: Term }
#[cfg(target_arch = "x86")]
impl Terminal {
    pub fn novo() -> Self { let mut m = Term::novo(); m.escrever(b"Terminal do Ferrix - comandos do shell (cd, clear e o resto)\n"); Terminal { m } }
}
#[cfg(target_arch = "x86")]
impl Aplicativo for Terminal {
    fn titulo(&self) -> &'static str { "Terminal" }
    fn tamanho(&self) -> (i32, i32) { (540, 320) }
    fn desenhar(&self, t: &mut Tela, a: Area, _c: &Ctx) {
        let Area { x, y, h, .. } = a; let m = &self.m;
        t.rect(a.x, a.y, a.w, a.h, 0x0b1017);
        let rows = (h - 8) / 16; let mut k = 0usize;
        m.ultimas(rows.saturating_sub(1), |s| { t.texto(x + 6, y + 4 + 16 * k, s, 0xc8d4e0); k += 1 });
        let yy = y + 4 + 16 * k;
        t.texto(x + 6, yy, PROMPT, 0x7fd08f);
        t.texto(x + 6 + 8 * PROMPT.len(), yy, core::str::from_utf8(&m.ent[..m.el]).unwrap_or("?"), 0xffffff);
        t.texto(x + 6 + 8 * (PROMPT.len() + m.el), yy, "_", 0xffffff);
    }
    fn tecla(&mut self, cd: u16, shift: bool, ctrl: bool) -> Efeito {
        let m = &mut self.m;
        let Some(k) = libferrix::apps::tecla(cd, shift) else { return Efeito::Nada };
        if ctrl || !m.tecla(k) { return Efeito::Mudou }
        let (mut ln, l) = ([0u8; 80], m.el); ln[..l].copy_from_slice(&m.ent[..l]); m.enviar();
        let s = core::str::from_utf8(&ln[..l]).unwrap_or("").trim();
        if s == "clear" { m.limpar() }
        else if let Some(d) = s.strip_prefix("cd ") { if libferrix::sys::chdir(d.trim()) < 0 { m.escrever(b"cd: pasta invalida\n") } }
        else if !s.is_empty() { let mut o = [0u8; 4096]; let n = libferrix::sys::shell(s.as_bytes(), &mut o); m.escrever(&o[..n]) }
        Efeito::Mudou
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn terminal() {
        let mut m = Term::novo(); for c in b"ls" { assert!(!m.tecla(*c)) } assert!(m.tecla(10)); m.enviar();
        m.escrever(b"\x1b[31mvermelho\x1b[0m\nB"); m.enviar();
        let mut v = Vec::new(); m.ultimas(10, |s| v.push(s.to_string()));
        assert_eq!(v, ["live@ferrix:~$ ls", "vermelho", "B", "live@ferrix:~$ "]);
        m.escrever(&[b'x'; 200]); let mut n = 0; m.ultimas(100, |_| n += 1); assert!(n >= 3);
        for _ in 0..500 { m.escrever(b"linha\n") } let mut n = 0; m.ultimas(100, |_| n += 1); assert_eq!(n, TL);
        m.limpar(); let mut n = 0; m.ultimas(5, |_| n += 1); assert_eq!(n, 0);
    }
}
