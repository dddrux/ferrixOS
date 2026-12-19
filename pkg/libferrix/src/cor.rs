//! Cores 0xRRGGBB (logica pura, testavel no PC).
/// Mistura linear por canal; `t` em 0..=256 (0 = a, 256 = b).
pub fn mistura(a: u32, b: u32, t: usize) -> u32 {
    let m = |s: u32| { let (x, y) = (((a >> s) & 255) as usize, ((b >> s) & 255) as usize); (((x * (256 - t) + y * t) >> 8) as u32) << s };
    m(0) | m(8) | m(16)
}
#[cfg(test)] mod t { use super::*; #[test] fn mistura_extremos() { assert_eq!(mistura(0x102030, 0xf0e0d0, 0), 0x102030); assert_eq!(mistura(0, 0xff, 128), 0x7f); } }
