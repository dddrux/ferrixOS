//! Som do GBA: FIFO A/B (Direct Sound, alimentados por timer 0/1 + DMA) e canais PSG 1-4. Saida: PCM s16 estereo 48 kHz em `out`.
use alloc::vec::Vec;
pub const RATE: u32 = 48_000;
const CPU: u64 = 16_777_216;
#[derive(Clone, Copy, Default)]
struct Ch { on: bool, len: u16, lenen: bool, vol: u8, env_dir: bool, env_step: u8, env_t: u8, ph: u32, inc: u32, x: u16 }
pub struct Apu {
    pub out: Vec<i16>,
    fifo: [[i8; 32]; 2], head: [usize; 2], n: [usize; 2], cur: [i8; 2],
    c: [Ch; 4], lfsr: u16, nacc: u64, wpos: usize,
    acc: u64, fs_acc: u32, fs: u8,
    lp: [i32; 2], dc: [(i32, i32); 2],
    cnt_l: u16, cnt_h: u16, cnt_x: u16, wave: [u8; 32], nr: [u16; 4],
}
impl Apu {
    pub fn new() -> Apu { Apu { out: Vec::new(), fifo: [[0; 32]; 2], head: [0; 2], n: [0; 2], cur: [0; 2], c: [Ch::default(); 4], lfsr: 0x7FFF, nacc: 0, wpos: 0, acc: 0, fs_acc: 0, fs: 0, cnt_l: 0, cnt_h: 0, cnt_x: 0, wave: [0; 32], nr: [0; 4], lp: [0; 2], dc: [(0, 0); 2] } }
    fn push(&mut self, f: usize, v: u8) { if self.n[f] < 32 { let i = (self.head[f] + self.n[f]) & 31; self.fifo[f][i] = v as i8; self.n[f] += 1 } }
    /// Escrita de um byte nos registradores de som (offset 0x60..0xA7 dentro de IO). `io` ja contem o byte.
    pub fn write(&mut self, o: usize, v: u8, io: &[u8]) {
        let r16 = |a: usize| u16::from_le_bytes([io[a & !1], io[(a & !1) + 1]]);
        match o {
            0xA0..=0xA3 => self.push(0, v),
            0xA4..=0xA7 => self.push(1, v),
            0x90..=0x9F => { let i = (o - 0x90) * 2; self.wave[i] = v >> 4; self.wave[i + 1] = v & 15 }
            0x60..=0x85 => {
                let e = o & !1;
                match e { 0x62 => self.nr[0] = r16(e), 0x68 => self.nr[1] = r16(e), 0x78 => self.nr[3] = r16(e), _ => {} }
                match e {
                    0x80 => self.cnt_l = r16(e),
                    0x82 => { let h = r16(e); if h & 0x0800 != 0 { self.n[0] = 0; self.head[0] = 0; self.cur[0] = 0 } if h & 0x8000 != 0 { self.n[1] = 0; self.head[1] = 0; self.cur[1] = 0 } self.cnt_h = h & 0x770F }
                    0x84 => self.cnt_x = r16(e) & 0x80,
                    _ => {}
                }
                if o & 1 == 1 {
                    let x = r16(e);
                    match e {
                        0x64 | 0x6C | 0x74 | 0x7C => {
                            let k = match e { 0x64 => 0, 0x6C => 1, 0x74 => 2, _ => 3 };
                            let ch = &mut self.c[k];
                            ch.lenen = x & 0x4000 != 0;
                            if x & 0x8000 != 0 {
                                let (env, lreg) = match k { 0 => (r16(0x62), r16(0x62) & 63), 1 => (r16(0x68), r16(0x68) & 63), 2 => (0, 0), _ => (r16(0x78), r16(0x78) & 63) };
                                ch.on = true;
                                ch.len = if k == 2 { 256 - (r16(0x72) & 255) } else { 64 - lreg };
                                ch.vol = (env >> 12) as u8; ch.env_dir = env & 0x800 != 0; ch.env_step = ((env >> 8) & 7) as u8; ch.env_t = ch.env_step;
                                if k == 3 { self.lfsr = 0x7FFF }
                                if k == 2 { self.wpos = 0 }
                                if k < 2 && env & 0xF800 == 0 { ch.on = false }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    /// Overflow do timer `t` (0/1), `n` vezes. Devolve bits: 1 = FIFO A precisa de DMA, 2 = FIFO B.
    pub fn timer(&mut self, t: usize, n: u32) -> u8 {
        let mut need = 0;
        if self.cnt_x & 0x80 == 0 { return 0 }
        for f in 0..2 {
            if ((self.cnt_h >> (10 + f * 4)) & 1) as usize != t { continue }
            for _ in 0..n { if self.n[f] > 0 { self.cur[f] = self.fifo[f][self.head[f]]; self.head[f] = (self.head[f] + 1) & 31; self.n[f] -= 1 } }
            if self.n[f] <= 16 { need |= 1 << f }
        }
        need
    }
    fn frame_seq(&mut self) {
        self.fs = (self.fs + 1) & 7;
        for k in 0..4 {
            let ch = &mut self.c[k];
            if self.fs & 1 == 0 && ch.lenen && ch.len > 0 { ch.len -= 1; if ch.len == 0 { ch.on = false } }
            if self.fs == 7 && k != 2 && ch.env_step > 0 {
                if ch.env_t > 0 { ch.env_t -= 1 }
                if ch.env_t == 0 { ch.env_t = ch.env_step; if ch.env_dir { if ch.vol < 15 { ch.vol += 1 } } else if ch.vol > 0 { ch.vol -= 1 } }
            }
        }
    }
    fn psg(&mut self, io: &[u8]) -> (i32, i32) {
        let r16 = |a: usize| u16::from_le_bytes([io[a], io[a + 1]]);
        let mut o = [0i32; 4];
        for k in 0..2 {
            let ch = self.c[k];
            if !ch.on { continue }
            let x = (r16(if k == 0 { 0x64 } else { 0x6C }) & 0x7FF) as u64;
            let c = &mut self.c[k]; if c.x != x as u16 + 1 { c.x = x as u16 + 1; c.inc = ((131_072u64 << 32) / (2048 - x) / RATE as u64) as u32 } let inc = c.inc; c.ph = c.ph.wrapping_add(inc);
            let duty = [1u32, 2, 4, 6][((self.nr[k] >> 6) & 3) as usize];
            o[k] = (if (c.ph >> 29) < duty { ch.vol as i32 } else { 0 }) * 2 - 15;
        }
        let ch = self.c[2];
        if ch.on && r16(0x70) & 0x80 != 0 {
            let x = (r16(0x74) & 0x7FF) as u64;
            let c = &mut self.c[2]; if c.x != x as u16 + 1 { c.x = x as u16 + 1; c.inc = ((65_536u64 << 32) / (2048 - x) / RATE as u64) as u32 } let inc = c.inc; c.ph = c.ph.wrapping_add(inc);
            let s = (c.ph >> 27) as usize;
            let w = r16(0x72);
            let v = self.wave[s] as i32;
            let v = if w & 0x8000 != 0 { v * 3 / 4 } else { match (w >> 13) & 3 { 0 => 0, 1 => v, 2 => v / 2, _ => v / 4 } };
            o[2] = v * 2 - 15;
        }
        let ch = self.c[3];
        if ch.on {
            let n = r16(0x7C); let (r, s) = ((n & 7) as u64, ((n >> 4) & 15) as u32);
            let f = (1_048_576u64 >> (s + 1)) / (if r == 0 { 1 } else { 2 * r });
            self.nacc += f;
            while self.nacc >= RATE as u64 {
                self.nacc -= RATE as u64;
                let x = (self.lfsr ^ (self.lfsr >> 1)) & 1;
                self.lfsr = (self.lfsr >> 1) | (x << 14);
                if n & 8 != 0 { self.lfsr = (self.lfsr & !(1 << 6)) | (x << 6) }
            }
            o[3] = (if self.lfsr & 1 == 0 { ch.vol as i32 } else { 0 }) * 2 - 15;
        }
        let (mut l, mut r) = (0, 0);
        for k in 0..4 { if self.cnt_l >> (12 + k) & 1 != 0 && self.c[k].on { l += o[k] } if self.cnt_l >> (8 + k) & 1 != 0 && self.c[k].on { r += o[k] } }
        let (vl, vr) = (((self.cnt_l >> 4) & 7) as i32 + 1, (self.cnt_l & 7) as i32 + 1);
        let pv = match self.cnt_h & 3 { 0 => 1, 1 => 2, _ => 4 };
        (l * vl * pv * 32 / 4, r * vr * pv * 32 / 4)
    }
    /// Avanca `cyc` ciclos de CPU gerando amostras.
    pub fn run(&mut self, cyc: u32, io: &[u8]) {
        self.acc += cyc as u64 * RATE as u64;
        while self.acc >= CPU {
            self.acc -= CPU;
            self.fs_acc += 512; if self.fs_acc >= RATE { self.fs_acc -= RATE; self.frame_seq() }
            let (mut l, mut r) = (0i32, 0i32);
            if self.cnt_x & 0x80 != 0 {
                let (pl, pr) = self.psg(io); l += pl; r += pr;
                for f in 0..2 {
                    let s = self.cur[f] as i32 * if (self.cnt_h >> (2 + f)) & 1 != 0 { 128 } else { 64 };
                    if self.cnt_h >> (9 + f * 4) & 1 != 0 { l += s }
                    if self.cnt_h >> (8 + f * 4) & 1 != 0 { r += s }
                }
            }
            // filtro: passa-baixa (o Direct Sound de 13-21 kHz reamostrado chia) e remocao de DC (estalos ao ligar canal)
            for (k, v) in [&mut l, &mut r].into_iter().enumerate() {
                self.lp[k] += ((*v - self.lp[k]) * 5) >> 3;
                let (x1, y1) = self.dc[k]; let y = self.lp[k] - x1 + y1 - (y1 >> 9);
                self.dc[k] = (self.lp[k], y); *v = y;
            }
            if self.out.len() < 48_000 { self.out.push(l.clamp(-32768, 32767) as i16); self.out.push(r.clamp(-32768, 32767) as i16) }
        }
    }
}
#[cfg(test)] mod t {
    use crate::bus::Bus;
    #[test] fn quadrada_e_fifo_geram_som() {
        let mut b = Bus::new(&[]);
        b.write16(0x0400_0084, 0x80); b.write16(0x0400_0080, 0xFF77); b.write16(0x0400_0082, 2);
        b.write16(0x0400_0062, 0xF080); b.write16(0x0400_0064, 0x8400); // canal 1: vol 15, duty 50%
        b.tick(16_777_216 / 60);
        assert!(b.apu.out.len() >= 1500 && b.apu.out.iter().any(|&v| v > 500) && b.apu.out.iter().any(|&v| v < -500));
        let mut c = Bus::new(&[]);
        c.write16(0x0400_0084, 0x80); c.write16(0x0400_0082, 0x0304); // A: 100%, direita+esquerda, timer 0
        for i in 0..8 { c.write32(0x0400_00A0, 0x4040_4040 + i) }
        c.write16(0x0400_0100, 0xFF00); c.write16(0x0400_0102, 0x80); // timer 0 rapido
        c.tick(4096);
        assert!(c.apu.out.iter().any(|&v| v > 1000));
    }
}
