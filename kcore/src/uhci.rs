//! P65b: UHCI (USB 1.1, I/O). So logica pura: registradores, decodificacao de porta, TDs/QH e montagem de transferencias de controle/bulk
//! (testavel no PC; o kernel so grava os `u32` na memoria DMA). Layout (spec UHCI 1.1): TD = 4 dwords, QH = 2 dwords.
use alloc::vec::Vec;

pub const CMD: u16 = 0x00; pub const STS: u16 = 0x02; pub const INTR: u16 = 0x04; pub const FRNUM: u16 = 0x06; pub const FRBASE: u16 = 0x08; pub const SOFMOD: u16 = 0x0C; pub const PORT1: u16 = 0x10;
pub const CMD_RS: u16 = 1; pub const CMD_HCRESET: u16 = 2; pub const CMD_GRESET: u16 = 4; pub const CMD_CF: u16 = 0x40; pub const CMD_MAXP: u16 = 0x80;
pub const PORT_CCS: u16 = 1; pub const PORT_CSC: u16 = 2; pub const PORT_PE: u16 = 4; pub const PORT_PEC: u16 = 8; pub const PORT_LSDA: u16 = 0x100; pub const PORT_PR: u16 = 0x200; pub const PORT_RSVD1: u16 = 0x80;
pub const LEGSUP: u8 = 0xC0; pub const LEGSUP_RWC: u32 = 0x8F00; pub const LEGSUP_PIRQ: u32 = 0x2000;
pub const PID_SETUP: u8 = 0x2D; pub const PID_IN: u8 = 0x69; pub const PID_OUT: u8 = 0xE1;
pub const TD_ACTIVE: u32 = 1 << 23; pub const TD_ERRMASK: u32 = 0x7F << 17;   // stalled, buf err, babble, nak, crc/timeout, bitstuff
pub const LINK_T: u32 = 1; pub const LINK_Q: u32 = 2; pub const LINK_VF: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Port { pub connected: bool, pub enabled: bool, pub low_speed: bool, pub changed: bool }
pub fn port(sc: u16) -> Port { Port { connected: sc & PORT_CCS != 0, enabled: sc & PORT_PE != 0, low_speed: sc & PORT_LSDA != 0, changed: sc & PORT_CSC != 0 } }
/// Valor para gravar em PORTSC limpando so os bits de mudanca (write-1-clear), sem religar reset: preserva PE.
pub fn port_ack(sc: u16) -> u16 { (sc & PORT_PE) | (sc & (PORT_CSC | PORT_PEC)) | PORT_RSVD1 }

