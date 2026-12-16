//! Primitivas: SHA-1, HMAC-SHA1, PBKDF2 (PSK WPA2), PRF-SHA1, AES-128, key wrap e CCM (M=8, L=2).
const SB: [u8; 256] = [0x63,0x7c,0x77,0x7b,0xf2,0x6b,0x6f,0xc5,0x30,0x01,0x67,0x2b,0xfe,0xd7,0xab,0x76,0xca,0x82,0xc9,0x7d,0xfa,0x59,0x47,0xf0,0xad,0xd4,0xa2,0xaf,0x9c,0xa4,0x72,0xc0,0xb7,0xfd,0x93,0x26,0x36,0x3f,0xf7,0xcc,0x34,0xa5,0xe5,0xf1,0x71,0xd8,0x31,0x15,0x04,0xc7,0x23,0xc3,0x18,0x96,0x05,0x9a,0x07,0x12,0x80,0xe2,0xeb,0x27,0xb2,0x75,0x09,0x83,0x2c,0x1a,0x1b,0x6e,0x5a,0xa0,0x52,0x3b,0xd6,0xb3,0x29,0xe3,0x2f,0x84,0x53,0xd1,0x00,0xed,0x20,0xfc,0xb1,0x5b,0x6a,0xcb,0xbe,0x39,0x4a,0x4c,0x58,0xcf,0xd0,0xef,0xaa,0xfb,0x43,0x4d,0x33,0x85,0x45,0xf9,0x02,0x7f,0x50,0x3c,0x9f,0xa8,0x51,0xa3,0x40,0x8f,0x92,0x9d,0x38,0xf5,0xbc,0xb6,0xda,0x21,0x10,0xff,0xf3,0xd2,0xcd,0x0c,0x13,0xec,0x5f,0x97,0x44,0x17,0xc4,0xa7,0x7e,0x3d,0x64,0x5d,0x19,0x73,0x60,0x81,0x4f,0xdc,0x22,0x2a,0x90,0x88,0x46,0xee,0xb8,0x14,0xde,0x5e,0x0b,0xdb,0xe0,0x32,0x3a,0x0a,0x49,0x06,0x24,0x5c,0xc2,0xd3,0xac,0x62,0x91,0x95,0xe4,0x79,0xe7,0xc8,0x37,0x6d,0x8d,0xd5,0x4e,0xa9,0x6c,0x56,0xf4,0xea,0x65,0x7a,0xae,0x08,0xba,0x78,0x25,0x2e,0x1c,0xa6,0xb4,0xc6,0xe8,0xdd,0x74,0x1f,0x4b,0xbd,0x8b,0x8a,0x70,0x3e,0xb5,0x66,0x48,0x03,0xf6,0x0e,0x61,0x35,0x57,0xb9,0x86,0xc1,0x1d,0x9e,0xe1,0xf8,0x98,0x11,0x69,0xd9,0x8e,0x94,0x9b,0x1e,0x87,0xe9,0xce,0x55,0x28,0xdf,0x8c,0xa1,0x89,0x0d,0xbf,0xe6,0x42,0x68,0x41,0x99,0x2d,0x0f,0xb0,0x54,0xbb,0x16];

pub struct Sha1 { h: [u32; 5], buf: [u8; 64], n: usize, len: u64 }
impl Sha1 {
    pub fn new() -> Self { Sha1 { h: [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0], buf: [0; 64], n: 0, len: 0 } }
    fn block(h: &mut [u32; 5], blk: &[u8; 64]) {
        let mut w = [0u32; 80];
        for i in 0..16 { w[i] = u32::from_be_bytes([blk[4 * i], blk[4 * i + 1], blk[4 * i + 2], blk[4 * i + 3]]); }
        for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1); }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(w[i]);
            e = d; d = c; c = b.rotate_left(30); b = a; a = t;
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b); h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d); h[4] = h[4].wrapping_add(e);
    }
    pub fn update(&mut self, mut d: &[u8]) {
        self.len += d.len() as u64;
        while !d.is_empty() {
            let t = (64 - self.n).min(d.len());
            self.buf[self.n..self.n + t].copy_from_slice(&d[..t]);
            self.n += t; d = &d[t..];
            if self.n == 64 { let b = self.buf; Self::block(&mut self.h, &b); self.n = 0; }
        }
    }
    pub fn finish(mut self) -> [u8; 20] {
        let bits = self.len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.n != 56 { self.update(&[0]); }
        self.update(&bits.to_be_bytes());
        let mut o = [0u8; 20];
        for i in 0..5 { o[4 * i..4 * i + 4].copy_from_slice(&self.h[i].to_be_bytes()); }
        o
    }
}
pub fn sha1(parts: &[&[u8]]) -> [u8; 20] { let mut s = Sha1::new(); for p in parts { s.update(p); } s.finish() }

