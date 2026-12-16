//! PPU minima: so o modo 3 (bitmap 240x160, 16 bpp BGR555) com BG2 ligado; qualquer outro caso limpa o quadro.
use crate::{bus::{Bus, DISPCNT}, H, W};
pub fn render(bus: &Bus, fb: &mut [u16]) {
    let cnt = bus.io16(DISPCNT);
    if cnt & 7 == 3 && cnt & 0x0400 != 0 && fb.len() >= W * H {
        for (i, px) in fb.iter_mut().take(W * H).enumerate() { *px = u16::from_le_bytes([bus.vram[i * 2], bus.vram[i * 2 + 1]]) & 0x7FFF }
    } else { fb.fill(0) }
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn modo3() {
        let mut b = Bus::new(&[]); let mut fb = alloc::vec![9u16; W * H];
        b.write16(0x0600_0000, 0xFC1F); render(&b, &mut fb); assert_eq!(fb[0], 0); // DISPCNT desligado
        b.set_io16(DISPCNT, 0x0403); render(&b, &mut fb); assert_eq!((fb[0], fb[1]), (0x7C1F, 0));
    }
}
