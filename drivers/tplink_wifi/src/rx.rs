//! Liga o MAC e varre os canais 1..=13 com o `scan::Scanner` (main.c e pio.c do Linux 6.6). Le cada quadro por PIO e guarda as redes vistas; nao transmite.
use crate::b43::{shm_w16, Hw};
use crate::dot11::Bss;
use crate::phy::{Phy, PhyErr};
use crate::scan::{Scanner, St, MAX_BSS};
use crate::ginit::{troca, G};

const MACCTL: usize = 0x120; const IRQ_REASON: usize = 0x128; const TSF_LOW: usize = 0x180; const HW_RADIO: usize = 0x158;
const RXCTL: usize = 0x238; const RXDATA: usize = 0x23C; // PIO11_BASE0 + 0x38 (core rev >= 11)
const TMSLOW: usize = 0xF98; const IDHIGH: usize = 0xFFC;
const ENABLED: u32 = 1; const INFRA: u32 = 0x2_0000; const BEACPROMISC: u32 = 0x10_0000; const PROMISC: u32 = 0x100_0000;
const HWPS: u32 = 0x200_0000; const AWAKE: u32 = 0x400_0000; const DISCPMQ: u32 = 0x4000_0000;
const FRAMERDY: u32 = 1; const DATARDY: u32 = 2;
const FCSERR: u32 = 1;
const MAX: usize = 0x700; const PLCP: usize = 6; const FCS: usize = 4;

/// Resultado: chave fisica do radio, avanco do TSF (us), quadros lidos/ruins, tamanho do primeiro e redes (RSSI em dBm ou i8::MIN se a calibração faltar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Escuta { pub radio_hw: bool, pub tsf_us: u32, pub quadros: u16, pub ruins: u16, pub primeiro_len: u16, pub redes: [Option<(Bss, i8)>; MAX_BSS], pub diag: Option<[u32; 3]> }

/// Configuracao do MAC feita pelo b43_chip_init / b43_adjust_opmode / core_init.
fn configura<H: Hw>(h: &mut H, g: &G) {
    let t = h.r32(TMSLOW); h.w32(TMSLOW, t | 0x10_0000); h.r32(TMSLOW); // MACPHYCLKEN
    let id = h.r32(IDHIGH); shm_w16(h, 0x16, ((id & 0xF) | (id & 0x7000) >> 8) as u16); // WLCOREREV
    h.w32(0x100, 0x0100_0000);
    // core_init: tentativas, PRMAXTIME e identificacao do PHY para o microcodigo
    shm_w16(h, 0x44, 3); shm_w16(h, 0x46, 2); shm_w16(h, 0x74, 1);
    shm_w16(h, 0x52, 2); shm_w16(h, 0x50, g.phy_rev as u16);
    // b43_pio_init: little endian e sem preenchimento no cabecalho de recepcao
    let c = h.r32(MACCTL); h.w32(MACCTL, c & !0x1_0000);
    shm_w16(h, 0x34, 0); // RXPADOFF
    h.w16(0x612, 50); // CFP pre-TBTT
    h.w32(0x188, 0x8000_0000); h.w32(0x18C, 0x0200_0000);
    h.w32(IRQ_REASON, 0x4000);
    let c = h.r32(MACCTL); h.w32(MACCTL, c & !HWPS | INFRA | BEACPROMISC | PROMISC | AWAKE | DISCPMQ);
}

fn palavras<H: Hw>(h: &mut H, out: &mut [u8]) {
    for c in out.chunks_mut(4) { let w = h.r32(RXDATA).to_le_bytes(); c.copy_from_slice(&w[..c.len()]); }
}

