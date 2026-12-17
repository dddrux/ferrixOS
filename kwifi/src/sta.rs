//! Estacao WPA2-PSK/CCMP sobre quadros 802.11 (sem hardware): auth aberta -> associacao -> 4-way -> dados.
//! O driver de radio entrega os quadros recebidos em `rx` e transmite o que sair por `tx`; a pilha usa Ethernet.
//! Limites: so CCMP (sem TKIP), sem QoS/fragmentos, sem renovacao de chave (o AP derruba e reconecta-se).
use crate::crypto::{ccm_open, ccm_seal, ccmp_nonce, pbkdf2_psk, Aes};
use crate::eapol::{self, Supp};

pub const RSN_IE: [u8; 22] = [0x30, 20, 1, 0, 0, 0x0F, 0xAC, 4, 1, 0, 0, 0x0F, 0xAC, 4, 1, 0, 0, 0x0F, 0xAC, 2, 0, 0];
const SNAP: [u8; 6] = [0xAA, 0xAA, 3, 0, 0, 0];
const TIMEOUT_MS: u32 = 3000;
const MAX: usize = 1600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Idle, Auth, Assoc, Key, Up, Failed }

pub struct Sta {
    pub st: State, mac: [u8; 6], bssid: [u8; 6], supp: Option<Supp>, ssid: [u8; 32], ssid_len: usize,
    t0: u32, seq: u16, tx_pn: u64, rx_uni: u64, rx_grp: u64,
}
fn aad(f: &[u8]) -> [u8; 22] {
    let mut a = [0u8; 22];
    a[0] = f[0] & 0x8F; a[1] = (f[1] & 0xC7) | 0x40;
    a[2..20].copy_from_slice(&f[4..22]); a[20] = f[22] & 0x0F;
    a
}
impl Sta {
    pub const fn new(mac: [u8; 6]) -> Sta { Sta { st: State::Idle, mac, bssid: [0; 6], supp: None, ssid: [0; 32], ssid_len: 0, t0: 0, seq: 0, tx_pn: 0, rx_uni: 0, rx_grp: 0 } }
    fn header(&mut self, f: &mut [u8], fc0: u8, fc1: u8, a3: &[u8]) {
        self.seq = self.seq.wrapping_add(1);
        f[..4].copy_from_slice(&[fc0, fc1, 0, 0]);
        f[4..10].copy_from_slice(&self.bssid); f[10..16].copy_from_slice(&self.mac); f[16..22].copy_from_slice(a3);
        f[22..24].copy_from_slice(&(self.seq << 4).to_le_bytes());
    }
    /// `snonce` precisa ser imprevisivel. O PBKDF2 (4096 voltas) e lento: nao chame dentro de IRQ.
    pub fn connect(&mut self, bssid: [u8; 6], ssid: &[u8], pass: &[u8], snonce: [u8; 32], now: u32, tx: &mut dyn FnMut(&[u8])) {
        self.disconnect(tx);
        if ssid.is_empty() || ssid.len() > 32 || pass.len() < 8 || pass.len() > 63 { self.st = State::Failed; return }
        self.bssid = bssid;
        self.supp = Some(Supp::new(pbkdf2_psk(pass, ssid), bssid, self.mac, snonce));
        self.ssid_len = ssid.len(); self.ssid[..ssid.len()].copy_from_slice(ssid);
        let mut f = [0u8; 30]; self.header(&mut f, 0xB0, 0, &bssid); f[26] = 1;
        self.st = State::Auth; self.t0 = now; tx(&f);
    }
    pub fn disconnect(&mut self, tx: &mut dyn FnMut(&[u8])) {
        if matches!(self.st, State::Assoc | State::Key | State::Up) {
            let b = self.bssid; let mut f = [0u8; 26]; self.header(&mut f, 0xC0, 0, &b); f[24] = 3; tx(&f);
        }
        self.drop_keys(State::Idle);
    }
    fn drop_keys(&mut self, st: State) { self.st = st; self.supp = None; self.tx_pn = 0; self.rx_uni = 0; self.rx_grp = 0; }
    pub fn tick(&mut self, now: u32) {
        if matches!(self.st, State::Auth | State::Assoc | State::Key) && now.wrapping_sub(self.t0) >= TIMEOUT_MS { self.drop_keys(State::Failed) }
    }
    fn assoc_req(&mut self, tx: &mut dyn FnMut(&[u8])) {
        const RATES: [u8; 10] = [1, 8, 0x82, 0x84, 0x8B, 0x96, 0x0C, 0x12, 0x18, 0x24];
        let mut f = [0u8; 96]; let b = self.bssid; self.header(&mut f, 0, 0, &b);
        f[24] = 0x11; f[26] = 10; // ESS + privacidade; listen interval
        let l = self.ssid_len; f[29] = l as u8; f[30..30 + l].copy_from_slice(&self.ssid[..l]);
        let mut i = 30 + l;
        for part in [&RATES[..], &RSN_IE[..]] { f[i..i + part.len()].copy_from_slice(part); i += part.len() }
        tx(&f[..i]);
    }
    /// Quadro recebido do radio (sem FCS). Devolve o tamanho do quadro Ethernet escrito em `eth`, se houver.
    pub fn rx(&mut self, f: &[u8], now: u32, eth: &mut [u8], tx: &mut dyn FnMut(&[u8])) -> Option<usize> {
        if self.st == State::Idle || self.st == State::Failed || f.len() < 26 || f.len() > MAX || f[10..16] != self.bssid { return None }
        let to_me = f[4..10] == self.mac;
        match f[0] {
            0xB0 if to_me && self.st == State::Auth && f.len() >= 30 => {
                if f[24..30] == [0, 0, 2, 0, 0, 0] { self.st = State::Assoc; self.t0 = now; self.assoc_req(tx) } else { self.drop_keys(State::Failed) }
            }
            0x10 if to_me && self.st == State::Assoc && f.len() >= 30 => {
                if f[26..28] == [0, 0] { self.st = State::Key; self.t0 = now } else { self.drop_keys(State::Failed) }
            }
            0xA0 | 0xC0 if to_me || f[4..10] == [0xFF; 6] => self.drop_keys(State::Failed),
            0x08 if f[1] & 0x07 == 0x02 && f[22] & 0x0F == 0 && (to_me || f[4] & 1 != 0) => return self.data(f, eth, tx),
            _ => {}
        }
        None
    }
    fn data(&mut self, f: &[u8], eth: &mut [u8], tx: &mut dyn FnMut(&[u8])) -> Option<usize> {
        if !matches!(self.st, State::Key | State::Up) { return None }
        let group = f[4] & 1 != 0;
        let mut plain = [0u8; MAX];
        let encrypted = f[1] & 0x40 != 0;
        let n = if encrypted {
            if self.st != State::Up || f.len() < 24 + 8 + 8 { return None }
            let s = self.supp.as_ref()?;
            let h = &f[24..32];
            let pn = [h[7], h[6], h[5], h[4], h[1], h[0]];
            let num = pn.iter().fold(0u64, |a, &b| a << 8 | b as u64);
            let mut key = [0u8; 16];
            if group { if h[3] >> 6 != s.gtk_id || s.gtk_len < 16 || num <= self.rx_grp { return None } key.copy_from_slice(&s.gtk[..16]) }
            else { if num <= self.rx_uni { return None } key.copy_from_slice(s.tk()) }
            let n = f.len() - 40;
            plain[..n].copy_from_slice(&f[32..32 + n]);
            let mut mic = [0u8; 8]; mic.copy_from_slice(&f[f.len() - 8..]);
            let a2: [u8; 6] = self.bssid;
            if !ccm_open(&Aes::new(&key), &ccmp_nonce(0, &a2, &pn), &aad(f), &mut plain[..n], &mic) { return None }
            if group { self.rx_grp = num } else { self.rx_uni = num }
            n
        } else { let n = f.len() - 24; plain[..n].copy_from_slice(&f[24..]); n };
        if n < 8 || plain[..6] != SNAP { return None }
        if plain[6..8] == [0x88, 0x8E] {
            // Em Up so aceita a msg 3 repetida (com MIC): uma msg 1 forjada trocaria a chave.
            if encrypted || group || n < 8 + 99 || (self.st == State::Up && plain[8 + 5] & 1 == 0) { return None }
            let mut out = [0u8; 99 + RSN_IE.len()];
            match self.supp.as_mut()?.rx(&plain[8..n], &RSN_IE, &mut out) {
                Ok(len) => { self.send_llc([0x88, 0x8E], None, &out[..len], tx); if self.supp.as_ref()?.st == eapol::St::Done { self.st = State::Up } }
                Err(eapol::Err::Mic) if self.st == State::Key => self.drop_keys(State::Failed), // senha errada
                Err(_) => {}
            }
            return None;
        }
        // So entrega dados cifrados (nada de texto claro depois do handshake).
        let len = 14 + n - 8;
        if !encrypted || f[16..22] == self.mac || len > eth.len() { return None }
        eth[..6].copy_from_slice(&f[4..10]); eth[6..12].copy_from_slice(&f[16..22]);
        eth[12..14].copy_from_slice(&plain[6..8]); eth[14..len].copy_from_slice(&plain[8..n]);
        Some(len)
    }
    /// Monta e transmite um quadro de dados; `dst` = Some cifra com o TK.
    fn send_llc(&mut self, ethertype: [u8; 2], dst: Option<[u8; 6]>, body: &[u8], tx: &mut dyn FnMut(&[u8])) {
        let mut f = [0u8; MAX];
        let a3 = dst.unwrap_or(self.bssid);
        let start = if dst.is_some() { 32 } else { 24 };
        let n = 8 + body.len();
        if start + n + 8 > MAX { return }
        self.header(&mut f, 0x08, if dst.is_some() { 0x41 } else { 0x01 }, &a3);
        f[start..start + 6].copy_from_slice(&SNAP); f[start + 6..start + 8].copy_from_slice(&ethertype);
        f[start + 8..start + n].copy_from_slice(body);
        if dst.is_none() { return tx(&f[..start + n]) }
        let Some(s) = self.supp.as_ref() else { return };
        let mut key = [0u8; 16]; key.copy_from_slice(s.tk());
        self.tx_pn += 1;
        let p = self.tx_pn.to_be_bytes();
        let pn = [p[2], p[3], p[4], p[5], p[6], p[7]];
        f[24..32].copy_from_slice(&[pn[5], pn[4], 0, 0x20, pn[3], pn[2], pn[1], pn[0]]);
        let a = aad(&f);
        let mic = ccm_seal(&Aes::new(&key), &ccmp_nonce(0, &self.mac, &pn), &a, &mut f[32..32 + n]);
        f[32 + n..40 + n].copy_from_slice(&mic);
        tx(&f[..40 + n]);
    }
    /// Quadro Ethernet da pilha -> radio (so quando Up).
    pub fn send(&mut self, eth: &[u8], tx: &mut dyn FnMut(&[u8])) {
        if self.st != State::Up || eth.len() < 14 { return }
        let mut dst = [0u8; 6]; dst.copy_from_slice(&eth[..6]);
        self.send_llc([eth[12], eth[13]], Some(dst), &eth[14..], tx);
    }
}
