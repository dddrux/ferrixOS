//! Liga o MAC e escuta os canais 1, 6 e 11 (main.c e pio.c do Linux 6.6). So detecta e descarta quadros; nao transmite.
use crate::b43::{shm_w16, Hw};
use crate::ginit::{troca, G};

const MACCTL: usize = 0x120; const IRQ_REASON: usize = 0x128; const TSF_LOW: usize = 0x180; const HW_RADIO: usize = 0x158;
const RXCTL: usize = 0x238; const RXDATA: usize = 0x23C; // PIO11_BASE0 + 0x38 (core rev >= 11)
const TMSLOW: usize = 0xF98; const IDHIGH: usize = 0xFFC;
const ENABLED: u32 = 1; const INFRA: u32 = 0x2_0000; const BEACPROMISC: u32 = 0x10_0000; const PROMISC: u32 = 0x100_0000;
const HWPS: u32 = 0x200_0000; const AWAKE: u32 = 0x400_0000; const DISCPMQ: u32 = 0x4000_0000;
const FRAMERDY: u32 = 1; const DATARDY: u32 = 2;

/// Resultado da escuta: chave fisica do radio, avanco do TSF (us), quadros por canal e tamanho do primeiro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Escuta { pub radio_hw: bool, pub tsf_us: u32, pub quadros: [u16; 3], pub primeiro_len: u16 }

/// Configuracao do MAC feita pelo b43_chip_init / b43_adjust_opmode / core_init.
fn configura<H: Hw>(h: &mut H) {
    let t = h.r32(TMSLOW); h.w32(TMSLOW, t | 0x10_0000); h.r32(TMSLOW); // MACPHYCLKEN
    let id = h.r32(IDHIGH); shm_w16(h, 0x16, ((id & 0xF) | (id & 0x7000) >> 8) as u16); // WLCOREREV
    h.w32(0x100, 0x0100_0000);
    shm_w16(h, 0x74, 0); // PRMAXTIME
    h.w16(0x612, 50); // CFP pre-TBTT
    h.w32(0x188, 0x8000_0000); h.w32(0x18C, 0x0200_0000);
    h.w32(IRQ_REASON, 0x4000);
    let c = h.r32(MACCTL); h.w32(MACCTL, c & !HWPS | INFRA | BEACPROMISC | PROMISC | AWAKE | DISCPMQ);
}

/// Se houver um quadro na fila PIO, devolve o tamanho (0 = sem dados) e o descarta.
fn quadro<H: Hw>(h: &mut H) -> Option<u16> {
    if h.r32(RXCTL) & FRAMERDY == 0 { return None }
    h.w32(RXCTL, FRAMERDY);
    for _ in 0..10 {
        if h.r32(RXCTL) & DATARDY != 0 {
            let len = h.r32(RXDATA) as u16; // rxhdr.frame_len
            h.w32(RXCTL, DATARDY); // descarta o resto
            return Some(len);
        }
        h.delay_us(10);
    }
    Some(0)
}

pub fn escutar<H: Hw>(h: &mut H, g: &G) -> Escuta {
    let radio_hw = h.r32(HW_RADIO) & 0x1_0000 == 0;
    configura(h);
    let (mut quadros, mut primeiro_len) = ([0u16; 3], 0);
    let t0 = h.r32(TSF_LOW);
    for (i, ch) in [1u8, 6, 11].into_iter().enumerate() {
        troca(h, g, ch, true); h.delay_us(1000);
        let c = h.r32(MACCTL); h.w32(MACCTL, c | ENABLED);
        h.w32(IRQ_REASON, 1); h.r32(MACCTL);
        for _ in 0..400 { // ~400 ms: cerca de 4 beacons
            if let Some(len) = quadro(h) { quadros[i] = quadros[i].saturating_add(1); if primeiro_len == 0 { primeiro_len = len } }
            h.delay_us(1000);
        }
        let c = h.r32(MACCTL); h.w32(MACCTL, c & !ENABLED); h.delay_us(1000);
    }
    Escuta { radio_hw, tsf_us: h.r32(TSF_LOW).wrapping_sub(t0), quadros, primeiro_len }
}

#[cfg(test)] mod tests {
    use super::*;
    #[derive(Default)] struct F { fila: u32, ctl: u32, macctl: u32 }
    impl Hw for F {
        fn r16(&mut self, _: usize) -> u16 { 0 }
        fn r32(&mut self, o: usize) -> u32 { match o { RXCTL => self.ctl | (self.fila > 0) as u32, RXDATA => 128, MACCTL => self.macctl, _ => 0 } }
        fn w16(&mut self, _: usize, _: u16) {}
        fn w32(&mut self, o: usize, v: u32) { match o { RXCTL if v == FRAMERDY => self.ctl = DATARDY, RXCTL => { self.ctl = 0; self.fila -= 1 } MACCTL => self.macctl = v, _ => {} } }
        fn cfg_r32(&mut self, _: u8) -> u32 { 0 }
        fn cfg_w32(&mut self, _: u8, _: u32) {}
        fn delay_us(&mut self, _: u32) {}
    }
    #[test] fn conta_quadros_e_desliga_o_mac() {
        let mut f = F { fila: 2, ..F::default() };
        let e = escutar(&mut f, &G::novo(9, 4, 2, 0));
        assert_eq!((e.quadros, e.primeiro_len, e.radio_hw), ([2, 0, 0], 128, true));
        assert!(f.macctl & ENABLED == 0 && f.macctl & BEACPROMISC != 0);
    }
}
