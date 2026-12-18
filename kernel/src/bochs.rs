//! Driver nativo do VGA padrao do QEMU (stdvga/Bochs, PCI 1234:1111): LFB (BAR0), registradores DISPI (portas 0x1CE/0x1CF),
//! tamanho da VRAM e EDID (BAR2+0). O QEMU reescreve o EDID quando a janela muda de tamanho (`-device VGA,edid=on` + display gtk/sdl2);
//! quem chamar `wanted()` de vez em quando (ioctl FBIO_RESIZE) sabe a resolucao que casa 1:1 com a janela, sem escala nem borrao.
//! Chamar so em contexto de processo (le MMIO, que o kernel mapeia sob demanda), nunca de IRQ.
use crate::{arch::{inw, outw}, pci};
use core::ptr::read_volatile;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
static BAR2: AtomicU32 = AtomicU32::new(0);   // 0 = nao testado, 1 = indisponivel, outro = base do MMIO
fn find() -> Option<(u8, u8, u8)> { (0..32u8).find(|&d| pci::read32(0, d, 0, 0) == 0x1111_1234).map(|d| (0, d, 0)) }
/// Ha VGA do QEMU (Bochs/stdvga)? So la o mouse absoluto (vmmouse) e tentado.
pub fn present() -> bool { find().is_some() }
/// Registrador DISPI `i` (0 = id, 0xA = VRAM em blocos de 64 KiB).
fn dispi_rd(i: u16) -> u16 { unsafe { outw(0x1CE, i); inw(0x1CF) } }
/// Tamanho da VRAM em bytes.
pub fn vram() -> u32 { dispi_rd(0xA) as u32 * 65536 }
fn mmio() -> Option<u32> {
    match BAR2.load(Relaxed) { 0 => {}, 1 => return None, b => return Some(b) }
    let v = find().and_then(|(b, d, f)| {
        let (cmd, bar) = (pci::read32(b, d, f, 4), pci::read32(b, d, f, 0x18));
        let base = bar & !0xF; if bar & 1 != 0 || cmd & 2 == 0 || !(0xC000_0000..0xFF7F_0000).contains(&base) { None } else { Some(base) }
    });
    BAR2.store(v.unwrap_or(1), Relaxed); v
}
/// EDID cru (128 bytes) entregue pelo QEMU; None se o dispositivo nao tem EDID (`edid=off`).
pub fn edid() -> Option<[u8; 128]> {
    let b = mmio()?; let mut e = [0u8; 128];
    for (i, x) in e.iter_mut().enumerate() { *x = unsafe { read_volatile((b as usize + i) as *const u8) } }
    if e[1] == 0xFF { Some(e) } else { None }
}
/// Resolucao que acompanha a janela (preferida do EDID, ajustada a VRAM), ou None sem EDID valido.
pub fn wanted() -> Option<(u32, u32)> { let (w, h) = kcore::edid::preferred(&edid()?)?; kcore::edid::fit_win(w, h, vram() / 2) }
