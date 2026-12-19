//! Logica compartilhada do rdesk (pura, testavel no PC): teclado, hora e bandeja. Cada app tem seu proprio crate (pkg/app-*).

const L1: &[u8] = b"1234567890-="; const L1S: &[u8] = b"!@#$%^&*()_+"; // codigos 2..=13
const L2: &[u8] = b"qwertyuiop[]"; const L2S: &[u8] = b"QWERTYUIOP{}"; // 16..=27
const L3: &[u8] = b"asdfghjkl;'`"; const L3S: &[u8] = b"ASDFGHJKL:\"~"; // 30..=41
const L4: &[u8] = b"\\zxcvbnm,./"; const L4S: &[u8] = b"|ZXCVBNM<>?"; // 43..=53

/// Tecla evdev (layout US) -> ASCII. 8 = backspace, 9 = tab, 10 = enter, 27 = esc. Teclado numerico incluido.
pub fn tecla(cd: u16, shift: bool) -> Option<u8> {
    let t = |base: u16, n: &[u8], s: &[u8]| -> Option<u8> { let k = (cd - base) as usize; Some(if shift { s[k] } else { n[k] }) };
    match cd {
        2..=13 => t(2, L1, L1S), 16..=27 => t(16, L2, L2S), 30..=41 => t(30, L3, L3S), 43..=53 => t(43, L4, L4S),
        57 => Some(b' '), 28 | 96 => Some(10), 14 => Some(8), 15 => Some(9), 1 => Some(27),
        71..=73 => Some(b"789"[(cd - 71) as usize]), 75..=77 => Some(b"456"[(cd - 75) as usize]), 79..=81 => Some(b"123"[(cd - 79) as usize]),
        82 => Some(b'0'), 83 => Some(b'.'), 74 => Some(b'-'), 78 => Some(b'+'), 55 => Some(b'*'), 98 => Some(b'/'),
        _ => None,
    }
}

