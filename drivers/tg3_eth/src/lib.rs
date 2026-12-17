//! tg3_eth etapa 1 (somente leitura): MAC, PHY e link. Offsets dos registradores conforme o driver tg3 do Linux (de memoria: CONFIRMAR no hardware com o log).
//! Nao configura aneis, DMA nem buffers: nao envia nem recebe pacotes ainda.
#![cfg_attr(not(test), no_std)]
pub mod nic;
pub const BROADCOM: u16 = 0x14E4;
pub const BCM5788: u16 = 0x169C;
pub fn supported(vendor: u16, device: u16) -> bool { vendor == BROADCOM && device == BCM5788 }
pub fn chipset_name(vendor: u16, device: u16) -> Option<&'static str> { if supported(vendor, device) { Some("Broadcom NetXtreme BCM5788") } else { None } }
pub const MAC_MODE: usize = 0x400; pub const MAC_STATUS: usize = 0x404;
pub const MAC_ADDR_0_HIGH: usize = 0x410; pub const MAC_ADDR_0_LOW: usize = 0x414;
pub const MI_COM: usize = 0x44C; pub const MAC_MI_MODE: usize = 0x454;
const MI_COM_BUSY: u32 = 0x2000_0000; const MI_COM_START: u32 = 0x1000_0000;
const MI_COM_READ: u32 = 0x6000_0000; const MI_AUTO_POLL: u32 = 0x10;
pub const MII_BMSR: u8 = 1; pub const MII_PHYSID1: u8 = 2; pub const MII_PHYSID2: u8 = 3;
#[derive(Debug, PartialEq, Eq, Clone, Copy)] pub enum Err { MmioNulo, MiTimeout }
pub struct Tg3 { mmio: *mut u8 }
impl Tg3 {
    /// # Safety: `mmio` aponta para o BAR0 mapeado (>= 0x500 bytes) e vale enquanto o `Tg3` existir.
    pub unsafe fn new(mmio: *mut u8) -> Result<Tg3, Err> { if mmio.is_null() { Err(Err::MmioNulo) } else { Ok(Tg3 { mmio }) } }
    pub fn rd(&self, off: usize) -> u32 { unsafe { (self.mmio.add(off) as *const u32).read_volatile() } }
    pub fn wr(&self, off: usize, v: u32) { unsafe { (self.mmio.add(off) as *mut u32).write_volatile(v) } }
    /// MAC programado pelo bootcode (MAC_ADDR_0). Tudo zero/ff = nao programado.
    pub fn mac(&self) -> [u8; 6] {
        let (h, l) = (self.rd(MAC_ADDR_0_HIGH), self.rd(MAC_ADDR_0_LOW));
        [(h >> 8) as u8, h as u8, (l >> 24) as u8, (l >> 16) as u8, (l >> 8) as u8, l as u8]
    }
    pub fn mac_valid(m: [u8; 6]) -> bool { m != [0; 6] && m != [0xFF; 6] && m[0] & 1 == 0 }
    /// Religa o PHY se a BIOS o deixou desligado/isolado e reinicia a autonegociacao. Devolve o BMCR anterior.
    pub fn phy_wake(&self, delay_us: &dyn Fn(u32)) -> Result<u16, Err> {
        let old = self.phy_read(1, 0, delay_us)?;
        if old & 0x0C00 != 0 || old & 0x1000 == 0 {
            // BMCR: autonegociacao (0x1000) + reinicio (0x200); MI_COM: comando de escrita (1 << 26) + START.
            self.wr(MI_COM, (1 << 26) | MI_COM_START | 1 << 21 | 0x1200);
            for _ in 0..5000 { delay_us(10); if self.rd(MI_COM) & MI_COM_BUSY == 0 { return Ok(old) } }
            return Err(Err::MiTimeout);
        }
        Ok(old)
    }
    /// Le registrador MII do PHY (`delay_us` ~ 1 us por chamada de 10). Desliga o auto-poll do MAC durante a leitura e restaura.
    pub fn phy_read(&self, phy: u8, reg: u8, delay_us: &dyn Fn(u32)) -> Result<u16, Err> {
        let mode = self.rd(MAC_MI_MODE);
        if mode & MI_AUTO_POLL != 0 { self.wr(MAC_MI_MODE, mode & !MI_AUTO_POLL); delay_us(40); }
        self.wr(MI_COM, MI_COM_READ | MI_COM_START | (phy as u32) << 21 | (reg as u32) << 16);
        let mut out = Err(Err::MiTimeout);
        for _ in 0..5000 { delay_us(10); let v = self.rd(MI_COM); if v & MI_COM_BUSY == 0 { out = Ok((v & 0xFFFF) as u16); break } }
        if mode & MI_AUTO_POLL != 0 { self.wr(MAC_MI_MODE, mode) }
        out
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn le_mac() {
        let mut regs = vec![0u32; 0x200]; regs[MAC_ADDR_0_HIGH / 4] = 0x0000_1C75; regs[MAC_ADDR_0_LOW / 4] = 0x0803_AABB;
        let t = unsafe { Tg3::new(regs.as_mut_ptr() as *mut u8) }.unwrap();
        assert_eq!(t.mac(), [0x1C, 0x75, 0x08, 0x03, 0xAA, 0xBB]); assert!(Tg3::mac_valid(t.mac()));
        assert!(!Tg3::mac_valid([0; 6])); assert!(!Tg3::mac_valid([0xFF; 6]));
    }
    #[test] fn pci_id() { assert!(supported(BROADCOM, BCM5788)); assert_eq!(chipset_name(BROADCOM, BCM5788), Some("Broadcom NetXtreme BCM5788")); assert!(!supported(BROADCOM, 0x169B)); }
    #[test] fn mmio_nulo() { assert_eq!(unsafe { Tg3::new(core::ptr::null_mut()) }.err(), Some(Err::MmioNulo)); }
}
