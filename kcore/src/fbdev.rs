//! Linux fbdev: `fb_var_screeninfo` (160 bytes) e `fb_fix_screeninfo` (68 bytes em i386) para FBIOGET_VSCREENINFO / FBIOGET_FSCREENINFO.
pub const FBIOGET_VSCREENINFO: u32 = 0x4600; pub const FBIOPUT_VSCREENINFO: u32 = 0x4601; pub const FBIOGET_FSCREENINFO: u32 = 0x4602;
pub const FBIOGETCMAP: u32 = 0x4604; pub const FBIOPUTCMAP: u32 = 0x4605; pub const FBIOPAN_DISPLAY: u32 = 0x4606; pub const FBIOBLANK: u32 = 0x4611;
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Mode { pub w: u32, pub h: u32, pub bpp: u32, pub pitch: u32, pub base: u32 }
fn put(b: &mut [u8], o: usize, v: u32) { b[o..o + 4].copy_from_slice(&v.to_le_bytes()) }
/// Layout de cores por bpp: (off, len) de R, G, B, A.
pub fn layout(bpp: u32) -> [(u32, u32); 4] { match bpp { 16 => [(11, 5), (5, 6), (0, 5), (0, 0)], 24 => [(16, 8), (8, 8), (0, 8), (0, 0)], _ => [(16, 8), (8, 8), (0, 8), (24, 8)] } }
pub fn var_info(m: &Mode) -> [u8; 160] {
    let mut b = [0u8; 160];
    put(&mut b, 0, m.w); put(&mut b, 4, m.h); put(&mut b, 8, m.w); put(&mut b, 12, m.h);   // xres yres xres_virtual yres_virtual (x/yoffset = 0)
    put(&mut b, 24, m.bpp);
    for (i, (off, len)) in layout(m.bpp).iter().enumerate() { put(&mut b, 32 + i * 12, *off); put(&mut b, 36 + i * 12, *len) }
    put(&mut b, 84, 0xFFFF_FFFF); put(&mut b, 88, 0xFFFF_FFFF);                            // height/width em mm: desconhecido
    put(&mut b, 116, 1);                                                                    // vmode = FB_VMODE_NONINTERLACED
    b
}
pub fn fix_info(m: &Mode) -> [u8; 68] {
    let mut b = [0u8; 68];
    b[..5].copy_from_slice(b"VESA\0");
    put(&mut b, 16, m.base); put(&mut b, 20, m.pitch * m.h);                                // smem_start, smem_len
    put(&mut b, 24, 0); put(&mut b, 28, 2);                                                 // type = PACKED_PIXELS, visual = TRUECOLOR
    put(&mut b, 44, m.pitch);                                                               // line_length
    b
}
#[cfg(test)] mod t { use super::*;
    #[test] fn info() {
        let m = Mode { w: 1024, h: 768, bpp: 32, pitch: 4096, base: 0xE000_0000 };
        let (v, f) = (var_info(&m), fix_info(&m));
        assert_eq!(u32::from_le_bytes(v[0..4].try_into().unwrap()), 1024); assert_eq!(u32::from_le_bytes(v[24..28].try_into().unwrap()), 32);
        assert_eq!(u32::from_le_bytes(v[32..36].try_into().unwrap()), 16);
        assert_eq!(u32::from_le_bytes(f[44..48].try_into().unwrap()), 4096); assert_eq!(&f[..4], b"VESA");
    } }