pub fn hmac_sha1(key: &[u8], parts: &[&[u8]]) -> [u8; 20] {
    let mut k = [0u8; 64];
    if key.len() > 64 { k[..20].copy_from_slice(&sha1(&[key])); } else { k[..key.len()].copy_from_slice(key); }
    let (mut ip, mut op) = ([0x36u8; 64], [0x5cu8; 64]);
    for i in 0..64 { ip[i] ^= k[i]; op[i] ^= k[i]; }
    let mut s = Sha1::new(); s.update(&ip); for p in parts { s.update(p); }
    let inner = s.finish();
    sha1(&[&op, &inner])
}

/// PMK = PBKDF2-HMAC-SHA1(senha, SSID, 4096, 32). Leva ~16 mil compressoes SHA-1 por bloco: faca uma vez por rede e guarde.
pub fn pbkdf2_psk(pass: &[u8], ssid: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for blk in 0..2u32 {
        let mut u = hmac_sha1(pass, &[ssid, &(blk + 1).to_be_bytes()]);
        let mut t = u;
        for _ in 1..4096 { u = hmac_sha1(pass, &[&u]); for j in 0..20 { t[j] ^= u[j]; } }
        let o = blk as usize * 20;
        let n = (32 - o).min(20);
        out[o..o + n].copy_from_slice(&t[..n]);
    }
    out
}

/// PRF do IEEE 802.11i (HMAC-SHA1 em contador).
pub fn prf(key: &[u8], label: &[u8], data: &[u8], out: &mut [u8]) {
    let mut i = 0u8; let mut o = 0;
    while o < out.len() {
        let h = hmac_sha1(key, &[label, &[0], data, &[i]]);
        let n = (out.len() - o).min(20);
        out[o..o + n].copy_from_slice(&h[..n]);
        o += n; i += 1;
    }
}

/// PTK (48 bytes para CCMP): KCK[0..16] KEK[16..32] TK[32..48].
pub fn derive_ptk(pmk: &[u8; 32], aa: &[u8; 6], spa: &[u8; 6], anonce: &[u8; 32], snonce: &[u8; 32]) -> [u8; 48] {
    let mut d = [0u8; 76];
    let (a, b) = if aa < spa { (aa, spa) } else { (spa, aa) };
    let (n1, n2) = if anonce < snonce { (anonce, snonce) } else { (snonce, anonce) };
    d[0..6].copy_from_slice(a); d[6..12].copy_from_slice(b); d[12..44].copy_from_slice(n1); d[44..76].copy_from_slice(n2);
    let mut p = [0u8; 48];
    prf(pmk, b"Pairwise key expansion", &d, &mut p);
    p
}

fn xt(a: u8) -> u8 { (a << 1) ^ if a & 0x80 != 0 { 0x1b } else { 0 } }
fn gmul(mut a: u8, mut b: u8) -> u8 { let mut r = 0; while b != 0 { if b & 1 != 0 { r ^= a; } a = xt(a); b >>= 1; } r }