/// Rádio 2050, PHY G. Conversão conforme b43_rssi_postprocess (Linux b43/xmit.c).
/// Sem a tabela NRSSI da placa, o valor CCK calibrado não pode ser inferido.
fn signal(hdr: &[u8; 20], bfl: u32) -> i8 {
    let raw = hdr[6];
    let tr = hdr[11] & 4 != 0;
    let dbm = match hdr[4] & 3 {
        1 => (raw as i8 as i32) * 73 / 64 + if tr { 25 } else { -3 },
        0 if bfl & 8 == 0 => (raw as i32 - 31) * 149 / 128 - 68 + if tr { 25 } else { 0 },
        _ => return i8::MIN,
    };
    if (-127..0).contains(&dbm) { dbm as i8 } else { i8::MIN }
}

/// pio_rx_frame (rxhdr do firmware 410..597, 20 bytes). `None`: fila vazia. `Some((len, mac_status, dbm))`: `buf[..len]` = PLCP + quadro + FCS; len 0 = descartado.
fn quadro<H: Hw>(h: &mut H, buf: &mut [u8; MAX], diag: &mut Option<[u32; 3]>, bfl: u32) -> Option<(usize, u32, i8)> {
    if h.r32(RXCTL) & FRAMERDY == 0 { return None }
    h.w32(RXCTL, FRAMERDY);
    for _ in 0..10 {
        if h.r32(RXCTL) & DATARDY != 0 {
            let mut hdr = [0u8; 20]; palavras(h, &mut hdr);
            let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
            let st = u32::from_le_bytes([hdr[12], hdr[13], hdr[14], hdr[15]]);
            if len == 0 || len > MAX {
                // [RXCTL, 1a palavra do cabecalho, mac_status] do primeiro quadro ruim
                diag.get_or_insert([h.r32(RXCTL), u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]), st]);
                h.w32(RXCTL, DATARDY); return Some((0, st, i8::MIN))
            }
                    palavras(h, &mut buf[..len]);
            return Some((len, st, signal(&hdr, bfl)));
        }
        h.delay_us(10);
    }
    // sem DATARDY: registra (palavra 2 = !0) e libera a fila
    let c = h.r32(RXCTL); diag.get_or_insert([c, !0, !0]); h.w32(RXCTL, DATARDY);
    Some((0, 0, i8::MIN))
}

/// O BCM4311 visto pela varredura generica (`Phy`). So recepcao: `tx` ainda nao existe.
struct Radio<'a, H: Hw> { h: &'a mut H, g: &'a G, buf: [u8; MAX], quadros: u16, ruins: u16, primeiro_len: u16, diag: Option<[u32; 3]> }

impl<H: Hw> Phy for Radio<'_, H> {
    fn mac(&self) -> [u8; 6] { [0; 6] }
    fn set_channel(&mut self, ch: u8) -> Result<(), PhyErr> {
        let c = self.h.r32(MACCTL); self.h.w32(MACCTL, c & !ENABLED); self.h.delay_us(1000);
        troca(self.h, self.g, ch, true); self.h.delay_us(1000);
        self.h.w32(MACCTL, c | ENABLED); self.h.w32(IRQ_REASON, 1); self.h.r32(MACCTL);
        Ok(())
    }
    fn tx(&mut self, _: &[u8]) -> Result<(), PhyErr> { Err(PhyErr::NotImplemented) }
    fn rx(&mut self, out: &mut [u8]) -> Option<(usize, i8)> {
        for _ in 0..16 { // pula quadros ruins sem prender o laco
            let (len, st, dbm) = quadro(self.h, &mut self.buf, &mut self.diag, self.g.bfl)?;
            self.quadros = self.quadros.saturating_add(1);
            if self.primeiro_len == 0 { self.primeiro_len = len as u16 }
            if len < PLCP + FCS || st & FCSERR != 0 { self.ruins = self.ruins.saturating_add(1); continue }
            let n = (len - PLCP - FCS).min(out.len());
            out[..n].copy_from_slice(&self.buf[PLCP..PLCP + n]);
            return Some((n, dbm));
        }
        None
    }
}

