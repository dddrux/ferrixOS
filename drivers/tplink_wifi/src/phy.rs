//! Interface entre a parte generica (varredura, 802.11) e o chip. Cada chip implementa `Phy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhyErr { NotImplemented, NoMmio, Timeout, Unsupported }
pub trait Phy {
    fn mac(&self) -> [u8; 6];
    /// Sintoniza o canal 2,4 GHz (1..=14).
    fn set_channel(&mut self, ch: u8) -> Result<(), PhyErr>;
    /// Transmite um quadro 802.11 completo (sem FCS).
    fn tx(&mut self, frame: &[u8]) -> Result<(), PhyErr>;
    /// Le um quadro recebido: (tamanho, RSSI em dBm). `None` se nao ha nada.
    fn rx(&mut self, buf: &mut [u8]) -> Option<(usize, i8)>;
}
/// Registrador de revisao do silicio Atheros (AR_SREV, 0x4020). Valor BRUTO: serve para o log e para escolher o backend.
pub const ATH_SREV: usize = 0x4020;
/// # Safety: `mmio` deve apontar para o BAR0 mapeado, com pelo menos 0x4024 bytes.
pub unsafe fn ath_srev(mmio: *mut u8) -> u32 { (mmio.add(ATH_SREV) as *const u32).read_volatile() }
