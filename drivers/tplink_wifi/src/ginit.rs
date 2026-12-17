//! Init do PHY G (BCM4311, PHY G + radio 2050 rev 2), conforme phy_g.c do Linux 6.6.
//! Parcial: faltam as calibracoes do LO e NRSSI e o controle de potencia. So o radio 2050 rev 2 e suportado.
use crate::b43::{shm_w16, Hw};
use crate::phy_g::{canal, freq, phy_maskset, phy_r, phy_set, phy_w, radio_maskset, radio_r, radio_w};

const PHY_RADIO: usize = 0x3E2; const PHY0: usize = 0x3E6; const CHANNEL_EXT: usize = 0x3F4;
const PGACTL: u16 = 0x15; const CCKBB: u16 = 0x01; const LO_LEAKAGE: u16 = 0x2D; const SYNCCTL: u16 = 0x35; const DACCTL: u16 = 0x60;
const CLASSCTL: u16 = 0x802; const LO_MASK: u16 = 0x80F; const LO_CTL: u16 = 0x810; const RFOVER: u16 = 0x811; const RFOVERVAL: u16 = 0x812;
const ANAOVER: u16 = 0x814; const ANAOVERVAL: u16 = 0x815; const CRS0: u16 = 0x429;

/// Estado do PHY G. `canal`: canal atual (o padrao do Linux e 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct G { pub phy_rev: u8, pub analog: u8, pub radio_rev: u8, pub bfl: u32, pub canal: u8, pub bbatt: u8, pub rfatt: u8, pub tx_control: u8, pub max_lb_gain: i32, pub trsw_rx_gain: u16, pub initval: u16, pub lb_limite: bool }

impl G {
    /// Atenuacoes padrao do Linux para radio 2050 em placa que nao e Broadcom de referencia (HP: 103c).
    pub fn novo(phy_rev: u8, analog: u8, radio_rev: u8, bfl: u32) -> G {
        let rfatt = match radio_rev { 0 => 5, 1 => 1, 2 => 3, 4 | 5 => 1, 8 => 0xA, _ => 5 };
        let txc: u16 = match radio_rev { 1 => 0x30, 0..=5 => 0x20, 8 => 0x10, _ => 0 };
        // o Linux guarda `default_tx_control << 4` num u8: trunca (fiel ao original)
        G { phy_rev, analog, radio_rev, bfl, canal: 1, bbatt: if radio_rev < 6 { 0 } else { 2 }, rfatt, tx_control: (txc << 4) as u8, max_lb_gain: 0, trsw_rx_gain: 0, initval: 0xFFFF, lb_limite: false }
    }
}

fn pm<H: Hw>(h: &mut H, reg: u16, mask: u16) { phy_maskset(h, reg, mask, 0) }
fn rs<H: Hw>(h: &mut H, reg: u16, set: u16) { radio_maskset(h, reg, 0xFFFF, set) }
fn rm<H: Hw>(h: &mut H, reg: u16, mask: u16) { radio_maskset(h, reg, mask, 0) }

/// Workaround da sintese (radio rev < 6): passa por outro canal antes do destino.
fn synth_pu<H: Hw>(h: &mut H, g: &G, ch: u8) {
    if g.radio_rev >= 6 { return }
    freq(h, if ch <= 10 { ch + 4 } else { 1 }); h.delay_us(1000);
}
pub(crate) fn troca<H: Hw>(h: &mut H, g: &G, ch: u8, sp: bool) { if sp { synth_pu(h, g, ch) } canal(h, ch, false); }

fn radio_liga<H: Hw>(h: &mut H, g: &G) {
    phy_w(h, 0x15, 0x8000); phy_w(h, 0x15, 0xCC00); phy_w(h, 0x15, 0x00C0);
    troca(h, g, 6, true); troca(h, g, g.canal, false);
}

