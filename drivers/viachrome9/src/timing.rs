//! Cálculo de timing e codificação dos registradores CRTC VGA padrão (CR00-CR18).
//! Cobre até 2048 px horizontais e 1024 linhas verticais; bits estendidos da VIA
//! (CR33-CR36...) e PLL NÃO estão aqui: dependem do chip e ficam para validação.

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub pclk_khz: u32,
    pub h_active: u16, pub h_fp: u16, pub h_sync: u16, pub h_bp: u16,
    pub v_active: u16, pub v_fp: u16, pub v_sync: u16, pub v_bp: u16,
    pub hsync_neg: bool, pub vsync_neg: bool,
}

impl Timing {
    /// 1280x768@60 (reduced blanking), típico do painel do HP 2133.
    pub const M1280X768: Timing = Timing { pclk_khz: 68250,
        h_active: 1280, h_fp: 48, h_sync: 32, h_bp: 80,
        v_active: 768, v_fp: 3, v_sync: 7, v_bp: 12, hsync_neg: false, vsync_neg: true };
    pub fn h_total(&self) -> u32 { self.h_active as u32 + self.h_fp as u32 + self.h_sync as u32 + self.h_bp as u32 }
    pub fn v_total(&self) -> u32 { self.v_active as u32 + self.v_fp as u32 + self.v_sync as u32 + self.v_bp as u32 }
    pub fn refresh_hz(&self) -> u32 {
        let d = self.h_total() as u64 * self.v_total() as u64;
        if d == 0 { 0 } else { (self.pclk_khz as u64 * 1000 / d) as u32 }
    }
}

/// Valores prontos para escrever em CR00..CR18 (índice = nº do registrador) + MISC.
#[derive(Debug, PartialEq)]
pub struct Crtc { pub cr: [u8; 0x19], pub misc: u8 }

pub fn encode(t: &Timing) -> Option<Crtc> {
    let (ha, ht) = (t.h_active as u32, t.h_total());
    let (va, vt) = (t.v_active as u32, t.v_total());
    if t.pclk_khz == 0 || ha == 0 || va == 0 { return None; }
    if ht % 8 != 0 || ha % 8 != 0 || t.h_fp % 8 != 0 || t.h_sync % 8 != 0 || !(5..=260).contains(&(ht / 8)) || vt > 1024 { return None; }
    let hde = ha / 8 - 1;
    let hss = (ha + t.h_fp as u32) / 8;
    let hse = (ha + t.h_fp as u32 + t.h_sync as u32) / 8;
    let hbs = hde; let hbe = ht / 8 - 1;
    let vde = va - 1;
    let vss = va + t.v_fp as u32;
    let vse = vss + t.v_sync as u32;
    let vbs = vde; let vbe = vt - 1;
    let vtot = vt - 2;
    let mut cr = [0u8; 0x19];
    cr[0x00] = (ht / 8 - 5) as u8;
    cr[0x01] = hde as u8;
    cr[0x02] = hbs as u8;
    cr[0x03] = 0x80 | (hbe & 0x1F) as u8;
    cr[0x04] = hss as u8;
    cr[0x05] = (((hbe >> 5) & 1) << 7 | (hse & 0x1F)) as u8;
    cr[0x06] = (vtot & 0xFF) as u8;
    cr[0x07] = (((vtot >> 8) & 1) | ((vde >> 8) & 1) << 1 | ((vss >> 8) & 1) << 2 | ((vbs >> 8) & 1) << 3
        | 1 << 4 | ((vtot >> 9) & 1) << 5 | ((vde >> 9) & 1) << 6 | ((vss >> 9) & 1) << 7) as u8;
    cr[0x09] = (((vbs >> 9) & 1) << 5) as u8;
    cr[0x10] = (vss & 0xFF) as u8;
    cr[0x11] = (vse & 0x0F) as u8; // bit7=0: destrava CR00-07
    cr[0x12] = (vde & 0xFF) as u8;
    cr[0x15] = (vbs & 0xFF) as u8;
    cr[0x16] = (vbe & 0xFF) as u8;
    cr[0x17] = 0xE3;
    cr[0x18] = 0xFF;
    let misc = 0x23 | ((t.hsync_neg as u8) << 6) | ((t.vsync_neg as u8) << 7);
    Some(Crtc { cr, misc })
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn m1280() {
        let t = Timing::M1280X768;
        assert_eq!(t.h_total(), 1440); assert_eq!(t.v_total(), 790);
        assert_eq!(t.refresh_hz(), 59);
        let c = encode(&t).unwrap();
        assert_eq!(c.cr[0], 175); assert_eq!(c.cr[1], 159);
        assert_eq!(c.cr[0x12], (767 & 0xFF) as u8);
        assert_eq!(c.misc & 0xC0, 0x80);
    }
    #[test] fn rejeita_invalidos() {
        let base = Timing::M1280X768;
        for t in [Timing { h_active: 0, ..base }, Timing { v_active: 0, ..base }, Timing { pclk_khz: 0, ..base },
                  Timing { h_active: 8, h_fp: 8, h_sync: 8, h_bp: 8, ..base }, Timing { v_bp: 400, ..base }, Timing { h_bp: 1000, ..base }] {
            assert!(encode(&t).is_none());
        }
        assert_eq!(Timing { h_active: 0, h_fp: 0, h_sync: 0, h_bp: 0, ..base }.refresh_hz(), 0);
    }
    #[test] fn rejeita() { let mut t = Timing::M1280X768; t.h_fp = 3; assert!(encode(&t).is_none()); }
}
