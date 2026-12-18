//! EDID 1.x: resolucao preferida (1o descritor de timing detalhado) e ajuste para o modo Bochs VBE. Logica pura, testada no PC.
pub const MIN_W: u32 = 640; pub const MIN_H: u32 = 480; pub const MAX_W: u32 = 1920; pub const MAX_H: u32 = 1200;
/// Valida cabecalho (00 FF*6 00) e checksum; devolve a resolucao preferida (w, h) ou None.
pub fn preferred(e: &[u8]) -> Option<(u32, u32)> {
    if e.len() < 128 || e[..8] != [0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0] { return None }
    if e[..128].iter().fold(0u8, |a, &b| a.wrapping_add(b)) != 0 { return None }
    if e[54] == 0 && e[55] == 0 { return None }                       // sem clock de pixel: nao e descritor de timing
    let w = e[56] as u32 | ((e[58] as u32 >> 4) << 8);
    let h = e[59] as u32 | ((e[61] as u32 >> 4) << 8);
    if w == 0 || h == 0 { None } else { Some((w, h)) }
}
/// Ajusta ao que o driver aceita: largura multipla de 8 (passo de linha alinhado), limites minimo/maximo (teto 1920x1200: acima disso o compositor por software fica lento) e `vram` = bytes de UMA pagina (o chamador passa VRAM/2 para sempre caber 2 paginas = troca sem tearing).
pub fn fit(w: u32, h: u32, vram: u32) -> Option<(u32, u32)> {
    let mut w = (w.clamp(MIN_W, MAX_W)) & !7; let mut h = h.clamp(MIN_H, MAX_H);
    while w * h * 4 > vram { if w <= MIN_W || h <= MIN_H { return None } w = (w - 8).max(MIN_W); h = h.saturating_sub(6).max(MIN_H) }
    Some((w, h))
}
/// Janela do QEMU (teste.sh): a resolucao acompanha a janela, mas so entre 800x600 e 1280x720.
pub const WIN_MIN: (u32, u32) = (800, 600); pub const WIN_MAX: (u32, u32) = (1280, 720);
pub fn fit_win(w: u32, h: u32, vram: u32) -> Option<(u32, u32)> { fit(w.clamp(WIN_MIN.0, WIN_MAX.0), h.clamp(WIN_MIN.1, WIN_MAX.1), vram) }
#[cfg(test)] mod tests {
    use super::*;
    fn mk(w: u32, h: u32) -> [u8; 128] {
        let mut e = [0u8; 128]; e[1..7].fill(0xFF); e[54] = 1;
        e[56] = w as u8; e[58] = ((w >> 8) as u8) << 4; e[59] = h as u8; e[61] = ((h >> 8) as u8) << 4;
        let s = e[..127].iter().fold(0u8, |a, &b| a.wrapping_add(b)); e[127] = 0u8.wrapping_sub(s); e
    }
    #[test] fn janela_800x600_a_1280x720() {
        let v = 64 << 20;
        assert_eq!(fit_win(400, 300, v), Some((800, 600))); assert_eq!(fit_win(1920, 1080, v), Some((1280, 720)));
        assert_eq!(fit_win(1000, 650, v), Some((1000, 650))); assert_eq!(fit_win(1003, 900, v), Some((1000, 720)));
    }
    #[test] fn le_resolucao() { assert_eq!(preferred(&mk(1366, 768)), Some((1366, 768))); assert_eq!(preferred(&mk(1920, 1080)), Some((1920, 1080))) }
    #[test] fn rejeita_ruim() {
        let mut e = mk(800, 600); e[127] ^= 1; assert_eq!(preferred(&e), None);
        assert_eq!(preferred(&[0u8; 128]), None); assert_eq!(preferred(&[0u8; 10]), None);
        let mut z = mk(800, 600); z[54] = 0; z[127] = z[127].wrapping_sub(1); assert_eq!(preferred(&z), None);
    }
    #[test] fn ajusta() {
        assert_eq!(fit(1366, 768, 16 << 20), Some((1360, 768))); assert_eq!(fit(100, 100, 16 << 20), Some((640, 480)));
        assert_eq!(fit(9000, 9000, 64 << 20), Some((1920, 1200)));
        let (w, h) = fit(2560, 1600, 8 << 20).unwrap(); assert!(w * h * 4 <= 8 << 20 && w % 8 == 0);
        assert_eq!(fit(1024, 768, 1 << 20), None);
    }
}
