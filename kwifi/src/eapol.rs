//! Supplicant do 4-way handshake WPA2-PSK (CCMP, key descriptor version 2). Trabalha so com o corpo EAPOL (sem cabecalho Ethernet).
use crate::crypto::{derive_ptk, hmac_sha1, key_unwrap};

const KI_VER: u16 = 0x0007; const KI_PAIR: u16 = 0x0008; const KI_ACK: u16 = 0x0080;
const KI_MIC: u16 = 0x0100; const KI_SEC: u16 = 0x0200; const KI_ENC: u16 = 0x1000;
const HDR: usize = 99;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Err { Short, Bad, Mic, Replay, Wrap }
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum St { Idle, GotMsg1, Done }

pub struct Supp {
    pmk: [u8; 32], aa: [u8; 6], spa: [u8; 6], snonce: [u8; 32], anonce: [u8; 32],
    pub ptk: [u8; 48], replay: u64, pub st: St,
    pub gtk: [u8; 32], pub gtk_len: usize, pub gtk_id: u8,
}
impl Supp {
    /// `snonce`: 32 bytes aleatorios (use TSC + PIT + RTC misturados com sha1 se nao houver RNG melhor).
    pub fn new(pmk: [u8; 32], aa: [u8; 6], spa: [u8; 6], snonce: [u8; 32]) -> Supp {
        Supp { pmk, aa, spa, snonce, anonce: [0; 32], ptk: [0; 48], replay: 0, st: St::Idle, gtk: [0; 32], gtk_len: 0, gtk_id: 0 }
    }
    /// TK (chave temporal CCMP, 16 bytes) valida depois de `st == Done`.
    pub fn tk(&self) -> &[u8] { &self.ptk[32..48] }
    fn kck(&self) -> &[u8] { &self.ptk[..16] }

    fn reply(&self, out: &mut [u8], info: u16, replay: u64, nonce: &[u8; 32], data: &[u8]) -> usize {
        let n = HDR + data.len();
        for b in out[..n].iter_mut() { *b = 0; }
        out[0] = 2; out[1] = 3; out[2..4].copy_from_slice(&((n - 4) as u16).to_be_bytes());
        out[4] = 2; out[5..7].copy_from_slice(&info.to_be_bytes());
        out[9..17].copy_from_slice(&replay.to_be_bytes()); out[17..49].copy_from_slice(nonce);
        out[97..99].copy_from_slice(&(data.len() as u16).to_be_bytes()); out[HDR..n].copy_from_slice(data);
        let mic = hmac_sha1(self.kck(), &[&out[..n]]);
        out[81..97].copy_from_slice(&mic[..16]);
        n
    }
    fn mic_ok(&self, f: &[u8]) -> bool {
        let m = hmac_sha1(self.kck(), &[&f[..81], &[0u8; 16], &f[97..]]);
        m[..16] == f[81..97]
    }

    /// Processa uma mensagem EAPOL-Key vinda do AP. `rsn_ie`: o IE RSN (com tag e tamanho) enviado na associacao.
    /// Escreve a resposta em `out` (>= 99 + rsn_ie.len()) e devolve o tamanho; envie-a ao AP como quadro EAPOL (0x888E).
    pub fn rx(&mut self, f: &[u8], rsn_ie: &[u8], out: &mut [u8]) -> Result<usize, Err> {
        if f.len() < HDR || f[1] != 3 || f[4] != 2 { return Err(Err::Bad); }
        let dl = u16::from_be_bytes([f[97], f[98]]) as usize;
        if f.len() < HDR + dl { return Err(Err::Short); }
        let f = &f[..HDR + dl];
        let info = u16::from_be_bytes([f[5], f[6]]);
        let rc = u64::from_be_bytes([f[9], f[10], f[11], f[12], f[13], f[14], f[15], f[16]]);
        if info & KI_VER != 2 || info & KI_PAIR == 0 || info & KI_ACK == 0 { return Err(Err::Bad); }
        if info & KI_MIC == 0 {
            // Mensagem 1: ANonce -> deriva o PTK, responde mensagem 2 (SNonce + RSN IE + MIC).
            self.anonce.copy_from_slice(&f[17..49]);
            self.ptk = derive_ptk(&self.pmk, &self.aa, &self.spa, &self.anonce, &self.snonce);
            self.replay = rc; self.st = St::GotMsg1;
            let sn = self.snonce;
            return Ok(self.reply(out, 2 | KI_PAIR | KI_MIC, rc, &sn, rsn_ie));
        }
        // Mensagem 3: confere MIC, ANonce e contador; abre o GTK; responde mensagem 4.
        if self.st == St::Idle || info & KI_ENC == 0 { return Err(Err::Bad); }
        if !self.mic_ok(f) { return Err(Err::Mic); }
        if rc <= self.replay { return Err(Err::Replay); }
        if f[17..49] != self.anonce { return Err(Err::Bad); }
        let mut buf = [0u8; 256];
        if dl > 264 || dl < 24 { return Err(Err::Short); }
        let mut kek = [0u8; 16]; kek.copy_from_slice(&self.ptk[16..32]);
        if !key_unwrap(&kek, &f[HDR..], &mut buf) { return Err(Err::Wrap); }
        let d = &buf[..dl - 8];
        let mut i = 0;
        while i + 2 <= d.len() {
            let (t, l) = (d[i], d[i + 1] as usize);
            if t == 0xDD && l == 0 { break; }
            if i + 2 + l > d.len() { break; }
            let e = &d[i + 2..i + 2 + l];
            if t == 0xDD && l >= 6 && e[..4] == [0x00, 0x0F, 0xAC, 0x01] {
                self.gtk_id = e[4] & 3;
                self.gtk_len = (l - 6).min(32);
                let gl = self.gtk_len; self.gtk[..gl].copy_from_slice(&e[6..6 + gl]);
            }
            i += 2 + l;
        }
        self.replay = rc; self.st = St::Done;
        Ok(self.reply(out, 2 | KI_PAIR | KI_MIC | KI_SEC, rc, &[0u8; 32], &[]))
    }
}