fn atenuacao_bb<H: Hw>(h: &mut H, g: &G, bb: u16) {
    if g.analog == 0 { let v = h.r16(PHY0); h.w16(PHY0, v & 0xFFF0 | bb) }
    else if g.analog > 1 { phy_maskset(h, DACCTL, 0xFFC3, bb << 2) }
    else { phy_maskset(h, DACCTL, 0xFF87, bb << 3) }
}

/// b43_set_txpower_g sem `lo_g_adjust` (LO ainda nao calibrado).
fn txpower<H: Hw>(h: &mut H, g: &G) {
    let (rf, txc) = (g.rfatt as u16, g.tx_control as u16);
    atenuacao_bb(h, g, g.bbatt as u16);
    shm_w16(h, 0x64, rf);
    if g.radio_rev == 8 { radio_w(h, 0x43, rf & 0xF | txc & 0x70) }
    else { radio_maskset(h, 0x43, 0xFFF0, rf & 0xF); radio_maskset(h, 0x52, 0xFF8F, txc & 0x70) }
    if g.phy_rev >= 2 && g.radio_rev == 8 { radio_w(h, 0x52, 0) } else { radio_maskset(h, 0x52, 0xFFF0, 0) }
}

fn initb6<H: Hw>(h: &mut H, g: &G) {
    phy_w(h, 0x3E, 0x817A); rs(h, 0x7A, 0x58);
    let mut val: u16 = 0x1E1F;
    for off in 0x88..0x98 { phy_w(h, off, val); val = val.wrapping_sub(0x202); }
    val = 0x3E3F;
    for off in 0x98..0xA8 { phy_w(h, off, val); val = val.wrapping_sub(0x202); }
    val = 0x2120;
    for off in 0xA8..0xC8 { phy_w(h, off, val & 0x3F3F); val = val.wrapping_add(0x202); }
    rs(h, 0x7A, 0x20); rs(h, 0x51, 0x04);
    phy_set(h, 0x802, 0x100); phy_set(h, 0x42B, 0x2000); phy_w(h, 0x5B, 0); phy_w(h, 0x5C, 0);
    troca(h, g, if g.canal >= 8 { 1 } else { 13 }, false);
    radio_w(h, 0x50, 0x20); radio_w(h, 0x50, 0x23); h.delay_us(40);
    rs(h, 0x7C, 2); radio_w(h, 0x50, 0x20);
    radio_w(h, 0x50, 0x20); radio_w(h, 0x5A, 0x70); radio_w(h, 0x5B, 0x7B); radio_w(h, 0x5C, 0xB0);
    radio_maskset(h, 0x7A, 0x00F8, 0x0007);
    troca(h, g, g.canal, false);
    phy_w(h, 0x14, 0x200); phy_w(h, 0x2A, 0x8AC0); phy_w(h, 0x38, 0x668);
    txpower(h, g);
    radio_w(h, 0x5D, 0x0D);
    if g.analog == 4 { h.w16(0x3E4, 9); pm(h, 0x61, 0x0FFF) } else { phy_maskset(h, 2, 0xFFC0, 4) }
    h.w16(PHY0, 0);
}

const fn lpd(l: u16, p: u16, d: u16) -> u16 { l << 2 | p << 1 | d }

/// radio2050_rfover_val (gmode e loopback gain sempre verdadeiros neste PHY).
fn rfover_val(g: &G, reg: u16, l: u16) -> u16 {
    let ext = g.phy_rev >= 7 && g.bfl & 0x1000 != 0; // B43_BFL_EXTLNA
    let mut m = g.max_lb_gain + if g.radio_rev == 8 { 0x3E } else { 0x26 };
    let mut extlna: u16 = if m >= 0x46 { m -= 0x46; 0x3000 } else if m >= 0x3A { m -= 0x3A; 0x1000 } else if m >= 0x2E { m -= 0x2E; 0x2000 } else { m -= 0x10; 0 };
    let mut i: u16 = 0;
    while i < 16 { m -= i as i32 * 6; if m < 6 { break } i += 1 }
    if reg == RFOVER { return if ext { 0x9B3 } else { 0x1B3 } }
    if reg != RFOVERVAL { return 0 }
    if ext && extlna != 0 { extlna |= 0x8000 }
    extlna |= i << 8;
    match (ext, l) {
        (false, x) if x == lpd(0, 1, 1) => 0x0F92,
        (false, x) if x == lpd(0, 0, 1) || x == lpd(1, 0, 1) => 0x0092 | extlna,
        (false, x) if x == lpd(1, 0, 0) => 0x0093 | extlna,
        (true, x) if x == lpd(0, 1, 1) => 0x8F92,
        (true, x) if x == lpd(0, 0, 1) => 0x8092 | extlna,
        (true, x) if x == lpd(1, 0, 1) => 0x2092 | extlna,
        (true, x) if x == lpd(1, 0, 0) => 0x2093 | extlna,
        _ => 0,
    }
}