/// (hora, minuto, segundo) de um instante em segundos desde 1970 (a hora que o RTC do Ferrix informa).
/// (dia, mes, ano) de um instante em segundos desde 1970 (algoritmo civil_from_days).
pub fn data(epoch: u32) -> (u32, u32, u32) {
    let z = (epoch / 86400) as i64 + 719468; let era = z / 146097; let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let d = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (d as u32, m as u32, (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as u32)
}
pub fn hora(epoch: u32) -> (u32, u32, u32) { let s = epoch % 86400; (s / 3600, s % 3600 / 60, s % 60) }
pub fn hhmm(epoch: u32, o: &mut [u8; 5]) {
    let (h, m, _) = hora(epoch);
    *o = [b'0' + (h / 10) as u8, b'0' + (h % 10) as u8, b':', b'0' + (m / 10) as u8, b'0' + (m % 10) as u8];
}

/// Dados do painel: Wi-Fi (/proc/wifi) e volume (/proc/volume).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bandeja { pub wifi: u8, pub ssid: [u8; 16], pub sl: usize, pub vol: u8, pub mudo: bool } // wifi: 0 sem conexao, 1 conectando, 2 conectado
impl Bandeja {
    pub const fn nova() -> Bandeja { Bandeja { wifi: 0, ssid: [0; 16], sl: 0, vol: 0, mudo: false } }
    /// `b` = conteudo de /proc/wifi ("state up\nssid X\nip ...").
    pub fn ler_wifi(&mut self, b: &[u8]) {
        self.wifi = 0; self.sl = 0;
        for l in b.split(|&c| c == b'\n') {
            if let Some(v) = l.strip_prefix(b"state ") { self.wifi = match v { b"up" => 2, b"conn" | b"scan" => 1, _ => 0 } }
            else if let Some(v) = l.strip_prefix(b"ssid ") {
                let n = v.len().min(16); self.sl = n;
                for k in 0..n { self.ssid[k] = if v[k].is_ascii_graphic() || v[k] == b' ' { v[k] } else { b'?' } }
            }
        }
    }
    /// `b` = conteudo de /proc/volume ("vol 70\nmute 0").
    pub fn ler_vol(&mut self, b: &[u8]) {
        for l in b.split(|&c| c == b'\n') {
            if let Some(v) = l.strip_prefix(b"vol ") { let mut n = 0u32; for &c in v { if c.is_ascii_digit() { n = (n * 10 + (c - b'0') as u32).min(100) } } self.vol = n as u8 }
            else if let Some(v) = l.strip_prefix(b"mute ") { self.mudo = v.first() == Some(&b'1') }
        }
    }
    pub fn wifi_txt(&self, o: &mut [u8; 20]) -> usize {
        let (a, b): (&[u8], &[u8]) = match self.wifi { 2 => (b"Wi-Fi: ", &self.ssid[..self.sl.min(8)]), 1 => (b"Wi-Fi: ...", b""), _ => (b"Wi-Fi: off", b"") };
        o[..a.len()].copy_from_slice(a); o[a.len()..a.len() + b.len()].copy_from_slice(b); a.len() + b.len()
    }
    pub fn vol_txt(&self, o: &mut [u8; 10]) -> usize {
        if self.mudo { o[..8].copy_from_slice(b"Vol mudo"); return 8 }
        o[..4].copy_from_slice(b"Vol "); let (mut n, v) = (4, self.vol as u32);
        if v >= 100 { o[n..n + 3].copy_from_slice(b"100"); n += 3 } else { if v >= 10 { o[n] = b'0' + (v / 10) as u8; n += 1 } o[n] = b'0' + (v % 10) as u8; n += 1 }
        o[n] = b'%'; n + 1
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn teclas() {
        assert_eq!(tecla(30, false), Some(b'a')); assert_eq!(tecla(30, true), Some(b'A')); assert_eq!(tecla(2, true), Some(b'!'));
        assert_eq!(tecla(53, false), Some(b'/')); assert_eq!(tecla(43, false), Some(b'\\')); assert_eq!(tecla(41, true), Some(b'~'));
        assert_eq!(tecla(28, false), Some(10)); assert_eq!(tecla(82, false), Some(b'0')); assert_eq!(tecla(81, false), Some(b'3')); assert_eq!(tecla(60, false), None);
        for cd in 0..=255u16 { let _ = tecla(cd, true); let _ = tecla(cd, false); } // nunca entra em panico
    }
    #[test] fn relogio() { let mut o = [0u8; 5]; hhmm(86400 + 13 * 3600 + 5 * 60 + 9, &mut o); assert_eq!(&o, b"13:05"); assert_eq!(hora(59), (0, 0, 59)); }
    #[test] fn bandeja() {
        let mut b = Bandeja::nova(); b.ler_wifi(b"state up\nssid Casa\nip 192.168.0.5\nap 3 1 Outra\n"); b.ler_vol(b"vol 70\nmute 0\n");
        let (mut w, mut v) = ([0u8; 20], [0u8; 10]); let (nw, nv) = (b.wifi_txt(&mut w), b.vol_txt(&mut v));
        assert_eq!(&w[..nw], b"Wi-Fi: Casa"); assert_eq!(&v[..nv], b"Vol 70%");
        b.ler_wifi(b"state down\nssid \n"); b.ler_vol(b"vol 100\nmute 1\n");
        let (nw, nv) = (b.wifi_txt(&mut w), b.vol_txt(&mut v)); assert_eq!(&w[..nw], b"Wi-Fi: off"); assert_eq!(&v[..nv], b"Vol mudo");
        b.ler_vol(b"vol 100\nmute 0\n"); let nv = b.vol_txt(&mut v); assert_eq!(&v[..nv], b"Vol 100%");
        b.ler_wifi(b"state up\nssid longonomedarede12345\n"); let nw = b.wifi_txt(&mut w); assert_eq!(&w[..nw], b"Wi-Fi: longonom");
    }
}