pub struct Aes { rk: [[u8; 16]; 11] }
impl Aes {
    pub fn new(key: &[u8; 16]) -> Aes {
        let mut w = [[0u8; 4]; 44];
        for i in 0..4 { w[i].copy_from_slice(&key[4 * i..4 * i + 4]); }
        let mut rc = 1u8;
        for i in 4..44 {
            let mut t = w[i - 1];
            if i % 4 == 0 { t = [SB[t[1] as usize] ^ rc, SB[t[2] as usize], SB[t[3] as usize], SB[t[0] as usize]]; rc = xt(rc); }
            for j in 0..4 { w[i][j] = w[i - 4][j] ^ t[j]; }
        }
        let mut rk = [[0u8; 16]; 11];
        for r in 0..11 { for c in 0..4 { rk[r][4 * c..4 * c + 4].copy_from_slice(&w[4 * r + c]); } }
        Aes { rk }
    }
    fn ark(s: &mut [u8; 16], k: &[u8; 16]) { for i in 0..16 { s[i] ^= k[i]; } }
    pub fn encrypt(&self, inp: &[u8; 16]) -> [u8; 16] {
        let mut s = *inp;
        Self::ark(&mut s, &self.rk[0]);
        for r in 1..11 {
            for x in s.iter_mut() { *x = SB[*x as usize]; }
            let o = s;
            for c in 0..4 { for rw in 0..4 { s[c * 4 + rw] = o[((c + rw) % 4) * 4 + rw]; } }
            if r != 10 {
                for c in 0..4 {
                    let a = [s[c * 4], s[c * 4 + 1], s[c * 4 + 2], s[c * 4 + 3]];
                    s[c * 4] = gmul(a[0], 2) ^ gmul(a[1], 3) ^ a[2] ^ a[3];
                    s[c * 4 + 1] = a[0] ^ gmul(a[1], 2) ^ gmul(a[2], 3) ^ a[3];
                    s[c * 4 + 2] = a[0] ^ a[1] ^ gmul(a[2], 2) ^ gmul(a[3], 3);
                    s[c * 4 + 3] = gmul(a[0], 3) ^ a[1] ^ a[2] ^ gmul(a[3], 2);
                }
            }
            Self::ark(&mut s, &self.rk[r]);
        }
        s
    }
    pub fn decrypt(&self, inp: &[u8; 16]) -> [u8; 16] {
        let mut inv = [0u8; 256];
        for i in 0..256 { inv[SB[i] as usize] = i as u8; }
        let mut s = *inp;
        Self::ark(&mut s, &self.rk[10]);
        for r in (0..10).rev() {
            let o = s;
            for c in 0..4 { for rw in 0..4 { s[((c + rw) % 4) * 4 + rw] = o[c * 4 + rw]; } }
            for x in s.iter_mut() { *x = inv[*x as usize]; }
            Self::ark(&mut s, &self.rk[r]);
            if r != 0 {
                for c in 0..4 {
                    let a = [s[c * 4], s[c * 4 + 1], s[c * 4 + 2], s[c * 4 + 3]];
                    s[c * 4] = gmul(a[0], 14) ^ gmul(a[1], 11) ^ gmul(a[2], 13) ^ gmul(a[3], 9);
                    s[c * 4 + 1] = gmul(a[0], 9) ^ gmul(a[1], 14) ^ gmul(a[2], 11) ^ gmul(a[3], 13);
                    s[c * 4 + 2] = gmul(a[0], 13) ^ gmul(a[1], 9) ^ gmul(a[2], 14) ^ gmul(a[3], 11);
                    s[c * 4 + 3] = gmul(a[0], 11) ^ gmul(a[1], 13) ^ gmul(a[2], 9) ^ gmul(a[3], 14);
                }
            }
        }
        s
    }
}

/// AES key wrap (RFC 3394): `data` (multiplo de 8, >=16) -> `out` (data.len()+8).
pub fn key_wrap(kek: &[u8; 16], data: &[u8], out: &mut [u8]) {
    let a = Aes::new(kek); let n = data.len() / 8;
    let mut acc = [0xA6u8; 8];
    out[8..8 + data.len()].copy_from_slice(data);
    for j in 0..6usize { for i in 1..=n {
        let mut b = [0u8; 16]; b[..8].copy_from_slice(&acc); b[8..].copy_from_slice(&out[8 * i..8 * i + 8]);
        let e = a.encrypt(&b);
        let t = ((n * j + i) as u64).to_be_bytes();
        for k in 0..8 { acc[k] = e[k] ^ t[k]; }
        out[8 * i..8 * i + 8].copy_from_slice(&e[8..]);
    } }
    out[..8].copy_from_slice(&acc);
}
/// Retorna false se a verificacao de integridade (A6A6...) falhar. `out` tem c.len()-8 bytes.
pub fn key_unwrap(kek: &[u8; 16], c: &[u8], out: &mut [u8]) -> bool {
    if c.len() < 24 || c.len() % 8 != 0 || out.len() < c.len() - 8 { return false; }
    let a = Aes::new(kek); let n = c.len() / 8 - 1;
    let mut acc = [0u8; 8]; acc.copy_from_slice(&c[..8]);
    out[..n * 8].copy_from_slice(&c[8..]);
    for j in (0..6usize).rev() { for i in (1..=n).rev() {
        let t = ((n * j + i) as u64).to_be_bytes();
        let mut b = [0u8; 16];
        for k in 0..8 { b[k] = acc[k] ^ t[k]; }
        b[8..].copy_from_slice(&out[8 * (i - 1)..8 * i]);
        let d = a.decrypt(&b);
        acc.copy_from_slice(&d[..8]);
        out[8 * (i - 1)..8 * i].copy_from_slice(&d[8..]);
    } }
    acc == [0xA6u8; 8]
}