fn rcc<H: Hw>(h: &mut H) -> u16 {
    const T: [u8; 16] = [2, 3, 1, 0xF, 6, 7, 5, 0xF, 0xA, 0xB, 9, 0xF, 0xE, 0xF, 0xD, 0xF];
    let r = radio_r(h, 0x60);
    (T[((r & 0x1E) >> 1) as usize] as u16) << 1 | (r & 1) | 0x20
}

/// b43_calc_loopback_gain: preenche `max_lb_gain` e `trsw_rx_gain`.
fn calc_loopback_gain<H: Hw>(h: &mut H, g: &mut G) {
    const SALVA: [u16; 14] = [CRS0, CCKBB, RFOVER, RFOVERVAL, 0x5A, 0x59, 0x58, 0x0A, 0x03, LO_MASK, LO_CTL, 0x2B, PGACTL, LO_LEAKAGE];
    let mut b = [0u16; 14];
    for (k, r) in SALVA.iter().enumerate() { b[k] = phy_r(h, *r); }
    let ana = if g.phy_rev != 1 { [phy_r(h, ANAOVER), phy_r(h, ANAOVERVAL)] } else { [0; 2] };
    let bb = g.bbatt as u16;
    let br = [radio_r(h, 0x52), radio_r(h, 0x43), radio_r(h, 0x7A)];
    pm(h, CRS0, 0x3FFF); phy_set(h, CCKBB, 0x8000);
    phy_set(h, RFOVER, 2); pm(h, RFOVERVAL, 0xFFFD); phy_set(h, RFOVER, 1); pm(h, RFOVERVAL, 0xFFFE);
    if g.phy_rev != 1 { phy_set(h, ANAOVER, 1); pm(h, ANAOVERVAL, 0xFFFE); phy_set(h, ANAOVER, 2); pm(h, ANAOVERVAL, 0xFFFD); }
    phy_set(h, RFOVER, 0xC); phy_set(h, RFOVERVAL, 0xC); phy_set(h, RFOVER, 0x30); phy_maskset(h, RFOVERVAL, 0xFFCF, 0x10);
    phy_w(h, 0x5A, 0x780); phy_w(h, 0x59, 0xC810); phy_w(h, 0x58, 0xD); phy_set(h, 0x0A, 0x2000);
    if g.phy_rev != 1 { phy_set(h, ANAOVER, 4); pm(h, ANAOVERVAL, 0xFFFB); }
    phy_maskset(h, 0x03, 0xFF9F, 0x40);
    if g.radio_rev == 8 { radio_w(h, 0x43, 0xF) } else { radio_w(h, 0x52, 0); radio_maskset(h, 0x43, 0xFFF0, 9) }
    atenuacao_bb(h, g, 11);
    phy_w(h, LO_MASK, if g.phy_rev >= 3 { 0xC020 } else { 0x8020 }); phy_w(h, LO_CTL, 0);
    phy_maskset(h, 0x2B, 0xFFC0, 1); phy_maskset(h, 0x2B, 0xC0FF, 0x800);
    phy_set(h, RFOVER, 0x100); pm(h, RFOVERVAL, 0xCFFF);
    if g.bfl & 0x1000 != 0 && g.phy_rev >= 7 { phy_set(h, RFOVER, 0x800); phy_set(h, RFOVERVAL, 0x8000); }
    rm(h, 0x7A, 0xF7);
    let (mut i, mut j) = (0u16, 0u16);
    let imax = if g.radio_rev == 8 { 15 } else { 9 };
    'l1: while i < imax {
        j = 0;
        while j < 16 {
            radio_w(h, 0x43, i); phy_maskset(h, RFOVERVAL, 0xF0FF, j << 8);
            phy_maskset(h, PGACTL, 0x0FFF, 0xA000); phy_set(h, PGACTL, 0xF000); h.delay_us(20);
            if phy_r(h, LO_LEAKAGE) >= 0xDFC { break 'l1 }
            j += 1;
        }
        i += 1;
    }
    let mut trsw: i32 = 0x18;
    if j >= 8 {
        phy_set(h, RFOVERVAL, 0x30); trsw = 0x1B;
        for jj in j - 8..16 {
            phy_maskset(h, RFOVERVAL, 0xF0FF, jj << 8); phy_maskset(h, PGACTL, 0x0FFF, 0xA000); phy_set(h, PGACTL, 0xF000); h.delay_us(20);
            trsw -= 3;
            if phy_r(h, LO_LEAKAGE) >= 0xDFC { break }
        }
    }
    if g.phy_rev != 1 { phy_w(h, ANAOVER, ana[0]); phy_w(h, ANAOVERVAL, ana[1]); }
    for k in 4..13 { phy_w(h, SALVA[k], b[k]); }
    atenuacao_bb(h, g, bb);
    radio_w(h, 0x52, br[0]); radio_w(h, 0x43, br[1]); radio_w(h, 0x7A, br[2]);
    phy_w(h, RFOVER, b[2] | 3); h.delay_us(10); phy_w(h, RFOVER, b[2]); phy_w(h, RFOVERVAL, b[3]);
    phy_w(h, CRS0, b[0]); phy_w(h, CCKBB, b[1]);
    g.lb_limite = i < imax; // false: nenhuma medida chegou a 0xDFC
    g.max_lb_gain = (j as i32 * 6 - i as i32 * 4) - 11;
    g.trsw_rx_gain = (trsw * 2) as u16;
}