pub fn escutar<H: Hw>(h: &mut H, g: &G) -> Escuta {
    let radio_hw = h.r32(HW_RADIO) & 0x1_0000 == 0;
    configura(h, g);
    let t0 = h.r32(TSF_LOW);
    let mut r = Radio { h, g, buf: [0; MAX], quadros: 0, ruins: 0, primeiro_len: 0, diag: None };
    let mut s = Scanner::new(); s.start();
    let mut ms = 0u32;
    while s.st == St::Running && ms < 5000 { s.step(&mut r, ms); r.h.delay_us(1000); ms += 1; }
    let (quadros, ruins, primeiro_len, diag) = (r.quadros, r.ruins, r.primeiro_len, r.diag);
    let c = h.r32(MACCTL); h.w32(MACCTL, c & !ENABLED);
    Escuta { radio_hw, tsf_us: h.r32(TSF_LOW).wrapping_sub(t0), quadros, ruins, primeiro_len, redes: s.bss, diag }
}

#[cfg(test)] mod tests {
    use super::*;
    #[derive(Default)] struct F { fila: u32, ctl: u32, macctl: u32, dados: Vec<u8>, pos: usize }
    impl Hw for F {
        fn r16(&mut self, _: usize) -> u16 { 0 }
        fn r32(&mut self, o: usize) -> u32 { match o {
            RXCTL => self.ctl | (self.fila > 0) as u32,
            RXDATA => { let mut w = [0; 4]; for b in &mut w { *b = *self.dados.get(self.pos).unwrap_or(&0); self.pos += 1 } u32::from_le_bytes(w) }
            MACCTL => self.macctl, _ => 0 } }
        fn w16(&mut self, _: usize, _: u16) {}
        fn w32(&mut self, o: usize, v: u32) { match o { RXCTL if v == FRAMERDY => { self.ctl = DATARDY; self.pos = 0; self.fila -= 1 } RXCTL => self.ctl = 0, MACCTL => self.macctl = v, _ => {} } }
        fn cfg_r32(&mut self, _: u8) -> u32 { 0 }
        fn cfg_w32(&mut self, _: u8, _: u32) {}
        fn delay_us(&mut self, _: u32) {}
    }
    #[test] fn rssi_2050() {
        let mut hdr = [0; 20];
        hdr[6] = 31;
        assert_eq!(signal(&hdr, 0), -68);
        assert_eq!(signal(&hdr, 8), i8::MIN);
        hdr[4] = 1;
        hdr[6] = 192;
        assert_eq!(signal(&hdr, 8), -76);
        hdr[11] = 4;
        assert_eq!(signal(&hdr, 0), -48);
    }
    #[test] fn le_beacon_pela_fila() {
        let q = crate::dot11::tests::beacon(b"casa", 6, true);
        let mut dados = vec![0u8; 20]; dados[0] = (PLCP + q.len() + FCS) as u8;
        dados[6] = 31;
        dados.extend([0; PLCP]); dados.extend(&q); dados.extend([0; FCS]);
        let mut f = F { fila: 2, dados, ..F::default() };
        let e = escutar(&mut f, &G::novo(9, 4, 2, 0));
        assert_eq!((e.quadros, e.ruins, e.radio_hw), (2, 0, true));
        assert_eq!(e.redes.iter().flatten().count(), 1);
        assert_eq!(e.redes[0].unwrap().1, -68);
        let r = e.redes[0].unwrap().0; assert_eq!((r.ssid(), r.channel, r.wpa2), (&b"casa"[..], 6, true));
        assert!(f.macctl & ENABLED == 0 && f.macctl & BEACPROMISC != 0);
        // Um novo wifi scan sem beacons não deve repetir as redes anteriores.
        let next = escutar(&mut f, &G::novo(9, 4, 2, 0));
        assert_eq!(next.quadros, 0);
        assert!(next.redes.iter().all(Option::is_none));
        assert_eq!(f.macctl & ENABLED, 0);
    }
}
