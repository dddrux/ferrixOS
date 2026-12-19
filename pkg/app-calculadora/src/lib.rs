//! App calculadora: logica pura (testavel no PC) + interface `Aplicativo` para o rdesk.
#![cfg_attr(not(test), no_std)]

// ---------------------------------------------------------------- Calculadora (ponto fixo, 3 casas)
pub const CALC: [[u8; 4]; 5] = [*b"C</*", *b"789-", *b"456+", *b"123=", *b"0.  "];
/// Tecla sob (x,y), relativos a area cliente de tamanho w x h (visor de 36 px no topo); a grade so existe se h >= 130.
pub fn calc_cell(x: i32, y: i32, w: i32, h: i32) -> Option<u8> {
    if h < 130 || x < 0 || y < 36 || x >= w || y >= h { return None }
    let (cw, ch) = (w / 4, (h - 36) / 5); if cw == 0 || ch == 0 { return None }
    let (c, r) = ((x / cw) as usize, ((y - 36) / ch) as usize);
    if c < 4 && r < 5 && CALC[r][c] != b' ' { Some(CALC[r][c]) } else { None }
}
#[derive(Clone, Copy)]
pub struct Calc { acc: i64, ent: i64, dec: i8, op: u8, novo: bool, erro: bool } // valores x1000; dec = casas digitadas (-1 sem ponto)
impl Calc {
    pub const fn nova() -> Calc { Calc { acc: 0, ent: 0, dec: -1, op: 0, novo: true, erro: false } }
    fn aplicar(&mut self) {
        let (a, b) = (self.acc, self.ent);
        let r = match self.op { b'+' => a.checked_add(b), b'-' => a.checked_sub(b), b'*' => a.checked_mul(b).map(|v| v / 1000), b'/' if b != 0 => a.checked_mul(1000).map(|v| v / b), b'/' => None, _ => Some(b) };
        match r { Some(v) => self.acc = v, None => { self.erro = true; self.acc = 0 } }
    }
    pub fn tecla(&mut self, c: u8) {
        if self.erro && c != b'c' && c != b'C' { return }
        match c {
            b'0'..=b'9' => {
                let d = (c - b'0') as i64;
                if self.novo { self.ent = 0; self.dec = -1; self.novo = false }
                if self.dec < 0 { if self.ent < 1_000_000_000 { self.ent = self.ent * 10 + d * 1000 } }
                else if self.dec < 3 { self.ent += d * [100, 10, 1][self.dec as usize]; self.dec += 1 }
            }
            b'.' | b',' => { if self.novo { self.ent = 0; self.novo = false; self.dec = -1 } if self.dec < 0 { self.dec = 0 } }
            b'+' | b'-' | b'*' | b'/' => { if self.op == 0 { self.acc = self.ent } else if !self.novo { self.aplicar() } self.ent = self.acc; self.op = c; self.novo = true }
            b'=' | 10 => { if self.op != 0 && !self.novo { self.aplicar() } else if self.op == 0 { self.acc = self.ent } self.ent = self.acc; self.op = 0; self.novo = true }
            8 | b'<' => if !self.novo {
                if self.dec < 0 { self.ent = self.ent / 10 / 1000 * 1000 }
                else if self.dec == 0 { self.dec = -1 }
                else { let u = [100, 10, 1][self.dec as usize - 1] * 10; self.ent = self.ent / u * u; self.dec -= 1 }
            },
            b'c' | b'C' => *self = Calc::nova(),
            _ => {}
        }
    }
    /// Texto do visor; devolve o tamanho.
    pub fn visor(&self, o: &mut [u8; 24]) -> usize {
        if self.erro { o[..4].copy_from_slice(b"Erro"); return 4 }
        let v = self.ent; let (mut n, a) = (0, v.unsigned_abs());
        if v < 0 { o[0] = b'-'; n = 1 }
        let mut t = [0u8; 20]; let (mut k, mut q) = (0, a / 1000);
        loop { t[k] = b'0' + (q % 10) as u8; q /= 10; k += 1; if q == 0 { break } }
        while k > 0 { k -= 1; o[n] = t[k]; n += 1 }
        let fr = (a % 1000) as usize; let f = [b'0' + (fr / 100) as u8, b'0' + (fr / 10 % 10) as u8, b'0' + (fr % 10) as u8];
        let casas = if !self.novo && self.dec >= 0 { Some(self.dec as usize) } else if fr != 0 { Some(if fr % 10 != 0 { 3 } else if fr % 100 != 0 { 2 } else { 1 }) } else { None };
        if let Some(c) = casas { o[n] = b'.'; n += 1; o[n..n + c].copy_from_slice(&f[..c]); n += c }
        n
    }
}