/// Um ciclo de medida do radio_init2050: devolve a leitura de LO_LEAKAGE.
fn medida<H: Hw>(h: &mut H, g: &G, r5a: u16, us: u32) -> u32 {
    phy_w(h, 0x5A, r5a); phy_w(h, 0x59, 0xC810); phy_w(h, 0x58, 0x000D);
    for (l, pga, t) in [(lpd(1, 0, 1), 0xAFB0, 10), (lpd(1, 0, 1), 0xEFB0, 10), (lpd(1, 0, 0), 0xFFF0, us)] {
        phy_w(h, RFOVERVAL, rfover_val(g, RFOVERVAL, l)); phy_w(h, PGACTL, pga); h.delay_us(t);
    }
    let v = phy_r(h, LO_LEAKAGE) as u32;
    phy_w(h, 0x58, 0);
    phy_w(h, RFOVERVAL, rfover_val(g, RFOVERVAL, lpd(1, 0, 1))); phy_w(h, PGACTL, 0xAFB0);
    v
}

/// b43_radio_init2050: calibra o radio; devolve o valor do registrador 0x78.
fn radio_init2050<H: Hw>(h: &mut H, g: &G) -> u16 {
    let radio = [0x51, 0x52, 0x43].map(|r| (r, radio_r(h, r)));
    let salva = [PGACTL, 0x5A, 0x59, 0x58, RFOVER, RFOVERVAL, ANAOVER, ANAOVERVAL, CRS0, CLASSCTL].map(|r| (r, phy_r(h, r)));
    phy_set(h, ANAOVER, 3); pm(h, ANAOVERVAL, 0xFFFC); pm(h, CRS0, 0x7FFF); pm(h, CLASSCTL, 0xFFFC);
    let lo = [LO_MASK, LO_CTL].map(|r| (r, phy_r(h, r)));
    phy_w(h, LO_MASK, if g.phy_rev >= 3 { 0xC020 } else { 0x8020 }); phy_w(h, LO_CTL, 0);
    phy_w(h, RFOVERVAL, rfover_val(g, RFOVERVAL, lpd(0, 1, 1))); phy_w(h, RFOVER, rfover_val(g, RFOVER, 0));
    let v = h.r16(PHY_RADIO); h.w16(PHY_RADIO, v | 0x8000);
    let sync = phy_r(h, SYNCCTL); pm(h, SYNCCTL, 0xFF7F);
    let (r3e6, r3f4) = (h.r16(PHY0), h.r16(CHANNEL_EXT));
    if g.analog == 0 { h.w16(PHY0, 0x122) } else {
        if g.analog >= 2 { phy_maskset(h, 0x03, 0xFFBF, 0x40) }
        let v = h.r16(CHANNEL_EXT); h.w16(CHANNEL_EXT, v | 0x2000);
    }
    let rcc_v = rcc(h);
    phy_w(h, RFOVERVAL, rfover_val(g, RFOVERVAL, lpd(0, 1, 1)));
    phy_w(h, PGACTL, 0xBFAF); phy_w(h, 0x2B, 0x1403);
    phy_w(h, RFOVERVAL, rfover_val(g, RFOVERVAL, lpd(0, 0, 1)));
    phy_w(h, PGACTL, 0xBFA0);
    rs(h, 0x51, 4);
    if g.radio_rev == 8 { radio_w(h, 0x43, 0x1F) } else { radio_w(h, 0x52, 0); radio_maskset(h, 0x43, 0xFFF0, 9) }
    phy_w(h, 0x58, 0);
    let mut tmp1: u32 = 0;
    for _ in 0..16 { tmp1 += medida(h, g, 0x0480, 20); }
    h.delay_us(10); phy_w(h, 0x58, 0);
    tmp1 = (tmp1 + 1) >> 9;
    let (mut i, mut radio78, mut tmp2) = (0u16, 0u16, 0u32);
    while i < 16 {
        radio78 = (((i as u8).reverse_bits() >> 4) as u16) << 1 | 0x20;
        radio_w(h, 0x78, radio78); h.delay_us(10);
        for _ in 0..16 { tmp2 += medida(h, g, 0x0D80, 10); }
        tmp2 = (tmp2 + 1) >> 8;
        if tmp1 < tmp2 { break }
        i += 1;
    }
    phy_w(h, PGACTL, salva[0].1);
    for (r, v) in radio { radio_w(h, r, v); }
    for (r, v) in &salva[1..4] { phy_w(h, *r, *v); }
    h.w16(PHY0, r3e6); if g.analog != 0 { h.w16(CHANNEL_EXT, r3f4) }
    phy_w(h, SYNCCTL, sync);
    synth_pu(h, g, g.canal); freq(h, g.canal);
    let v = h.r16(PHY_RADIO); h.w16(PHY_RADIO, v & 0x7FFF);
    for (r, v) in &salva[4..] { phy_w(h, *r, *v); }
    for (r, v) in lo { phy_w(h, r, v); }
    if i > 15 { radio78 } else { rcc_v }
}

