use crate::grafico::*;
use alloc::vec::Vec;

const P: u32 = 0xFFFF0000;
fn g(w: i32, h: i32) -> (Img, Gfx) { let mut gf = Gfx::novo(1, w, h); gf.cor = 0xFF0000; (Img::nova(w, h, 0xFF000000), gf) }
fn n(i: &Img) -> usize { i.px.iter().filter(|&&p| p == P).count() }

#[test]
fn retangulos_e_clip() {
    let (mut i, mut gf) = g(10, 10);
    fill_rect(&mut i, &gf, 2, 2, 3, 4); assert_eq!(n(&i), 12);
    assert_eq!(i.pega(2, 2), P); assert_eq!(i.pega(4, 5), P); assert_eq!(i.pega(5, 5), 0xFF000000);
    let (mut j, _) = g(10, 10); draw_rect(&mut j, &gf, 1, 1, 4, 3); assert_eq!(n(&j), 5 + 5 + 2 + 2); // (w+1)x(h+1) contorno
    gf.clip = (0, 0, 3, 3); let (mut k, _) = g(10, 10); fill_rect(&mut k, &gf, 0, 0, 9, 9); assert_eq!(n(&k), 9);
    gf.clip = (0, 0, 10, 10); gf.tx = 8; let (mut t, _) = g(10, 10); fill_rect(&mut t, &gf, 0, 0, 5, 1); assert_eq!(n(&t), 2); // translate + corte na borda
}
#[test]
fn linhas_e_triangulo() {
    let (mut i, gf) = g(8, 8); draw_line(&mut i, &gf, 0, 0, 7, 7); assert_eq!(n(&i), 8); assert_eq!(i.pega(3, 3), P);
    let (mut h, _) = g(8, 8); draw_line(&mut h, &gf, 7, 2, 1, 2); assert_eq!(n(&h), 7);
    let (mut t, _) = g(10, 10); fill_triangle(&mut t, &gf, 0, 0, 8, 0, 0, 8); let c = n(&t); assert!(c >= 40 && c <= 50, "{}", c);
}
#[test]
fn arcos() {
    let (mut i, gf) = g(20, 20); fill_arc(&mut i, &gf, 0, 0, 20, 20, 0, 360);
    let c = n(&i); assert!(c >= 300 && c <= 330, "circulo {}", c); // area ~ pi*100
    let (mut m, _) = g(20, 20); fill_arc(&mut m, &gf, 0, 0, 20, 20, 0, 180); // metade de cima
    assert_eq!(m.pega(10, 3), P); assert_eq!(m.pega(10, 16), 0xFF000000);
    let (mut d, _) = g(20, 20); draw_arc(&mut d, &gf, 0, 0, 19, 19, 0, 360); assert_eq!(d.pega(0, 9) == P || d.pega(0, 10) == P, true); assert_eq!(d.pega(9, 9), 0xFF000000);
}
#[test]
fn texto_e_ancoras() {
    let (mut i, gf) = g(60, 30); let s: Vec<u16> = "Hi".encode_utf16().collect();
    draw_texto(&mut i, &gf, &s, 1, 1, TOP | LEFT); let a = n(&i); assert!(a > 10);
    assert!(i.px.iter().enumerate().all(|(k, &p)| p != P || ((k as i32 % 60) < 1 + 2 * fonte(1).w + 1))); // nada fora das 2 celulas
    let (mut j, _) = g(60, 30); draw_texto(&mut j, &gf, &s, 59, 29, BOTTOM | RIGHT); assert_eq!(n(&j), a); // mesma forma, outra posicao
    assert_eq!(largura_texto(1, 2), 2 * fonte(1).w);
}
#[test]
fn imagens_e_transformacoes() {
    let (mut dst, gf) = g(8, 8);
    let mut src = Img::nova(2, 1, 0); src.px = alloc::vec![P, 0xFF0000FF]; // vermelho, azul
    draw_regiao(&mut dst, &gf, &src, 0, 0, 2, 1, 0, 0, 0, TOP | LEFT);
    assert_eq!((dst.pega(0, 0), dst.pega(1, 0)), (P, 0xFF0000FF));
    draw_regiao(&mut dst, &gf, &src, 0, 0, 2, 1, 2, 0, 2, TOP | LEFT); // espelho horizontal
    assert_eq!((dst.pega(0, 2), dst.pega(1, 2)), (0xFF0000FF, P));
    draw_regiao(&mut dst, &gf, &src, 0, 0, 2, 1, 5, 0, 4, TOP | LEFT); // rot 90 horario: vira 1x2 (vermelho em cima)
    assert_eq!((dst.pega(0, 4), dst.pega(0, 5)), (P, 0xFF0000FF));
    draw_regiao(&mut dst, &gf, &src, 0, 0, 2, 1, 6, 4, 4, TOP | LEFT); // rot 270: azul em cima
    assert_eq!((dst.pega(4, 4), dst.pega(4, 5)), (0xFF0000FF, P));
    let mut sa = Img::nova(1, 1, 0); sa.px = alloc::vec![0x80FFFFFF]; // meio transparente sobre preto ~ cinza
    let (mut f, _) = g(2, 2); draw_regiao(&mut f, &gf, &sa, 0, 0, 1, 1, 0, 0, 0, TOP | LEFT); let c = f.pega(0, 0) & 255; assert!(c >= 126 && c <= 130);
    let (mut r, _) = g(4, 4); draw_rgb(&mut r, &gf, &[0x00112233, 0x00445566], 0, 2, 1, 1, 2, 1, false); assert_eq!((r.pega(1, 1), r.pega(2, 1)), (0xFF112233, 0xFF445566));
}
