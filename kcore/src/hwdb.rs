//! P64: banco de hardware universal. Logica pura (testada no PC): perfil da maquina, classe PCI -> driver generico, situacao de suporte.
//! O kernel so liga isso ao PCI (`kernel/src/hwprofile.rs`). Regra: drivers especificos (HP 2133) ganham; sem eles, cai no generico.
use alloc::{format, string::String};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Profile { Hp2133, Generic }
impl Profile { pub fn name(self) -> &'static str { match self { Profile::Hp2133 => "hp2133", Profile::Generic => "generico" } } }

/// Perfil pela assinatura PCI do HP 2133: video VIA Chrome9 (1106:3371) + Ethernet Broadcom tg3 (14e4:169c).
/// `dmi` (fabricante, produto) e opcional: se tiver "HP" e "2133" confirma; PCI sozinho ja basta.
pub fn detect(pci: &[(u16, u16)], dmi: Option<(&str, &str)>) -> Profile {
    if let Some((v, p)) = dmi { if (v.contains("Hewlett") || v.contains("HP")) && p.contains("2133") { return Profile::Hp2133 } }
    let tem = |v, d| pci.iter().any(|&(a, b)| a == v && b == d);
    if tem(0x1106, 0x3371) && tem(0x14E4, 0x169C) { Profile::Hp2133 } else { Profile::Generic }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Generic { VideoFb, Audio, Net, UsbUhci, UsbOhci, UsbEhci, UsbXhci, Ahci, Ide, Bridge, None }
/// `class24` = base<<16 | sub<<8 | prog-if (como em `PciDev.class`).
pub fn generic_for(class24: u32) -> Generic {
    let (base, sub, pif) = ((class24 >> 16) as u8, (class24 >> 8) as u8, class24 as u8);
    match (base, sub) {
        (0x03, _) => Generic::VideoFb,
        (0x04, 0x01) | (0x04, 0x03) => Generic::Audio,
        (0x02, _) => Generic::Net,
        (0x0C, 0x03) => match pif { 0x00 => Generic::UsbUhci, 0x10 => Generic::UsbOhci, 0x20 => Generic::UsbEhci, 0x30 => Generic::UsbXhci, _ => Generic::None },
        (0x01, 0x06) => Generic::Ahci,
        (0x01, 0x01) => Generic::Ide,
        (0x06, _) => Generic::Bridge,
        _ => Generic::None,
    }
}
impl Generic {
    pub fn name(self) -> &'static str {
        match self { Generic::VideoFb => "framebuffer VBE/GOP", Generic::Audio => "HD Audio generico", Generic::Net => "rede generica", Generic::UsbUhci => "USB UHCI", Generic::UsbOhci => "USB OHCI",
            Generic::UsbEhci => "USB EHCI", Generic::UsbXhci => "USB xHCI", Generic::Ahci => "SATA AHCI", Generic::Ide => "IDE/BIOS int13", Generic::Bridge => "ponte (sem driver)", Generic::None => "-" }
    }
    /// Driver generico que o kernel JA tem hoje (o resto esta no plano: docs/PLANO-UNIVERSAL.md).
    pub fn implemented(self) -> bool { matches!(self, Generic::VideoFb | Generic::Audio | Generic::UsbEhci | Generic::Ide | Generic::Bridge) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Support { Specific, Generic, Planned, Unneeded }
pub fn support(class24: u32, has_specific: bool) -> Support {
    if has_specific { return Support::Specific }
    let g = generic_for(class24);
    match g { Generic::None | Generic::Bridge => Support::Unneeded, g if g.implemented() => Support::Generic, _ => Support::Planned }
}
/// Linha de `lshw`: "00:02.0 1106:3371 video  -> especifico".
pub fn line(bus: u8, dev: u8, func: u8, vendor: u16, device: u16, class24: u32, has_specific: bool) -> String {
    let s = match support(class24, has_specific) { Support::Specific => "driver especifico", Support::Generic => "driver generico", Support::Planned => "SEM driver (no plano)", Support::Unneeded => "nao precisa" };
    format!("{:02x}:{:02x}.{} {:04x}:{:04x} {:<20} {}", bus, dev, func, vendor, device, generic_for(class24).name(), s)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn perfil() {
        assert_eq!(detect(&[(0x1106, 0x3371), (0x14E4, 0x169C)], None), Profile::Hp2133);
        assert_eq!(detect(&[(0x8086, 0x27A2)], None), Profile::Generic);
        assert_eq!(detect(&[], Some(("Hewlett-Packard", "HP 2133 Mini-Note PC"))), Profile::Hp2133);
        assert_eq!(detect(&[(0x1106, 0x3371)], Some(("Dell", "X"))), Profile::Generic);
    }
    #[test] fn classes() {
        assert_eq!(generic_for(0x030000), Generic::VideoFb);
        assert_eq!(generic_for(0x0C0320), Generic::UsbEhci);
        assert_eq!(generic_for(0x0C0300), Generic::UsbUhci);
        assert_eq!(generic_for(0x0C0330), Generic::UsbXhci);
        assert_eq!(generic_for(0x040300), Generic::Audio);
        assert_eq!(generic_for(0x020000), Generic::Net);
        assert_eq!(generic_for(0x0D1100), Generic::None);
    }
    #[test] fn suporte() {
        assert_eq!(support(0x030000, true), Support::Specific);
        assert_eq!(support(0x030000, false), Support::Generic);
        assert_eq!(support(0x0C0300, false), Support::Planned);
        assert_eq!(support(0x060000, false), Support::Unneeded);
        assert!(line(0, 2, 0, 0x1106, 0x3371, 0x030000, true).contains("especifico"));
    }
}