/// Init do PHY G (parcial). Erro = revisao de radio nao suportada.
pub fn iniciar<H: Hw>(h: &mut H, g: &mut G) -> Result<(), u8> {
    if g.radio_rev != 2 { return Err(g.radio_rev) }
    radio_liga(h, g);
    initb6(h, g);
    // resto do b43_phy_initg, na ordem do Linux
    crate::wa::inita(h, g.phy_rev, g.bfl);
    if g.phy_rev >= 2 { phy_w(h, ANAOVER, 0); phy_w(h, ANAOVERVAL, 0); }
    if g.phy_rev == 2 { phy_w(h, RFOVER, 0); phy_w(h, PGACTL, 0xC0); }
    if g.phy_rev > 5 { phy_w(h, RFOVER, 0x400); phy_w(h, PGACTL, 0xC0); }
    let ver = phy_r(h, 0x400) & 0xFF;
    if ver == 3 || ver == 5 { phy_w(h, 0x4C2, 0x1816); phy_w(h, 0x4C3, 0x8006); }
    if ver == 5 { phy_maskset(h, 0x4CC, 0x00FF, 0x1F00); }
    phy_w(h, 0x47E, 0x78);
    calc_loopback_gain(h, g);
    g.initval = radio_init2050(h, g);
    phy_w(h, 0x2E, if g.bfl & 0x2 != 0 { 0x8075 } else { 0x807F });
    phy_w(h, 0x2F, if g.phy_rev < 2 { 0x101 } else { 0x202 });
    Ok(())
}

