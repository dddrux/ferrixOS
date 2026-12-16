//! Mapa de memoria do GBA. Leituras/escritas de 16/32 bits alinham o endereco; as unidades sao little-endian.
use alloc::vec::Vec;
pub const DISPCNT: usize = 0x000;
pub const DISPSTAT: usize = 0x004;
pub const VCOUNT: usize = 0x006;
pub const KEYINPUT: usize = 0x130;
pub struct Bus { pub ewram: Vec<u8>, pub iwram: Vec<u8>, pub io: Vec<u8>, pub pal: Vec<u8>, pub vram: Vec<u8>, pub oam: Vec<u8>, pub sram: Vec<u8>, pub rom: Vec<u8>,
    pub halted: bool, pub t_rel: [u16; 4], pub t_cnt: [u32; 4], pub t_sub: [u32; 4], pub d_src: [u32; 4], pub d_dst: [u32; 4] }
impl Bus {
    pub fn new(rom: &[u8]) -> Bus {
        let mut b = Bus { ewram: alloc::vec![0; 0x40000], iwram: alloc::vec![0; 0x8000], io: alloc::vec![0; 0x400], pal: alloc::vec![0; 0x400],
            vram: alloc::vec![0; 0x18000], oam: alloc::vec![0; 0x400], sram: alloc::vec![0xFF; 0x10000], rom: rom.to_vec(),
            halted: false, t_rel: [0; 4], t_cnt: [0; 4], t_sub: [0; 4], d_src: [0; 4], d_dst: [0; 4] };
        b.set_io16(KEYINPUT, 0x03FF); b
    }
    pub fn io16(&self, off: usize) -> u16 { u16::from_le_bytes([self.io[off], self.io[off + 1]]) }
    pub fn set_io16(&mut self, off: usize, v: u16) { self.io[off..off + 2].copy_from_slice(&v.to_le_bytes()) }
    fn vram_off(a: u32) -> usize { let o = (a & 0x1FFFF) as usize; if o >= 0x18000 { o - 0x8000 } else { o } }
    pub fn read8(&self, a: u32) -> u8 {
        match a >> 24 {
            0x00 if (0x18..0x30).contains(&a) => (crate::hw::BIOS_IRQ[((a - 0x18) / 4) as usize] >> (8 * (a & 3))) as u8,
            0x04 if (0x100..0x110).contains(&(a & 0xFFFFFF)) && a & 2 == 0 => (self.t_cnt[((a & 15) / 4) as usize] >> (8 * (a & 1))) as u8,
            0x0D if self.rom.len() <= 0x100_0000 => (!a & 1) as u8, // EEPROM ausente: responde "pronto"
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
            0x0E | 0x0F => self.sram[(a & 0xFFFF) as usize] = v,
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
            _ => { self.write8(a, v as u8); self.write8(a + 1, (v >> 8) as u8) } }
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
