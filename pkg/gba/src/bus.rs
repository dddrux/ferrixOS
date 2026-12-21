//! Mapa de memoria do GBA. Leituras/escritas de 16/32 bits alinham o endereco; as unidades sao little-endian.
use alloc::vec::Vec;
pub const DISPCNT: usize = 0x000;
pub const DISPSTAT: usize = 0x004;
pub const VCOUNT: usize = 0x006;
pub const KEYINPUT: usize = 0x130;
pub struct Bus { pub save_dirty: bool, pub ee_size: usize, pub ee_used: bool, pub ee: Vec<u8>, pub ee_in: Vec<u8>, pub ee_out: Vec<u8>, pub ee_pos: core::cell::Cell<usize>, pub ewram: Vec<u8>, pub iwram: Vec<u8>, pub io: Vec<u8>, pub pal: Vec<u8>, pub vram: Vec<u8>, pub oam: Vec<u8>, pub sram: Vec<u8>, pub rom: Vec<u8>,
    pub halted: bool, pub t_rel: [u16; 4], pub t_cnt: [u32; 4], pub t_sub: [u32; 4], pub d_src: [u32; 4], pub d_dst: [u32; 4], pub apu: crate::apu::Apu }
impl Bus {
    pub fn new(rom: &[u8]) -> Bus {
        let mut b = Bus { save_dirty: false, ee_size: 0x2000, ee_used: false, ee: alloc::vec![0xFF; 0x2000], ee_in: Vec::new(), ee_out: Vec::new(), ee_pos: core::cell::Cell::new(0), ewram: alloc::vec![0; 0x40000], iwram: alloc::vec![0; 0x8000], io: alloc::vec![0; 0x400], pal: alloc::vec![0; 0x400],
            vram: alloc::vec![0; 0x18000], oam: alloc::vec![0; 0x400], sram: alloc::vec![0xFF; 0x10000], rom: rom.to_vec(),
            halted: false, t_rel: [0; 4], t_cnt: [0; 4], t_sub: [0; 4], d_src: [0; 4], d_dst: [0; 4], apu: crate::apu::Apu::new() };
        b.set_io16(KEYINPUT, 0x03FF); b
    }
    pub fn io16(&self, off: usize) -> u16 { u16::from_le_bytes([self.io[off], self.io[off + 1]]) }
    pub fn set_io16(&mut self, off: usize, v: u16) { self.io[off..off + 2].copy_from_slice(&v.to_le_bytes()) }
    fn vram_off(a: u32) -> usize { let o = (a & 0x1FFFF) as usize; if o >= 0x18000 { o - 0x8000 } else { o } }
    pub fn read8(&self, a: u32) -> u8 {
        match a >> 24 {
            0x00 if (0x18..0x30).contains(&a) => (crate::hw::BIOS_IRQ[((a - 0x18) / 4) as usize] >> (8 * (a & 3))) as u8,
            0x04 if (0x100..0x110).contains(&(a & 0xFFFFFF)) && a & 2 == 0 => (self.t_cnt[((a & 15) / 4) as usize] >> (8 * (a & 1))) as u8,
            0x0D if self.rom.len() <= 0x100_0000 => 1, // EEPROM: leituras de 8 bits (so polling de "pronto")
            0x02 => self.ewram[(a & 0x3FFFF) as usize], 0x03 => self.iwram[(a & 0x7FFF) as usize],
            0x04 => self.io.get((a & 0xFFFFFF) as usize).copied().unwrap_or(0),
            0x05 => self.pal[(a & 0x3FF) as usize], 0x06 => self.vram[Self::vram_off(a)], 0x07 => self.oam[(a & 0x3FF) as usize],
            0x08..=0x0D => { let o = (a & 0x1FFFFFF) as usize; self.rom.get(o).copied().unwrap_or(((a >> 1) >> (8 * (a & 1))) as u8) }
            0x0E | 0x0F => self.sram[(a & 0xFFFF) as usize],
            _ => 0, // BIOS (sem imagem) e area nao mapeada
        }
    }
    /// Escrita de 8 bits: paleta/VRAM duplicam o byte na meia-palavra (simplificacao), OAM e ROM ignoram.
    pub fn write8(&mut self, a: u32, v: u8) {
        match a >> 24 {
            0x02 => self.ewram[(a & 0x3FFFF) as usize] = v, 0x03 => self.iwram[(a & 0x7FFF) as usize] = v,
            0x04 => self.io_write8((a & 0xFFFFFF) as usize, v),
            0x05 => { let o = (a & 0x3FE) as usize; self.pal[o] = v; self.pal[o + 1] = v }
            0x06 => { let o = Self::vram_off(a) & !1; self.vram[o] = v; self.vram[o + 1] = v }
            0x0E | 0x0F => { let o = (a & 0xFFFF) as usize; if self.sram[o] != v { self.sram[o] = v; self.save_dirty = true } }
            _ => {}
        }
    }
    /// Atalho para ROM, EWRAM e IWRAM (quase todas as leituras, inclusive as de instrucao).
    #[inline]
    fn fast(&self, a: u32, n: usize) -> Option<&[u8]> {
        let (m, o) = match a >> 24 {
            0x02 => (&self.ewram, (a & 0x3FFFF) as usize),
            0x03 => (&self.iwram, (a & 0x7FFF) as usize),
            0x08..=0x0C => (&self.rom, (a & 0x1FFFFFF) as usize),
            _ => return None,
        };
        m.get(o..o + n)
    }
    #[inline]
    pub fn read16(&self, a: u32) -> u16 {
        let a = a & !1;
        if a >> 24 == 0x0D && self.rom.len() <= 0x100_0000 { return self.ee_read() }
        if let Some(s) = self.fast(a, 2) { return u16::from_le_bytes([s[0], s[1]]) }
        u16::from_le_bytes([self.read8(a), self.read8(a + 1)])
    }
    #[inline]
    pub fn read32(&self, a: u32) -> u32 {
        let a = a & !3;
        if let Some(s) = self.fast(a, 4) { return u32::from_le_bytes([s[0], s[1], s[2], s[3]]) }
        u32::from(self.read16(a)) | u32::from(self.read16(a + 2)) << 16
    }
    pub fn write16(&mut self, a: u32, v: u16) {
        let a = a & !1;
        match a >> 24 { 0x05 | 0x06 | 0x07 => { let (p, o) = match a >> 24 { 0x05 => (&mut self.pal, (a & 0x3FF) as usize), 0x06 => (&mut self.vram, Self::vram_off(a)), _ => (&mut self.oam, (a & 0x3FF) as usize) }; p[o..o + 2].copy_from_slice(&v.to_le_bytes()) }
            0x0D if self.rom.len() <= 0x100_0000 => self.ee_in.push((v & 1) as u8),
            _ => { self.write8(a, v as u8); self.write8(a + 1, (v >> 8) as u8) } }
    }
    /// EEPROM (save serial via DMA3 em 0x0Dxxxxxx): um bit por leitura de 16 bits; depois dos 4 bits zero vem o bloco de 64 bits (MSB primeiro). Livre = 1.
    fn ee_read(&self) -> u16 {
        let p = self.ee_pos.get(); self.ee_pos.set(p + 1);
        self.ee_out.get(p).copied().unwrap_or(1) as u16
    }
    /// Fim de uma transferencia DMA para a EEPROM com `n` bits: 9/17 = pedido de leitura (6/14 bits de endereco), 73/81 = escrita.
    pub fn ee_done(&mut self, n: u32) {
        let abits = match n { 9 | 73 => 6, 17 | 81 => 14, _ => { self.ee_in.clear(); return } };
        let bits = core::mem::take(&mut self.ee_in);
        if bits.len() < 2 + abits { return }
        let blk = bits[2..2 + abits].iter().fold(0usize, |a, &b| a << 1 | b as usize) & 0x3FF;
        let o = (blk * 8) & 0x1FFF; self.ee_used = true; self.ee_size = if abits == 6 { 0x200 } else { 0x2000 };
        if bits[0] == 1 && bits[1] == 1 {
            self.ee_out.clear(); self.ee_out.extend([0u8; 4]);
            for i in 0..64 { self.ee_out.push(self.ee[o + i / 8] >> (7 - i % 8) & 1) }
            self.ee_pos.set(0);
        } else if bits[0] == 1 && bits.len() >= 2 + abits + 64 {
            for i in 0..8 { let v = bits[2 + abits + i * 8..2 + abits + i * 8 + 8].iter().fold(0u8, |a, &b| a << 1 | b); if self.ee[o + i] != v { self.ee[o + i] = v; self.save_dirty = true } }
        }
    }
    pub fn write32(&mut self, a: u32, v: u32) { let a = a & !3; self.write16(a, v as u16); self.write16(a + 2, (v >> 16) as u16) }
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn espelhos_e_rom() {
        let mut b = Bus::new(&[1, 2, 3, 4]);
        b.write32(0x0200_0000, 0xAABBCCDD); assert_eq!(b.read32(0x0204_0000), 0xAABBCCDD);
        b.write16(0x0300_7FFE, 0x1234); assert_eq!(b.read16(0x0300_FFFE), 0x1234);
        assert_eq!(b.read32(0x0800_0000), 0x04030201); assert_eq!(b.read32(0x0A00_0000), 0x04030201);
        assert_eq!(b.read16(0x0800_0100), 0x0080); // fora da ROM: padrao de barramento aberto
        b.write8(0x0600_0001, 0x7F); assert_eq!(b.read16(0x0600_0000), 0x7F7F);
        b.write16(0x0601_8000, 0xBEEF); assert_eq!(b.read16(0x0601_0000), 0xBEEF); // espelho do OBJ VRAM
        assert_eq!(b.io16(KEYINPUT), 0x03FF);
    }
}
#[cfg(test)] mod t_ee {
    use super::*;
    fn envia(b: &mut Bus, bits: &[u8]) { b.ee_in.clear(); for &x in bits { b.write16(0x0D00_0000, x as u16) } }
    #[test] fn eeprom_escreve_e_le() {
        let mut b = Bus::new(&[]);
        let addr = |a: u32, n: usize| (0..n).rev().map(|i| (a >> i & 1) as u8).collect::<Vec<u8>>();
        let mut w = vec![1, 0]; w.extend(addr(5, 6)); for i in 0..64 { w.push((0xA5C3_0F11_2233_4455u64 >> (63 - i) & 1) as u8) } w.push(0);
        envia(&mut b, &w); b.ee_done(73);
        let mut r = vec![1, 1]; r.extend(addr(5, 6)); r.push(0);
        envia(&mut b, &r); b.ee_done(9);
        let bits: Vec<u16> = (0..68).map(|_| b.read16(0x0D00_0000)).collect();
        assert_eq!(&bits[..4], &[0, 0, 0, 0]);
        assert_eq!(bits[4..].iter().fold(0u64, |a, &x| a << 1 | x as u64), 0xA5C3_0F11_2233_4455);
        assert_eq!(b.read16(0x0D00_0000), 1); // acabou: livre
    }
}