#[cfg(test)] mod tests {
    use super::*; use std::collections::HashMap;
    #[derive(Default)] struct F { phy: HashMap<u16, u16>, radio: HashMap<u16, u16>, regs: HashMap<usize, u16>, sp: u16, sr: u16 }
    impl Hw for F {
        fn r16(&mut self, o: usize) -> u16 { match o { 0x3FE => *self.phy.get(&self.sp).unwrap_or(&0), 0x3FA => *self.radio.get(&(self.sr & 0x7F)).unwrap_or(&0), _ => *self.regs.get(&o).unwrap_or(&0) } }
        fn r32(&mut self, _: usize) -> u32 { 0 }
        fn w16(&mut self, o: usize, v: u16) { match o { 0x3FC => self.sp = v, 0x3FE => { self.phy.insert(self.sp, v); } 0x3F6 => self.sr = v, 0x3FA => { self.radio.insert(self.sr & 0x7F, v); } _ => { self.regs.insert(o, v); } } }
        fn w32(&mut self, _: usize, _: u32) {}
        fn cfg_r32(&mut self, _: u8) -> u32 { 0 }
        fn cfg_w32(&mut self, _: u8, _: u32) {}
        fn delay_us(&mut self, _: u32) {}
    }
    #[test] fn init_radio_rev2() {
        let mut f = F::default(); let mut g = G::novo(9, 4, 2, 0x4A49);
        assert_eq!((g.bbatt, g.rfatt, g.tx_control), (0, 3, 0));
        assert_eq!(iniciar(&mut f, &mut g), Ok(()));
        assert_eq!((f.phy[&0x3E], f.phy[&0x38], f.phy[&0x88], f.phy[&0xA8]), (0x817A, 0x668, 0x1E1F, 0x2120));
        assert_eq!((f.radio[&0x5D], f.radio[&0x5B], f.regs[&0x3F0], f.regs[&0x164]), (0x0D, 0x7B, 12, 3));
        assert_eq!((g.max_lb_gain, g.trsw_rx_gain, g.lb_limite), (49, 6, false));
        // inita: ultima escrita na tabela OFDM (cpll_nonpilot) e registradores do initg
        assert_eq!((f.phy[&0x4C0], f.phy[&0x804], f.phy[&0x472], f.phy[&0x2F]), (0x98, 0xC480, 0x11 << 10 | 5, 0x202));
        assert_eq!(iniciar(&mut f, &mut G::novo(9, 4, 8, 0)), Err(8));
    }
    #[test] fn loopback_com_vazamento_alto() {
        let mut f = F::default(); f.phy.insert(0x2D, 0xE00); let mut g = G::novo(9, 4, 2, 0);
        calc_loopback_gain(&mut f, &mut g); assert_eq!((g.max_lb_gain, g.trsw_rx_gain), (-11, 0x30));
        assert_eq!(radio_init2050(&mut f, &g), 0x24);
    }
    #[test] fn rfover() {
        let mut g = G::novo(9, 4, 2, 0); g.max_lb_gain = 49;
        assert_eq!((rfover_val(&g, RFOVER, 0), rfover_val(&g, RFOVERVAL, lpd(0, 1, 1)), rfover_val(&g, RFOVERVAL, lpd(1, 0, 0))), (0x1B3, 0x0F92, 0x3293));
    }
}
