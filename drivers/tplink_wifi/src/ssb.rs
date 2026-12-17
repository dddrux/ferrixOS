//! Enumeracao do barramento SSB (Broadcom b43): so escreve a janela do BAR0 e le os IDs de cada nucleo.
pub const WIN_REG: u8 = 0x80; // config PCI: endereco da janela de 4 KiB do BAR0
const BASE: u32 = 0x1800_0000;
const IDHIGH: usize = 0xFFC;
pub const CORE_CHIPCOMMON: u16 = 0x800;
pub const CORE_80211: u16 = 0x812;
pub const MAX_CORES: usize = 16;
pub trait Bus { fn window(&mut self) -> u32; fn set_window(&mut self, v: u32); fn read(&mut self, off: usize) -> u32; }
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Core { pub id: u16, pub rev: u8 }
pub struct Chip { pub id: u16, pub rev: u8, pub n: usize, pub cores: [Core; MAX_CORES] }
fn core(v: u32) -> Core { Core { id: ((v & 0x8FF0) >> 4) as u16, rev: ((v & 0xF) | ((v & 0x7000) >> 8)) as u8 } }
impl Chip { pub fn wlan(&self) -> Option<Core> { self.cores[..self.n].iter().copied().find(|c| c.id == CORE_80211) } }
/// `None` se o nucleo 0 nao for o ChipCommon (placa muda ou sem energia). Restaura a janela.
pub fn scan<B: Bus>(b: &mut B) -> Option<Chip> {
    let old = b.window();
    b.set_window(BASE);
    let first = b.read(IDHIGH);
    let mut chip = None;
    if first != !0 && core(first).id == CORE_CHIPCOMMON {
        let c = b.read(0);
        let mut r = Chip { id: c as u16, rev: (c >> 16) as u8 & 0xF, n: ((c >> 24) & 0xF) as usize, cores: [Core::default(); MAX_CORES] };
        for i in 0..r.n { b.set_window(BASE + i as u32 * 0x1000); r.cores[i] = core(b.read(IDHIGH)); }
        chip = Some(r);
    }
    b.set_window(old);
    chip
}
/// Arquivos do b43 para PHY G conforme a revisao do nucleo 802.11 (nomes usados em /lib/firmware/b43).
pub fn fw_g(rev: u8) -> Option<&'static str> {
    match rev {
        5..=10 => Some("ucode5.fw pcm5.fw b0g0initvals5.fw b0g0bsinitvals5.fw"),
        13 => Some("ucode13.fw b0g0initvals13.fw b0g0bsinitvals13.fw"),
        _ => None,
    }
}
#[cfg(test)] mod tests {
    use super::*;
    struct Fake { w: u32, dead: bool }
    impl Bus for Fake {
        fn window(&mut self) -> u32 { self.w }
        fn set_window(&mut self, v: u32) { self.w = v }
        fn read(&mut self, off: usize) -> u32 {
            if self.dead { return !0 }
            let i = ((self.w - BASE) / 0x1000) as usize;
            if off == 0 { return 0x4311 | 2 << 16 | 3 << 24 }
            [0x4243_8006 | 3 << 12, 0x4243_812D, 0x4243_8201][i] // cc, 802.11 r13, pcie
        }
    }
    #[test] fn acha_o_nucleo_wifi_e_restaura_janela() {
        let mut f = Fake { w: 0x1234_0000, dead: false };
        let c = scan(&mut f).unwrap();
        assert_eq!((c.id, c.rev, c.n, f.w), (0x4311, 2, 3, 0x1234_0000));
        assert_eq!(c.wlan(), Some(Core { id: CORE_80211, rev: 13 }));
        assert!(fw_g(13).unwrap().starts_with("ucode13"));
    }
    #[test] fn placa_muda() { let mut f = Fake { w: 7, dead: true }; assert!(scan(&mut f).is_none()); assert_eq!(f.w, 7); }
}