pub fn td_ctrl(low_speed: bool, ioc: bool) -> u32 { TD_ACTIVE | 3 << 27 | (low_speed as u32) << 26 | (ioc as u32) << 24 }
/// `len` 0 = pacote nulo (MaxLen = 0x7FF).
pub fn td_token(pid: u8, addr: u8, ep: u8, toggle: bool, len: usize) -> u32 {
    let ml = if len == 0 { 0x7FF } else { (len as u32 - 1) & 0x7FF };
    ml << 21 | (toggle as u32) << 19 | (ep as u32 & 15) << 15 | (addr as u32 & 0x7F) << 8 | pid as u32
}
pub type Td = [u32; 4];
/// Cadeia de TDs. `base` = endereco fisico do 1o TD (contiguos, 16 B cada). Retorna os TDs ja ligados (profundidade primeiro, bit Vf).
pub fn chain(base: u32, items: &[(u8, bool, u32, usize)], addr: u8, ep: u8, ls: bool) -> Vec<Td> {
    // item = (pid, toggle, buffer fisico, tamanho)
    let n = items.len(); let mut v = Vec::with_capacity(n);
    for (i, &(pid, tg, buf, len)) in items.iter().enumerate() {
        let link = if i + 1 < n { (base + 16 * (i as u32 + 1)) | LINK_VF } else { LINK_T };
        v.push([link, td_ctrl(ls, i + 1 == n), td_token(pid, addr, ep, tg, len), buf]);
    }
    v
}
/// Controle: SETUP(8, toggle 0) + dados IN/OUT em pacotes de `max0` alternando toggle (comeca em 1) + status (sentido oposto, toggle 1, nulo).
pub fn control(base: u32, setup: u32, data: u32, len: usize, dev_to_host: bool, max0: usize, addr: u8, ls: bool) -> Vec<Td> {
    let mut it: Vec<(u8, bool, u32, usize)> = Vec::new();
    it.push((PID_SETUP, false, setup, 8));
    let (mut off, mut tg) = (0usize, true); let mp = max0.max(8);
    while off < len { let k = (len - off).min(mp); it.push((if dev_to_host { PID_IN } else { PID_OUT }, tg, data + off as u32, k)); off += k; tg = !tg }
    it.push((if dev_to_host && len > 0 { PID_OUT } else { PID_IN }, true, 0, 0));
    chain(base, &it, addr, 0, ls)
}
/// Bulk: `len` em pacotes de `max`; devolve (TDs, toggle seguinte). Cada pacote sai em 1 TD (sem IOC exceto o ultimo).
pub fn bulk(base: u32, buf: u32, len: usize, input: bool, max: usize, addr: u8, ep: u8, toggle: bool) -> (Vec<Td>, bool) {
    let mut it: Vec<(u8, bool, u32, usize)> = Vec::new(); let (mut off, mut tg) = (0usize, toggle); let mp = max.clamp(8, 64);
    if len == 0 { it.push((if input { PID_IN } else { PID_OUT }, tg, 0, 0)); tg = !tg }
    while off < len { let k = (len - off).min(mp); it.push((if input { PID_IN } else { PID_OUT }, tg, buf + off as u32, k)); off += k; tg = !tg }
    (chain(base, &it, addr, ep, false), tg)
}
/// Estado da cadeia: Ok(true) = terminou; Ok(false) = ainda ativa; Err(bits) = erro/stall (status do TD).
pub fn status(tds: &[Td]) -> Result<bool, u32> {
    for t in tds { let s = t[1]; if s & TD_ACTIVE != 0 { return Ok(false) } if s & TD_ERRMASK != 0 { return Err(s & TD_ERRMASK) } }
    Ok(true)
}
pub fn act_len(td: &Td) -> usize { ((td[1] + 1) & 0x7FF) as usize }
#[cfg(test)] mod t { use super::*;
    #[test] fn token() { let t = td_token(PID_SETUP, 5, 0, false, 8); assert_eq!(t & 0xFF, 0x2D); assert_eq!(t >> 8 & 0x7F, 5); assert_eq!(t >> 21, 7); assert_eq!(td_token(PID_IN, 0, 0, true, 0) >> 21, 0x7FF); assert_eq!(td_token(PID_IN, 0, 2, true, 64) >> 19 & 1, 1); }
    #[test] fn ctrl_in() {   // GET_DESCRIPTOR de 18 bytes com max0 = 8: SETUP + 3 IN (8,8,2) + status OUT nulo
        let c = control(0x1000, 0x2000, 0x3000, 18, true, 8, 3, true);
        assert_eq!(c.len(), 5);
        assert_eq!(c[0][2] & 0xFF, 0x2D as u32); assert_eq!(c[0][2] >> 19 & 1, 0);
        assert_eq!((c[1][2] >> 19 & 1, c[2][2] >> 19 & 1, c[3][2] >> 19 & 1), (1, 0, 1));
        assert_eq!(c[3][3], 0x3000 + 16); assert_eq!(c[3][2] >> 21, 1);
        assert_eq!(c[4][2] & 0xFF, 0xE1); assert_eq!(c[4][2] >> 21, 0x7FF); assert_eq!(c[4][2] >> 19 & 1, 1);
        assert_eq!(c[0][0], (0x1010) | LINK_VF); assert_eq!(c[4][0], LINK_T);
        assert!(c[1][1] & TD_ACTIVE != 0 && c[1][1] >> 26 & 1 == 1 && c[1][1] >> 24 & 1 == 0 && c[4][1] >> 24 & 1 == 1);
    }
    #[test] fn ctrl_no_data() { let c = control(0, 0, 0, 0, true, 8, 0, false); assert_eq!(c.len(), 2); assert_eq!(c[1][2] & 0xFF, 0x69 as u32); }
    #[test] fn bulk_toggle() { let (v, t) = bulk(0x100, 0x200, 512, true, 64, 2, 1, false); assert_eq!(v.len(), 8); assert_eq!(t, false); assert_eq!(v[1][2] >> 19 & 1, 1); assert_eq!(v[7][3], 0x200 + 448);
        let (v, t) = bulk(0, 0, 31, false, 64, 2, 2, true); assert_eq!(v.len(), 1); assert!(!t); assert_eq!(v[0][2] >> 21, 30); }
    #[test] fn st() { let mut c = control(0, 0, 0, 0, false, 8, 0, false); assert_eq!(status(&c), Ok(false)); c[0][1] &= !TD_ACTIVE; c[1][1] &= !TD_ACTIVE; assert_eq!(status(&c), Ok(true)); c[1][1] |= 1 << 22; assert!(status(&c).is_err()); }
    #[test] fn porta() { let p = port(PORT_CCS | PORT_LSDA | PORT_CSC); assert!(p.connected && p.low_speed && p.changed && !p.enabled); assert_eq!(port_ack(PORT_CCS | PORT_CSC | PORT_PE) & PORT_PR, 0); assert_eq!(act_len(&[0, 7, 0, 0]), 8); }
}
