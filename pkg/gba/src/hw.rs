//! Hardware em volta da CPU: interrupcoes, timers e DMA.
use crate::bus::Bus;
pub const IE: usize = 0x200;
pub const IF: usize = 0x202;
pub const IME: usize = 0x208;
/// Trecho da BIOS a partir de 0x18: salva registradores, chama o tratador em [0x03007FFC] e retorna.
pub const BIOS_IRQ: [u32; 6] = [0xE92D_500F, 0xE3A0_0301, 0xE28F_E000, 0xE510_F004, 0xE8BD_500F, 0xE25E_F004];
impl Bus {
    pub fn raise(&mut self, bits: u16) { let v = self.io16(IF) | bits; self.set_io16(IF, v) }
    pub fn pending(&self) -> bool { self.io16(IE) & self.io16(IF) != 0 }
    pub(crate) fn io_write8(&mut self, o: usize, v: u8) {
        if o >= 0x400 { return }
        match o {
            0x202 | 0x203 => self.io[o] &= !v, // IF: escrever 1 reconhece
            0x301 => self.halted = true,
            0x100..=0x10F => {
                let (i, r) = ((o - 0x100) / 4, (o - 0x100) % 4);
                if r < 2 { let mut b = self.t_rel[i].to_le_bytes(); b[r] = v; self.t_rel[i] = u16::from_le_bytes(b) }
                else {
                    if r == 2 && v & 0x80 != 0 && self.io[o] & 0x80 == 0 { self.t_cnt[i] = self.t_rel[i] as u32; self.t_sub[i] = 0 }
                    self.io[o] = v
                }
            }
            0xBB | 0xC7 | 0xD3 | 0xDF => {
                let old = self.io[o];
                self.io[o] = v;
                if v & 0x80 != 0 && old & 0x80 == 0 {
                    let ch = (o - 0xBB) / 12;
                    let base = 0xB0 + ch * 12;
                    self.d_src[ch] = self.io32(base) & 0x0FFF_FFFF;
                    self.d_dst[ch] = self.io32(base + 4) & 0x0FFF_FFFF;
                    if v & 0x30 == 0 { self.dma_run(ch) }
                }
            }
            0x60..=0xA7 => { self.io[o] = v; let io = core::mem::take(&mut self.io); self.apu.write(o, v, &io); self.io = io }
            _ => self.io[o] = v,
        }
    }
    fn io32(&self, o: usize) -> u32 { u32::from(self.io16(o)) | u32::from(self.io16(o + 2)) << 16 }
    /// 1 = VBlank, 2 = HBlank.
    pub fn dma_trigger(&mut self, when: u16) {
        for ch in 0..4 {
            let c = self.io16(0xBA + ch * 12);
            if c & 0x8000 != 0 && (c >> 12) & 3 == when { self.dma_run(ch) }
        }
    }
    fn dma_run(&mut self, ch: usize) {
        let base = 0xB0 + ch * 12;
        let c = self.io16(base + 10);
        let max: u32 = if ch == 3 { 0x10000 } else { 0x4000 };
        let mut n = u32::from(self.io16(base + 8)) & (max - 1);
        if n == 0 { n = max }
        let size: u32 = if c & 0x400 != 0 { 4 } else { 2 };
        let step = |m: u16| match m { 1 => 0u32.wrapping_sub(size), 2 => 0, _ => size };
        let (ds, ss) = (step((c >> 5) & 3), step((c >> 7) & 3));
        let ee = self.rom.len() <= 0x100_0000 && (self.d_dst[ch] >> 24 == 0x0D || self.d_src[ch] >> 24 == 0x0D);
        if ee && self.d_dst[ch] >> 24 == 0x0D { self.ee_in.clear() }
        let (mut s, mut d) = (self.d_src[ch], self.d_dst[ch]);
        for _ in 0..n {
            if size == 4 { let v = self.read32(s); self.write32(d, v) } else { let v = self.read16(s); self.write16(d, v) }
            s = s.wrapping_add(ss);
            d = d.wrapping_add(ds);
        }
        if ee && self.d_dst[ch] >> 24 == 0x0D { self.ee_done(n) }
        self.d_src[ch] = s;
        self.d_dst[ch] = if (c >> 5) & 3 == 3 { self.io32(base + 4) & 0x0FFF_FFFF } else { d };
        if c & 0x200 == 0 || (c >> 12) & 3 == 0 { self.set_io16(base + 10, c & 0x7FFF) }
        if c & 0x4000 != 0 { self.raise(0x100 << ch) }
    }
    pub fn tick(&mut self, cycles: u32) {
        let mut over = 0u32;
        for i in 0..4 {
            let c = self.io[0x102 + i * 4];
            if c & 0x80 == 0 { over = 0; continue }
            let add = if i > 0 && c & 4 != 0 { over } else {
                let sh = [0u32, 6, 8, 10][(c & 3) as usize];
                self.t_sub[i] += cycles;
                let a = self.t_sub[i] >> sh;
                self.t_sub[i] &= (1 << sh) - 1;
                a
            };
            self.t_cnt[i] += add;
            over = 0;
            while self.t_cnt[i] > 0xFFFF { self.t_cnt[i] = self.t_cnt[i] - 0x10000 + self.t_rel[i] as u32; over += 1 }
            if over > 0 && c & 0x40 != 0 { self.raise(8 << i) }
            if over > 0 && i < 2 { let need = self.apu.timer(i, over); for f in 0..2 { if need >> f & 1 != 0 { self.dma_fifo(0x0400_00A0 + f as u32 * 4) } } }
        }
        let io = core::mem::take(&mut self.io); self.apu.run(cycles, &io); self.io = io;
    }
    /// DMA especial (timing 3) para o FIFO de som: 4 palavras de 32 bits, destino fixo.
    fn dma_fifo(&mut self, dst: u32) {
        for ch in 1..3 {
            let base = 0xB0 + ch * 12; let c = self.io16(base + 10);
            if c & 0x8000 == 0 || (c >> 12) & 3 != 3 || self.d_dst[ch] != dst { continue }
            let (mut s, ss) = (self.d_src[ch], match (c >> 7) & 3 { 1 => 0u32.wrapping_sub(4), 2 => 0, _ => 4 });
            for _ in 0..4 { let v = self.read32(s); self.write32(dst, v); s = s.wrapping_add(ss) }
            self.d_src[ch] = s;
            if c & 0x4000 != 0 { self.raise(0x100 << ch) }
        }
    }
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn dma_imediato_e_if() {
        let mut b = Bus::new(&[]);
        b.write32(0x0200_0000, 0x1234_5678);
        b.write32(0x0400_00D4, 0x0200_0000);
        b.write32(0x0400_00D8, 0x0300_0000);
        b.write32(0x0400_00DC, 0x8400_0001);
        assert_eq!(b.read32(0x0300_0000), 0x1234_5678);
        b.raise(1); b.write16(0x0400_0202, 1); assert_eq!(b.io16(IF), 0);
    }
}
