//! App ajustes: papel de parede e estilo do fundo. Quem aplica e grava a escolha e o desktop (recebe `Efeito::Papel` / `Efeito::Solido`).
#![cfg_attr(not(test), no_std)]

/// Papeis de parede: (nome, cor do topo, cor da base, arquivo .ppm terminado em 0; vazio = so degrade).
pub const PAPEIS: [(&str, u32, u32, &[u8]); 12] = [
    ("Padrao", 0x4a8fb5, 0x15384f, b"/home/live/wallpaper.ppm\0"), ("Montanha", 0x7d8da3, 0x2a3442, b"/home/live/wallpaper-montanha.ppm\0"),
    ("Nebulosa", 0x9a5fc0, 0x25103f, b"/home/live/wallpaper-nebulosa.ppm\0"), ("Via Lactea", 0x2a3a66, 0x06091a, b"/home/live/wallpaper-via-lactea.ppm\0"),
    ("Janelas", 0x2f86d6, 0x0a3b78, b""), ("Oceano", 0x1f9fb0, 0x063a4a, b""), ("Floresta", 0x4fa56a, 0x10382a, b""), ("Entardecer", 0xe8935a, 0x5a2347, b""),
    ("Ameixa", 0x8b5fc0, 0x2a1450, b""), ("Grafite", 0x6a7380, 0x15181d, b""), ("Rosa", 0xe07aa0, 0x5a1d3c, b""), ("Noite", 0x16202c, 0x0b1017, b"")];

/// Papel (0..PAPEIS.len()) sob o ponto (rx, ry) da area cliente.
pub fn papel_em(rx: i32, ry: i32) -> Option<usize> {
    (0..PAPEIS.len()).find(|&k| { let (x, y) = (10 + (k % 4) as i32 * 100, 30 + (k / 4) as i32 * 76); rx >= x && rx < x + 90 && ry >= y && ry < y + 52 })
}
/// `true` se (rx, ry) esta no botao de estilo (degrade / cor solida).
pub fn no_estilo(rx: i32, ry: i32) -> bool { rx >= 10 && rx < 210 && ry >= 262 && ry < 286 }

#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, tela::Tela};
#[cfg(target_arch = "x86")]
pub struct Ajustes { pub pap: usize, pub solido: bool }
#[cfg(target_arch = "x86")]
impl Ajustes { pub fn novo(pap: usize, solido: bool) -> Self { Ajustes { pap, solido } } }
#[cfg(target_arch = "x86")]
impl Aplicativo for Ajustes {
    fn titulo(&self) -> &'static str { "Ajustes" }
    fn tamanho(&self) -> (i32, i32) { (440, 330) }
    fn desenhar(&self, t: &mut Tela, a: Area, c: &Ctx) {
        let Area { x, y, w, h } = a;
        t.rect(x, y, w, h, 0x222c3a); t.texto(x + 10, y + 8, "Plano de fundo", 0xffffff);
        for (k, p) in PAPEIS.iter().enumerate() {
            let (px, py) = (x + 10 + k % 4 * 100, y + 30 + k / 4 * 76);
            if self.pap == k { t.rect(px - 2, py - 2, 94, 56, 0xffffff) }
            t.degrade(px, py, 90, 52, p.1, p.2); t.texto(px + 45 - p.0.len() * 4, py + 56, p.0, 0xdde3ea);
        }
        t.rect(x + 10, y + 262, 200, 24, c.acc); t.texto(x + 18, y + 266, if self.solido { "Estilo: cor solida" } else { "Estilo: degrade" }, 0xffffff);
    }
    fn clique(&mut self, rx: i32, ry: i32, _cw: i32, _ch: i32) -> Efeito {
        if let Some(k) = papel_em(rx, ry) { self.pap = k; return Efeito::Papel(k) }
        if no_estilo(rx, ry) { self.solido = !self.solido; return Efeito::Solido(self.solido) }
        Efeito::Nada
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn papeis_e_estilo() {
        assert_eq!(papel_em(12, 32), Some(0)); assert_eq!(papel_em(112, 32), Some(1)); assert_eq!(papel_em(12, 108), Some(4)); assert_eq!(papel_em(310, 184), Some(11));
        assert_eq!(papel_em(105, 32), None); assert_eq!(papel_em(5, 5), None);
        assert!(no_estilo(10, 262) && no_estilo(209, 285) && !no_estilo(210, 262) && !no_estilo(10, 286));
    }
}
