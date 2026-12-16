//! PCI por portas 0xCF8/0xCFC: leitura de config, varredura e lista de dispositivos (cache).
use crate::{arch::{inl, outl}, kapi::PciDev, sync::IrqLock};
use alloc::vec::Vec;
static DEVS: IrqLock<Vec<PciDev>> = IrqLock::new(Vec::new());
fn addr(b: u8, d: u8, f: u8, o: u8) -> u32 { 0x8000_0000 | (b as u32) << 16 | (d as u32) << 11 | (f as u32) << 8 | (o & 0xFC) as u32 }
pub fn read32(b: u8, d: u8, f: u8, o: u8) -> u32 { unsafe { outl(0xCF8, addr(b, d, f, o)); inl(0xCFC) } }
pub fn write32(b: u8, d: u8, f: u8, o: u8, v: u32) { unsafe { outl(0xCF8, addr(b, d, f, o)); outl(0xCFC, v) } }
pub fn init() {
    let mut v = Vec::new();
    for b in 0..=255u8 { for d in 0..32u8 {
        if read32(b, d, 0, 0) & 0xFFFF == 0xFFFF { continue }
        let multi = read32(b, d, 0, 0x0C) >> 16 & 0x80 != 0;
        for f in 0..(if multi { 8 } else { 1 }) {
            let id = read32(b, d, f, 0);
            if id & 0xFFFF == 0xFFFF { continue }
            v.push(PciDev { bus: b, dev: d, func: f, _p: 0, vendor: id as u16, device: (id >> 16) as u16, class: read32(b, d, f, 8) >> 8 });
        }
    }}
    DEVS.lock(|x| *x = v);
}
/// 0xFFFF = qualquer; `class16` = base<<8|sub.
pub fn find(vendor: u16, device: u16, class16: u16) -> Option<PciDev> {
    DEVS.lock(|v| v.iter().copied().find(|d| (vendor == 0xFFFF || d.vendor == vendor) && (device == 0xFFFF || d.device == device) && (class16 == 0xFFFF || (d.class >> 8) as u16 == class16)))
}
pub fn all() -> Vec<PciDev> { DEVS.lock(|v| v.clone()) }
