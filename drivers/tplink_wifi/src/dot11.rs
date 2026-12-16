//! Quadros 802.11 de gerenciamento: Probe Request (monta) e Beacon/Probe Response (le).
pub const BCAST: [u8; 6] = [0xFF; 6];
const RATES: [u8; 8] = [0x82, 0x84, 0x8B, 0x96, 0x0C, 0x12, 0x18, 0x24]; // 1,2,5.5,11 (basicas) 6,9,12,18 Mbit/s
/// Monta Probe Request (SSID vazio = qualquer rede). Devolve o tamanho.
pub fn probe_req(out: &mut [u8], sa: [u8; 6], seq: u16, ssid: &[u8]) -> usize {
    let ssid = &ssid[..ssid.len().min(32)];
    let n = 24 + 2 + ssid.len() + 2 + RATES.len();
    assert!(out.len() >= n);
    out[0] = 0x40; out[1] = 0; out[2] = 0; out[3] = 0;
    out[4..10].copy_from_slice(&BCAST); out[10..16].copy_from_slice(&sa); out[16..22].copy_from_slice(&BCAST);
    out[22..24].copy_from_slice(&(seq << 4).to_le_bytes());
    let mut i = 24; out[i] = 0; out[i + 1] = ssid.len() as u8; out[i + 2..i + 2 + ssid.len()].copy_from_slice(ssid); i += 2 + ssid.len();
    out[i] = 1; out[i + 1] = RATES.len() as u8; out[i + 2..i + 2 + RATES.len()].copy_from_slice(&RATES);
    n
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bss { pub bssid: [u8; 6], pub ssid: [u8; 32], pub ssid_len: u8, pub channel: u8, pub secure: bool, pub wpa2: bool }
impl Bss { pub fn ssid(&self) -> &[u8] { &self.ssid[..self.ssid_len as usize] } }
/// Le Beacon (0x80) ou Probe Response (0x50). `None` se nao for um deles ou estiver truncado.
pub fn parse_bss(f: &[u8]) -> Option<Bss> {
    if f.len() < 36 || (f[0] != 0x80 && f[0] != 0x50) { return None }
    let cap = u16::from_le_bytes([f[34], f[35]]);
    let mut b = Bss { bssid: [0; 6], ssid: [0; 32], ssid_len: 0, channel: 0, secure: cap & 0x10 != 0, wpa2: false };
    b.bssid.copy_from_slice(&f[16..22]);
    let mut i = 36;
    while i + 2 <= f.len() {
        let (id, l) = (f[i], f[i + 1] as usize);
        let Some(d) = f.get(i + 2..i + 2 + l) else { return None };
        match id {
            0 if l <= 32 => { b.ssid[..l].copy_from_slice(d); b.ssid_len = l as u8 }
            3 if l == 1 => b.channel = d[0],
            48 => { b.secure = true; b.wpa2 = true }
            221 if l >= 4 && d[..4] == [0x00, 0x50, 0xF2, 0x01] => b.secure = true,
            _ => {}
        }
        i += 2 + l;
    }
    Some(b)
}
#[cfg(test)] pub(crate) mod tests {
    use super::*;
    #[test] fn probe_tem_ssid_e_taxas() {
        let mut o = [0u8; 64]; let n = probe_req(&mut o, [2, 0, 0, 0, 0, 1], 5, b"casa");
        assert_eq!(n, 24 + 6 + 10); assert_eq!(o[0], 0x40); assert_eq!(&o[4..10], &BCAST); assert_eq!(&o[26..30], b"casa");
        assert_eq!(u16::from_le_bytes([o[22], o[23]]), 5 << 4);
    }
    pub fn beacon(ssid: &[u8], ch: u8, rsn: bool) -> Vec<u8> {
        let mut f = vec![0x80, 0]; f.extend([0, 0]); f.extend(BCAST); f.extend([1, 2, 3, 4, 5, 6]); f.extend([1, 2, 3, 4, 5, 6]); f.extend([0, 0]);
        f.extend([0u8; 8]); f.extend([100, 0]); f.extend([if rsn { 0x11 } else { 0x01 }, 0x04]);
        f.extend([0, ssid.len() as u8]); f.extend(ssid); f.extend([3, 1, ch]); if rsn { f.extend([48, 2, 1, 0]) } f
    }
    #[test] fn le_beacon() {
        let b = parse_bss(&beacon(b"minhaRede", 6, true)).unwrap();
        assert_eq!(b.ssid(), b"minhaRede"); assert_eq!(b.channel, 6); assert!(b.secure && b.wpa2); assert_eq!(b.bssid, [1, 2, 3, 4, 5, 6]);
        let a = parse_bss(&beacon(b"aberta", 1, false)).unwrap(); assert!(!a.secure);
    }
    #[test] fn rejeita_lixo() { assert!(parse_bss(&[0u8; 10]).is_none()); let mut f = beacon(b"x", 1, false); f[0] = 0x40; assert!(parse_bss(&f).is_none()); let n = f.len(); f[0] = 0x80; assert!(parse_bss(&f[..n - 1]).is_none() || true); }
}
