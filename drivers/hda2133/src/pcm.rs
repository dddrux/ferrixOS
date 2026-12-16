//! Formato PCM (registrador FMT do HDA) e gerador de seno em ponto fixo (sem FPU nem libm).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format { pub rate: u32, pub bits: u8, pub channels: u8 }

impl Format {
    pub const CD: Format = Format { rate: 44_100, bits: 16, channels: 2 };
    /// BASE[14] MULT[13:11] DIV[10:8] BITS[6:4] CHAN[3:0]; `None` se não suportado.
    pub fn encode(&self) -> Option<u16> {
        let (base, mult, div) = match self.rate {
            8_000 => (0, 0, 5), 11_025 => (1, 0, 3), 16_000 => (0, 0, 2), 22_050 => (1, 0, 1),
            32_000 => (0, 1, 2), 44_100 => (1, 0, 0), 48_000 => (0, 0, 0), 88_200 => (1, 1, 0),
            96_000 => (0, 1, 0), _ => return None,
        };
        let bits = match self.bits { 8 => 0, 16 => 1, 20 => 2, 24 => 3, 32 => 4, _ => return None };
        if self.channels == 0 || self.channels > 16 { return None; }
        Some((base << 14) | (mult << 11) | (div << 8) | (bits << 4) | (self.channels as u16 - 1))
    }
}

/// Seno de fase `phase` (Q16: 0..65535 = uma volta) → -65536..=65536 (Q16). Aproximação de Bhaskara, ~0,2% de erro.
pub fn sin_q16(phase: u32) -> i32 {
    let t = phase & 0xFFFF;
    let u = (t & 0x7FFF) as i64;
    let p = (u * (65536 - 2 * u)) >> 16;
    let y = ((32 * p) << 16) / ((5 << 16) - 8 * p);
    (if t >= 0x8000 { -y } else { y }) as i32
}

/// Nº de ciclos inteiros de `freq` Hz que cabem em `frames` quadros (mín. 1): o laço do DMA não estala.
pub fn cycles_for(freq: u32, rate: u32, frames: usize) -> u32 {
    if rate == 0 { return 1; }
    (((freq as u64 * frames as u64 + rate as u64 / 2) / rate as u64) as u32).max(1)
}

/// Preenche `buf` (PCM 16 bits intercalado) com `cycles` ciclos de seno e amplitude `amp` (0..=32767). `false` se não suportado.
pub fn fill_sine(buf: &mut [u8], f: &Format, cycles: u32, amp: i32) -> bool {
    if f.bits != 16 || f.channels == 0 { return false; }
    let fb = f.channels as usize * 2;
    let frames = buf.len() / fb;
    if frames == 0 { return false; }
    let amp = amp.clamp(0, 32767) as i64;
    for i in 0..frames {
        let ph = ((i as u64 * cycles as u64 * 65536) / frames as u64) as u32;
        let b = (((sin_q16(ph) as i64 * amp) >> 16) as i16).to_le_bytes();
        for ch in 0..f.channels as usize { buf[i * fb + ch * 2] = b[0]; buf[i * fb + ch * 2 + 1] = b[1]; }
    }
    true
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn cd() { assert_eq!(Format::CD.encode(), Some(0x4011)); }
    #[test] fn invalido() { assert_eq!(Format { rate: 12345, bits: 16, channels: 2 }.encode(), None); }
    #[test] fn seno() {
        assert_eq!(sin_q16(0), 0);
        assert!((sin_q16(0x4000) - 65536).abs() < 200 && (sin_q16(0xC000) + 65536).abs() < 200);
        assert!(sin_q16(0x2000) > 40000 && sin_q16(0x2000) < 50000); // sin(45°) ≈ 46341
    }
    #[test] fn ciclos() { assert_eq!(cycles_for(440, 44_100, 4096), 41); assert_eq!(cycles_for(1, 44_100, 10), 1); }
    #[test] fn preenche() {
        let mut b = [0u8; 4096];
        assert!(fill_sine(&mut b, &Format::CD, 8, 8000));
        assert_eq!(&b[0..4], &[0, 0, 0, 0]);
        let s = i16::from_le_bytes([b[64], b[65]]); // quadro 16 de 1024, 8 ciclos: fase 45°
        assert!(s > 5000 && s < 6500, "{s}");
        assert_eq!(&b[64..66], &b[66..68]); // canais iguais
        assert!(!fill_sine(&mut b, &Format { rate: 44_100, bits: 24, channels: 2 }, 8, 8000));
    }
}