// ---------------------------------------------------------------- interface grafica (so no Ferrix, nao entra nos testes do PC)
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, tela::Tela};
#[cfg(target_arch = "x86")]
pub struct Calculadora { pub c: Calc }
#[cfg(target_arch = "x86")]
impl Calculadora { pub fn nova() -> Self { Calculadora { c: Calc::nova() } } }
#[cfg(target_arch = "x86")]
impl Aplicativo for Calculadora {
    fn titulo(&self) -> &'static str { "Calculadora" }
    fn tamanho(&self) -> (i32, i32) { (240, 320) }
    fn desenhar(&self, t: &mut Tela, a: Area, cx: &Ctx) {
        let Area { x, y, w, h } = a;
        let mut b = [0u8; 24]; let n = self.c.visor(&mut b);
        t.rect(x + 6, y + 6, w - 12, 26, 0x0b1017);
        t.texto((x + w - 12).saturating_sub(8 * n).max(x + 6), y + 11, core::str::from_utf8(&b[..n]).unwrap_or("?"), 0xffffff);
        if h >= 130 {
            let (kw, kh) = (w / 4, (h - 36) / 5);
            for rw in 0..5 { for cl in 0..4 {
                let k = CALC[rw][cl]; if k == b' ' { continue }
                let (bx, by) = (x + cl * kw + 2, y + 36 + rw * kh + 2);
                let cor = if matches!(k, b'+' | b'-' | b'*' | b'/') { cx.acc } else if k == b'C' || k == b'<' { 0x6a3a3a } else { 0x2a3340 };
                t.rect(bx, by, kw - 4, kh - 4, cor);
                let s = [k]; t.texto(bx + kw / 2 - 6, by + kh / 2 - 8, core::str::from_utf8(&s).unwrap_or("?"), 0xffffff);
            } }
        }
    }
    fn tecla(&mut self, cd: u16, shift: bool, ctrl: bool) -> Efeito {
        if ctrl { return Efeito::Nada }
        match libferrix::apps::tecla(cd, shift) { Some(k) => { self.c.tecla(k); Efeito::Mudou } None => Efeito::Nada }
    }
    fn clique(&mut self, rx: i32, ry: i32, cw: i32, ch: i32) -> Efeito {
        match calc_cell(rx, ry, cw, ch) { Some(k) => { self.c.tecla(k); Efeito::Mudou } None => Efeito::Nada }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    fn calc(s: &str) -> Calc { let mut c = Calc::nova(); for b in s.bytes() { c.tecla(b) } c }
    fn vis(c: &Calc) -> String { let mut o = [0u8; 24]; let n = c.visor(&mut o); String::from_utf8(o[..n].to_vec()).unwrap() }
    #[test] fn calculadora() {
        assert_eq!(vis(&calc("12+30=")), "42"); assert_eq!(vis(&calc("1/3=")), "0.333"); assert_eq!(vis(&calc("7/0=")), "Erro");
        assert_eq!(vis(&calc("1.5*2=")), "3"); assert_eq!(vis(&calc("5-8=")), "-3"); assert_eq!(vis(&calc("2+3*4=")), "20"); // esquerda para a direita
        assert_eq!(vis(&calc("5.")), "5."); assert_eq!(vis(&calc("5.25")), "5.25"); assert_eq!(vis(&calc("123<<")), "1");
        assert_eq!(vis(&calc("1.25<")), "1.2"); assert_eq!(vis(&calc("9*9=C")), "0"); assert_eq!(vis(&calc("5+=")), "5"); assert_eq!(vis(&calc("2+2=+3=")), "7");
        assert_eq!(vis(&calc("7/0=C8")), "8");
        let mut c = Calc::nova(); for _ in 0..30 { c.tecla(b'9') } for _ in 0..5 { c.tecla(b'*'); c.tecla(b'9') } c.tecla(b'='); let _ = vis(&c); // estouro nao da panico
        assert_eq!(calc_cell(5, 40, 200, 200), Some(b'C')); assert_eq!(calc_cell(195, 40, 200, 200), Some(b'*')); assert_eq!(calc_cell(5, 10, 200, 200), None);
        assert_eq!(calc_cell(150, 195, 200, 200), None); assert_eq!(calc_cell(5, 40, 200, 100), None);
    }
}
