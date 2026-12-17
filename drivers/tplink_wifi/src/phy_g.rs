//! PHY G (802.11b/g) do BCM4311: acesso indireto a registradores do PHY e do radio 2050 e troca de canal 2,4 GHz.
//! Conforme phy_common.c / phy_g.c do Linux 6.6. Ainda NAO ha init do PHY (initb6/inita/LO/NRSSI): vem nos proximos patches.
use crate::b43::{shm_r16, shm_w16, Hw};

const CHANNEL: usize = 0x3F0; const CHANNEL_EXT: usize = 0x3F4; const RADIO_CTL: usize = 0x3F6; const RADIO_LO: usize = 0x3FA;
const PHY_CTL: usize = 0x3FC; const PHY_DATA: usize = 0x3FE;
const HOSTF1: u32 = 0x5E; const HF_ACPR: u16 = 0x80;
/// Codigo de frequencia do canal 1..=14 (tabela do Linux: 2412 + 5*(n-1) MHz, o 14 em 2484).
const CODIGOS: [u8; 14] = [12, 17, 22, 27, 32, 37, 42, 47, 52, 57, 62, 67, 72, 84];

pub fn phy_r<H: Hw>(h: &mut H, reg: u16) -> u16 { h.w16(PHY_CTL, reg); h.r16(PHY_DATA) }
pub fn phy_w<H: Hw>(h: &mut H, reg: u16, v: u16) { h.w16(PHY_CTL, reg); h.w16(PHY_DATA, v) }
pub fn phy_maskset<H: Hw>(h: &mut H, reg: u16, mask: u16, set: u16) { let v = phy_r(h, reg); phy_w(h, reg, v & mask | set) }
pub fn phy_set<H: Hw>(h: &mut H, reg: u16, set: u16) { phy_maskset(h, reg, 0xFFFF, set) }
/// Radio: o PHY G exige o bit 0x80 no endereco para LER (o registrador 1 e de 32 bits: use o ID do `b43`).
pub fn radio_r<H: Hw>(h: &mut H, reg: u16) -> u16 { h.w16(RADIO_CTL, reg | 0x80); h.r16(RADIO_LO) }
pub fn radio_w<H: Hw>(h: &mut H, reg: u16, v: u16) { h.w16(RADIO_CTL, reg); h.w16(RADIO_LO, v) }
pub fn radio_maskset<H: Hw>(h: &mut H, reg: u16, mask: u16, set: u16) { let v = radio_r(h, reg); radio_w(h, reg, v & mask | set) }

/// So o registrador de frequencia.
pub fn freq<H: Hw>(h: &mut H, ch: u8) { h.w16(CHANNEL, CODIGOS[ch as usize - 1] as u16) }

/// Sintoniza o canal 1..=14. `japao`: pais Japao (o canal 14 la nao usa o ajuste ACPR). Devolve false se o canal for invalido.
pub fn canal<H: Hw>(h: &mut H, ch: u8, japao: bool) -> bool {
    if !(1..=14).contains(&ch) { return false }
    freq(h, ch);
    let ext = h.r16(CHANNEL_EXT);
    if ch == 14 {
        let hf = shm_r16(h, HOSTF1);
        shm_w16(h, HOSTF1, if japao { hf & !HF_ACPR } else { hf | HF_ACPR });
        h.w16(CHANNEL_EXT, ext | 1 << 11);
    } else { h.w16(CHANNEL_EXT, ext & 0xF7BF) }
    true
}

/// Leituras de sanidade para o log: versao do PHY OFDM (reg 0x400) e o que ficou no registrador de canal apos 1, 6 e 11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sonda { pub ofdm_ver: u16, pub canais: [u16; 3] }
pub fn sonda<H: Hw>(h: &mut H) -> Sonda {
    let ofdm_ver = phy_r(h, 0x400);
    let mut canais = [0; 3];
    for (i, ch) in [1u8, 6, 11].into_iter().enumerate() { canal(h, ch, false); h.delay_us(1000); canais[i] = h.r16(CHANNEL); }
    Sonda { ofdm_ver, canais }
}

#[cfg(test)] mod tests {
    use super::*;
    use std::collections::HashMap;
    #[derive(Default)] struct M { r: HashMap<usize, u16>, esc: Vec<(usize, u16)> }
    impl Hw for M {
        fn r16(&mut self, o: usize) -> u16 { *self.r.get(&o).unwrap_or(&0) }
        fn r32(&mut self, _: usize) -> u32 { 0 }
        fn w16(&mut self, o: usize, v: u16) { self.r.insert(o, v); self.esc.push((o, v)) }
        fn w32(&mut self, _: usize, _: u32) {}
        fn cfg_r32(&mut self, _: u8) -> u32 { 0 }
        fn cfg_w32(&mut self, _: u8, _: u32) {}
        fn delay_us(&mut self, _: u32) {}
    }
    #[test] fn canais_e_acesso_indireto() {
        let mut m = M::default();
        assert!(canal(&mut m, 6, false)); assert_eq!(m.r[&CHANNEL], 37);
        m.r.insert(CHANNEL_EXT, 0xFFFF); canal(&mut m, 1, false); assert_eq!(m.r[&CHANNEL_EXT], 0xF7BF);
        assert!(!canal(&mut m, 15, false) && !canal(&mut m, 0, false));
        canal(&mut m, 14, false); assert_eq!((m.r[&CHANNEL], m.r[&CHANNEL_EXT] & 0x800), (84, 0x800)); assert_eq!(m.r[&0x166] & HF_ACPR, HF_ACPR);
        canal(&mut m, 14, true); assert_eq!(m.r[&0x166] & HF_ACPR, 0);
        let mut m = M::default(); radio_w(&mut m, 0x7A, 5); radio_r(&mut m, 0x7A);
        assert_eq!(m.esc, [(RADIO_CTL, 0x7A), (RADIO_LO, 5), (RADIO_CTL, 0xFA)]);
        let mut m = M::default(); m.r.insert(PHY_DATA, 0x00F0); phy_maskset(&mut m, 0x42B, 0xFF00, 0x0003);
        assert_eq!(m.esc, [(PHY_CTL, 0x42B), (PHY_CTL, 0x42B), (PHY_DATA, 3)]);
    }
}
