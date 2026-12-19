//! Janela do GBA no rdesk (estilo mGBA): abre vazia (fundo preto + o console). "Abrir ROM..." (ou a tecla O) abre o Arquivos;
//! duplo clique numa `.gba` la (ou em qualquer lugar do Arquivos) roda `gba CAMINHO` em tela cheia (ver `Efeito::AbrirRom` no rdesk).
#![cfg_attr(not(test), no_std)]
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, icones::ids as ic, tela::Tela};

#[cfg(target_arch = "x86")]
const TB: usize = 30;
#[cfg(target_arch = "x86")]
pub struct JanelaGba;
#[cfg(target_arch = "x86")]
impl JanelaGba { pub fn novo() -> Self { JanelaGba } }
#[cfg(target_arch = "x86")]
impl Aplicativo for JanelaGba {
    fn titulo(&self) -> &'static str { "GBA" }
    fn tamanho(&self) -> (i32, i32) { (480, 360) }
    fn desenhar(&self, t: &mut Tela, a: Area, _c: &Ctx) {
        let Area { x, y, w, h } = a; t.rect(x, y, w, h, 0x000000);
        t.degrade(x, y, w, TB, 0x2a3544, 0x1c2530); t.rect(x, y + TB - 1, w, 1, 0x0c1016);
        t.icone(ic::ABRIR, 22, x + 6, y + 4); t.texto(x + 34, y + 7, "Abrir ROM...", 0xdde3ea);
        let cy = y + TB + h.saturating_sub(TB) / 2;
        t.icone(ic::GBA, 128, x + w.saturating_sub(128) / 2, cy.saturating_sub(84));
        for (k, m) in ["Nenhuma ROM carregada", "O = abrir  |  duplo clique numa .gba nos Arquivos"].iter().enumerate() {
            t.texto(x + w.saturating_sub(m.len() * 8) / 2, cy + 56 + 20 * k, m, if k == 0 { 0xdde3ea } else { 0x8a929e });
        }
    }
    fn tecla(&mut self, cd: u16, _shift: bool, _ctrl: bool) -> Efeito { if cd == 24 { Efeito::AbrirArquivos } else { Efeito::Nada } } // O
    fn clique(&mut self, rx: i32, ry: i32, _cw: i32, _ch: i32) -> Efeito { if ry < TB as i32 && rx < 132 { Efeito::AbrirArquivos } else { Efeito::Nada } }
}
