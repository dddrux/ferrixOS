//! Varredura: para cada canal, tenta enviar Probe Request (sem TX fica passiva) e escuta por `DWELL_MS`, juntando BSS unicos.
use crate::{dot11::{self, Bss}, phy::Phy};
pub const MAX_BSS: usize = 32; pub const DWELL_MS: u32 = 250; pub const CHANNELS: u8 = 13;
#[derive(PartialEq, Eq, Clone, Copy, Debug)] pub enum St { Idle, Running, Done }
pub struct Scanner { pub st: St, ch: u8, t0: u32, seq: u16, pub n: usize, pub bss: [Option<(Bss, i8)>; MAX_BSS] }
impl Scanner {
    pub const fn new() -> Self { Scanner { st: St::Idle, ch: 0, t0: 0, seq: 0, n: 0, bss: [None; MAX_BSS] } }
    pub fn start(&mut self) { *self = Scanner { st: St::Running, ..Scanner::new() } }
    fn hop<P: Phy>(&mut self, p: &mut P, now: u32) {
        self.ch += 1;
        if self.ch > CHANNELS { self.st = St::Done; return }
        self.t0 = now; self.seq = self.seq.wrapping_add(1);
        if p.set_channel(self.ch).is_err() { self.st = St::Done; return }       // chip sem radio: termina sem redes
        let mut b = [0u8; 64]; let n = dot11::probe_req(&mut b, p.mac(), self.seq, b""); let _ = p.tx(&b[..n]);
    }
    /// Chamar periodicamente (nao bloqueia).
    pub fn step<P: Phy>(&mut self, p: &mut P, now: u32) {
        if self.st != St::Running { return }
        if self.ch == 0 { self.hop(p, now); if self.st != St::Running { return } }
        let mut buf = [0u8; 1792];
        while let Some((len, dbm)) = p.rx(&mut buf) {
            let Some(b) = dot11::parse_bss(&buf[..len.min(buf.len())]) else { continue };
            if let Some(s) = self.bss[..self.n].iter_mut().flatten().find(|s| s.0.bssid == b.bssid) { if dbm > s.1 { s.1 = dbm } }
            else if self.n < MAX_BSS { self.bss[self.n] = Some((b, dbm)); self.n += 1 }
        }
        if now.wrapping_sub(self.t0) >= DWELL_MS { self.hop(p, now) }
    }
}
#[cfg(test)] mod tests {
    use super::*; use crate::phy::PhyErr;
    struct Fake { ch: u8, sent: u32, q: Vec<Vec<u8>> }
    impl Phy for Fake {
        fn mac(&self) -> [u8; 6] { [2, 0, 0, 0, 0, 1] }
        fn set_channel(&mut self, c: u8) -> Result<(), PhyErr> { self.ch = c; Ok(()) }
        fn tx(&mut self, _: &[u8]) -> Result<(), PhyErr> { self.sent += 1; Ok(()) }
        fn rx(&mut self, b: &mut [u8]) -> Option<(usize, i8)> { if self.ch == 6 { let f = self.q.pop()?; b[..f.len()].copy_from_slice(&f); Some((f.len(), -50)) } else { None } }
    }
    #[test] fn varre_13_canais_e_acha_rede() {
        let mut p = Fake { ch: 0, sent: 0, q: vec![crate::dot11::tests::beacon(b"lab", 6, true)] };
        let mut s = Scanner::new(); s.start(); let mut t = 0;
        while s.st == St::Running { s.step(&mut p, t); t += 10; assert!(t < 5000) }
        assert_eq!(p.sent, 13); assert_eq!(s.n, 1); assert_eq!(s.bss[0].unwrap().0.ssid(), b"lab");
    }
    struct Mudo; impl Phy for Mudo { fn mac(&self) -> [u8; 6] { [0; 6] } fn set_channel(&mut self, _: u8) -> Result<(), PhyErr> { Err(PhyErr::NotImplemented) } fn tx(&mut self, _: &[u8]) -> Result<(), PhyErr> { Err(PhyErr::NotImplemented) } fn rx(&mut self, _: &mut [u8]) -> Option<(usize, i8)> { None } }
    #[test] fn chip_sem_radio_termina() { let mut s = Scanner::new(); s.start(); s.step(&mut Mudo, 0); assert_eq!(s.st, St::Done); assert_eq!(s.n, 0); }
}
