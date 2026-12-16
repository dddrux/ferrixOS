//! Imagem de fundo do login: fonte RGB565 (little endian, 2 bytes/pixel) ampliada em tempo real, uma linha por vez (sem buffer grande).
/// Tamanho da imagem do lago embutida na imagem de disco (`tools/mkwall.py` gera `userland/lago.565`).
pub const LAGO_W: usize = 320;
pub const LAGO_H: usize = 180;
fn px(src: &[u8], sw: usize, x: usize, y: usize) -> (u32, u32, u32) {
    let i = (y * sw + x) * 2;
    let v = u16::from_le_bytes([src[i], src[i + 1]]) as u32;
    let (r, g, b) = (v >> 11 & 31, v >> 5 & 63, v & 31);
    (r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2)
}
/// Linha `y` (0..dh) de `dw` x `dh` pixels, modo "cobrir" (centraliza e corta o excesso), bilinear. `out.len() >= dw`; saida 0x00RRGGBB.
/// `src` precisa ter `sw * sh * 2` bytes; se for menor, a linha sai preta.
pub fn cover_row(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize, y: usize, out: &mut [u32]) {
    if sw < 2 || sh < 2 || dw == 0 || dh == 0 || y >= dh || src.len() < sw * sh * 2 || out.len() < dw { for o in out.iter_mut() { *o = 0 } return }
    let step = (sw * 65536 / dw).min(sh * 65536 / dh).max(1);
    let (ox, oy) = ((sw * 65536).saturating_sub(dw * step) / 2, (sh * 65536).saturating_sub(dh * step) / 2);
    let fy = oy + y * step;
    let (y0, ay) = ((fy >> 16).min(sh - 1), ((fy >> 8) & 255) as u32);
    let y1 = (y0 + 1).min(sh - 1);
    for (x, o) in out.iter_mut().take(dw).enumerate() {
        let fx = ox + x * step;
        let (x0, ax) = ((fx >> 16).min(sw - 1), ((fx >> 8) & 255) as u32);
        let x1 = (x0 + 1).min(sw - 1);
        let (a, b, c, d) = (px(src, sw, x0, y0), px(src, sw, x1, y0), px(src, sw, x0, y1), px(src, sw, x1, y1));
        let mix = |p: u32, q: u32, r: u32, s: u32| { let t = p * (256 - ax) + q * ax; let u = r * (256 - ax) + s * ax; (t * (256 - ay) + u * ay) >> 16 };
        *o = mix(a.0, b.0, c.0, d.0) << 16 | mix(a.1, b.1, c.1, d.1) << 8 | mix(a.2, b.2, c.2, d.2);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn solida(w: usize, h: usize, v: u16) -> Vec<u8> { (0..w * h).flat_map(|_| v.to_le_bytes()).collect() }
    #[test] fn cor_lisa_continua_lisa() {
        let s = solida(LAGO_W, LAGO_H, 0xF800);                       // vermelho puro
        let mut o = vec![0u32; 1024];
        for y in [0, 1, 299, 599] { cover_row(&s, LAGO_W, LAGO_H, 1024, 600, y, &mut o); assert!(o.iter().all(|&p| p == 0xFF0000), "y={y}") }
    }
    #[test] fn metades_e_centralizacao() {
        // esquerda preta, direita branca; destino com mesma proporcao: a transicao fica no meio
        let mut s = solida(LAGO_W, LAGO_H, 0);
        for y in 0..LAGO_H { for x in LAGO_W / 2..LAGO_W { let i = (y * LAGO_W + x) * 2; s[i] = 0xFF; s[i + 1] = 0xFF } }
        let mut o = vec![0u32; 640];
        cover_row(&s, LAGO_W, LAGO_H, 640, 360, 100, &mut o);
        assert_eq!(o[10], 0); assert_eq!(o[630], 0xFFFFFF); assert!(o[319] < 0x808080 && o[321] > 0x7F7F7F);
        // destino mais "alto" que a fonte: corta as laterais mas continua centrado
        let mut o = vec![0u32; 300];
        cover_row(&s, LAGO_W, LAGO_H, 300, 600, 300, &mut o);
        assert_eq!(o[10], 0); assert_eq!(o[290], 0xFFFFFF);
    }
    #[test] fn entradas_invalidas_dao_preto() {
        let mut o = vec![7u32; 8];
        cover_row(&[0; 10], LAGO_W, LAGO_H, 8, 8, 0, &mut o); assert!(o.iter().all(|&p| p == 0));
        let mut o = vec![7u32; 8];
        cover_row(&solida(LAGO_W, LAGO_H, 1), LAGO_W, LAGO_H, 8, 8, 9, &mut o); assert!(o.iter().all(|&p| p == 0));
    }
}
