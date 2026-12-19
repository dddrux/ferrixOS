//! App notas: logica pura (testavel no PC) + interface `Aplicativo` para o rdesk.
#![cfg_attr(not(test), no_std)]

// ---------------------------------------------------------------- Notas
pub const NMAX: usize = 4096;
pub struct Editor { pub b: [u8; NMAX], pub n: usize, pub sujo: bool }
impl Editor {
    pub const fn novo() -> Editor { Editor { b: [0; NMAX], n: 0, sujo: false } }
    pub fn texto(&self) -> &[u8] { &self.b[..self.n] }
    pub fn tecla(&mut self, c: u8) {
        match c {
            8 => if self.n > 0 { self.n -= 1; self.sujo = true },
            9 => for _ in 0..4 { self.por(b' ') },
            10 | 32..=126 => self.por(c),
            _ => {}
        }
    }
    fn por(&mut self, c: u8) { if self.n + 1 < NMAX { self.b[self.n] = c; self.n += 1; self.sujo = true } }
    /// Carrega um arquivo: tudo vira ASCII (o resto vira '?'), sem '\r'.
    pub fn carregar(&mut self, d: &[u8]) {
        self.n = 0;
        for &c in d { if self.n + 1 >= NMAX { break } match c { b'\r' => {} b'\n' => self.por(b'\n'), b'\t' => self.por(b' '), 32..=126 => self.por(c), _ => self.por(b'?') } }
        self.sujo = false;
    }
    /// Chama `f` para cada linha de tela (quebra em `cols` colunas). A ultima linha e a do cursor.
    pub fn quebrar(&self, cols: usize, mut f: impl FnMut(&str)) {
        let cols = cols.max(1);
        for seg in self.texto().split(|&c| c == b'\n') {
            if seg.is_empty() { f(""); continue }
            for p in seg.chunks(cols) { f(core::str::from_utf8(p).unwrap_or("?")) }
        }
    }
}

// ---------------------------------------------------------------- interface grafica (so no Ferrix, nao entra nos testes do PC)
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, tela::Tela};
#[cfg(target_arch = "x86")]
pub const ARQUIVO_PADRAO: &[u8] = b"/home/live/notas.txt\0";
#[cfg(target_arch = "x86")]
pub struct Notas { e: Editor, p: [u8; 128] }
#[cfg(target_arch = "x86")]
impl Notas {
    /// abre (e le, se existir) o arquivo `caminho`, terminado em 0
    pub fn abrir(caminho: &[u8]) -> Self {
        let mut e = Editor::novo(); let mut b = [0u8; NMAX]; let n = libferrix::sys::ler(caminho, &mut b); if n > 0 { e.carregar(&b[..n]) }
        let mut p = [0u8; 128]; let l = caminho.len().min(127); p[..l].copy_from_slice(&caminho[..l]); Notas { e, p }
    }
}
#[cfg(target_arch = "x86")]
impl Aplicativo for Notas {
    fn titulo(&self) -> &'static str { "Notas" }
    fn tamanho(&self) -> (i32, i32) { (480, 320) }
    fn desenhar(&self, t: &mut Tela, a: Area, c: &Ctx) {
        let Area { x, y, w, h } = a; let e = &self.e;
        let (cols, rows) = ((w - 12) / 8, (h - 26) / 16);
        let mut tot = 0usize; e.quebrar(cols, |_| tot += 1);
        let ini = tot.saturating_sub(rows); let mut k = 0usize;
        e.quebrar(cols, |s| {
            if k >= ini && k - ini < rows { let yy = y + 6 + (k - ini) * 16; t.texto(x + 6, yy, s, 0xe0e8f0); if k + 1 == tot { t.texto(x + 6 + 8 * s.len(), yy, "_", c.claro) } }
            k += 1;
        });
        t.rect(x, y + h - 20, w, 20, 0x14181e);
        t.texto(x + 6, y + h - 18, if e.sujo { "Ctrl+S salva *" } else { "Ctrl+S salva" }, 0x8fa0b0);
    }
    fn tecla(&mut self, cd: u16, shift: bool, ctrl: bool) -> Efeito {
        if ctrl {
            if cd == 31 { // Ctrl+S
                let n = self.p.iter().position(|&c| c == 0).unwrap_or(127);
                if libferrix::sys::gravar(&self.p[..n + 1], self.e.texto(), 0x241) { self.e.sujo = false }
                return Efeito::Mudou
            }
            return Efeito::Nada
        }
        match libferrix::apps::tecla(cd, shift) { Some(k) => { self.e.tecla(k); Efeito::Mudou } None => Efeito::Nada }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn notas() {
        let mut e = Editor::novo(); for c in b"ola\nmundo" { e.tecla(*c) } e.tecla(8); assert_eq!(e.texto(), b"ola\nmund");
        let mut v = Vec::new(); e.quebrar(3, |s| v.push(s.to_string())); assert_eq!(v, ["ola", "mun", "d"]);
        e.carregar(b"a\r\n\xc3\xa9\tb\n"); assert_eq!(e.texto(), b"a\n?? b\n"); let mut n = 0; e.quebrar(10, |_| n += 1); assert_eq!(n, 3);
        for _ in 0..NMAX * 2 { e.tecla(b'x') } assert!(e.n < NMAX);
    }
}
