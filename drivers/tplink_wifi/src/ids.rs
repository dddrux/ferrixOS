//! IDs PCI. Placas Wi-Fi TP-Link nao tem vendor proprio no PCI: o vendor e o do chip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family { Atheros, Ralink, Realtek, BroadcomB43 }
pub const VENDOR_ATHEROS: u16 = 0x168C;
pub const VENDOR_RALINK: u16 = 0x1814;
pub const VENDOR_REALTEK: u16 = 0x10EC;
pub const VENDOR_BROADCOM: u16 = 0x14E4;
pub const BCM4311_PCI_ID: u16 = 0x4312;
pub const BCM4312_PCI_ID: u16 = 0x4315;
/// Classe PCI "controlador de rede / outro" (base 0x02, sub 0x80), como o kernel casa (`base<<8|sub`).
pub const CLASS_WIRELESS: u16 = 0x0280;
pub fn family(vendor: u16) -> Option<Family> {
    match vendor { VENDOR_ATHEROS => Some(Family::Atheros), VENDOR_RALINK => Some(Family::Ralink), VENDOR_REALTEK => Some(Family::Realtek), VENDOR_BROADCOM => Some(Family::BroadcomB43), _ => None }
}
/// Identifica somente IDs Broadcom documentados; nao confunde BCM4311 com BCM4312.
pub fn pci_family(vendor: u16, device: u16) -> Option<Family> {
    if vendor == VENDOR_BROADCOM && matches!(device, BCM4311_PCI_ID | BCM4312_PCI_ID) { Some(Family::BroadcomB43) }
    else { family(vendor).filter(|f| *f != Family::BroadcomB43) }
}
pub fn chipset_name(vendor: u16, device: u16) -> Option<&'static str> {
    match (vendor, device) {
        (VENDOR_BROADCOM, BCM4311_PCI_ID) => Some("BCM4311 (b43; PHY G rev. 8; firmware necessario)"),
        (VENDOR_BROADCOM, BCM4312_PCI_ID) => Some("BCM4312 (b43; PHY LP rev. 1; firmware necessario)"),
        _ => None,
    }
}
impl Family {
    pub fn name(self) -> &'static str { match self { Family::Atheros => "Atheros", Family::Ralink => "Ralink", Family::Realtek => "Realtek", Family::BroadcomB43 => "Broadcom b43" } }
    /// So Atheros (familia ath9k, sem firmware) e candidata a driver completo neste kernel; as outras exigem firmware.
    pub fn needs_firmware(self) -> bool { self != Family::Atheros }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn broadcom_ids_are_not_confused() {
        assert_eq!(chipset_name(0x14E4, 0x4312), Some("BCM4311 (b43; PHY G rev. 8; firmware necessario)"));
        assert_eq!(chipset_name(0x14E4, 0x4315), Some("BCM4312 (b43; PHY LP rev. 1; firmware necessario)"));
        assert_eq!(chipset_name(0x14E4, 0x4313), None);
        assert_eq!(pci_family(0x14E4, 0x4312), Some(Family::BroadcomB43));
    }
}

/// BAR2 da RTL8188EE. O kernel i686 só alcança endereços abaixo de 4 GiB.
pub fn rtl8188ee_mmio(bar: u32, high: u32) -> Option<u32> {
    let base = bar & !15;
    if base == 0 || base & 0x3fff != 0 { return None }
    match bar & 7 {
        0 => Some(base),
        4 if high == 0 => Some(base),
        _ => None,
    }
}

#[test]
fn rtl8188ee_bar2() {
    assert_eq!(rtl8188ee_mmio(0xb1100004, 0), Some(0xb1100000));
    assert_eq!(rtl8188ee_mmio(0xb1100000, 1), Some(0xb1100000));
    for bar in [0, 4, 0x3001, 0xffff_ffff, 0xb1101004] {
        assert_eq!(rtl8188ee_mmio(bar, 0), None);
    }
    assert_eq!(rtl8188ee_mmio(0xb1100004, 1), None);
}