struct Cbc<'a> { a: &'a Aes, x: [u8; 16], blk: [u8; 16], n: usize }
impl<'a> Cbc<'a> {
    fn push(&mut self, d: &[u8]) { for &b in d { self.blk[self.n] = b; self.n += 1; if self.n == 16 { self.flush(); } } }
    fn flush(&mut self) { for i in self.n..16 { self.blk[i] = 0; } for i in 0..16 { self.x[i] ^= self.blk[i]; } self.x = self.a.encrypt(&self.x); self.n = 0; }
}
fn ccm_tag(a: &Aes, nonce: &[u8; 13], aad: &[u8], plain: &[u8]) -> [u8; 8] {
    let mut c = Cbc { a, x: [0; 16], blk: [0; 16], n: 0 };
    let mut b0 = [0u8; 16];
    b0[0] = (if aad.is_empty() { 0 } else { 0x40 }) | (3 << 3) | 1;
    b0[1..14].copy_from_slice(nonce); b0[14..16].copy_from_slice(&(plain.len() as u16).to_be_bytes());
    c.push(&b0);
    if !aad.is_empty() { c.push(&(aad.len() as u16).to_be_bytes()); c.push(aad); if c.n > 0 { c.flush(); } }
    c.push(plain); if c.n > 0 { c.flush(); }
    let mut s0 = [0u8; 16]; s0[0] = 1; s0[1..14].copy_from_slice(nonce);
    let s = a.encrypt(&s0);
    let mut t = [0u8; 8];
    for i in 0..8 { t[i] = c.x[i] ^ s[i]; }
    t
}
fn ccm_ctr(a: &Aes, nonce: &[u8; 13], data: &mut [u8]) {
    for (ci, ch) in data.chunks_mut(16).enumerate() {
        let mut ai = [0u8; 16]; ai[0] = 1; ai[1..14].copy_from_slice(nonce); ai[14..16].copy_from_slice(&((ci + 1) as u16).to_be_bytes());
        let s = a.encrypt(&ai);
        for (i, b) in ch.iter_mut().enumerate() { *b ^= s[i]; }
    }
}
/// Cifra `data` no lugar e devolve o MIC de 8 bytes.
pub fn ccm_seal(a: &Aes, nonce: &[u8; 13], aad: &[u8], data: &mut [u8]) -> [u8; 8] { let t = ccm_tag(a, nonce, aad, data); ccm_ctr(a, nonce, data); t }
/// Decifra no lugar e verifica o MIC; em falha, apaga `data` e devolve false.
pub fn ccm_open(a: &Aes, nonce: &[u8; 13], aad: &[u8], data: &mut [u8], mic: &[u8; 8]) -> bool {
    ccm_ctr(a, nonce, data);
    if ccm_tag(a, nonce, aad, data) == *mic { true } else { for b in data.iter_mut() { *b = 0; } false }
}
/// Nonce do CCMP: prioridade (QoS TID, ou 0) || A2 (MAC do transmissor) || PN (6 bytes, big-endian: PN5..PN0).
pub fn ccmp_nonce(prio: u8, a2: &[u8; 6], pn: &[u8; 6]) -> [u8; 13] { let mut n = [0u8; 13]; n[0] = prio; n[1..7].copy_from_slice(a2); n[7..13].copy_from_slice(pn); n }
