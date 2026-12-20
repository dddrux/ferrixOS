//! lcdui de ponta a ponta: MIDlet `G` mostra o Canvas `C` (classes montadas por tests/gerar.py).
use crate::midlet::Midlet;
use crate::vm::Valor;

const JAR: &[u8] = include_bytes!("../tests/midlet.jar");
const L: &str = "javax/microedition/lcdui/";
fn i(x: i32) -> Valor { Valor::I(x) }
fn abrir() -> Midlet { let mut m = Midlet::abrir(JAR.to_vec(), None, 1).unwrap(); m.tamanho_tela(40, 30); m }

#[test]
fn canvas_pinta_pelo_paint_do_midlet() {
    let mut m = abrir();
    assert_eq!(m.quadro(), Ok(false)); // nada exibido ainda
    m.iniciar().unwrap();
    assert_eq!(m.quadro(), Ok(true));
    let (px, w, h) = m.tela(); assert_eq!((w, h), (40, 30));
    let p = |x: i32, y: i32| px[(y * w + x) as usize];
    assert_eq!((p(2, 2), p(11, 6)), (0xFFFF0000, 0xFFFF0000)); // fillRect(2,2,10,5) vermelho
    assert_eq!((p(12, 2), p(2, 7), p(0, 0)), (0xFF000000, 0xFF000000, 0xFF000000));
    let verdes = (20..30).flat_map(|y| (0..40).map(move |x| (x, y))).filter(|&(x, y)| p(x, y) == 0xFF00FF00).count();
    assert!(verdes > 10, "texto 'Hi' nao apareceu ({})", verdes);
    assert_eq!(m.quadro(), Ok(false)); // sem repaint, nada a fazer
}

#[test]
fn teclas_e_repaint() {
    let mut m = abrir(); m.iniciar().unwrap(); m.quadro().unwrap();
    m.tecla_pressionada(53).unwrap(); // FIRE
    assert_eq!(m.vm.chamar("C", "tecla", "()I", &[]), Ok(Some(i(53))));
    assert_eq!(m.quadro(), Ok(true)); // keyPressed chamou repaint()
    assert_eq!(m.vm.chamar(&format!("{}Canvas", L), "getGameAction", "(I)I", &[Valor::R(m.vm.atual), i(53)]), Ok(Some(i(8))));
    assert_eq!(m.vm.chamar(&format!("{}Canvas", L), "getGameAction", "(I)I", &[Valor::R(m.vm.atual), i(-1)]), Ok(Some(i(1))));
}

#[test]
fn comandos_e_listener() {
    let mut m = abrir(); m.iniciar().unwrap();
    let c = m.comandos(); assert_eq!(c.len(), 1);
    assert_eq!((c[0].1.as_str(), c[0].2, c[0].3), ("Sair", 7, 1));
    m.acionar_comando(c[0].0).unwrap();
    assert_eq!(m.vm.chamar("C", "cmd", "()I", &[]), Ok(Some(i(1))));
}

#[test]
fn imagem_fora_da_tela_e_drawimage() {
    let mut m = abrir(); m.iniciar().unwrap(); m.quadro().unwrap();
    let img = format!("{}Image", L);
    let im = m.vm.chamar(&img, "createImage", "(II)Ljavax/microedition/lcdui/Image;", &[i(4), i(4)]).unwrap().unwrap();
    let g = m.vm.chamar(&img, "getGraphics", "()Ljavax/microedition/lcdui/Graphics;", &[im]).unwrap().unwrap();
    let gc = format!("{}Graphics", L);
    m.vm.chamar(&gc, "setColor", "(I)V", &[g, i(0x0000FF)]).unwrap();
    m.vm.chamar(&gc, "fillRect", "(IIII)V", &[g, i(0), i(0), i(2), i(2)]).unwrap();
    assert_eq!(m.vm.chamar(&img, "getWidth", "()I", &[im]), Ok(Some(i(4))));
    let tela = Valor::R(crate::lcdui::graphics_da_tela(&mut m.vm));
    let args = [tela, im, i(10), i(10), i(20)]; // TOP|LEFT
    assert_eq!(m.vm.chamar(&gc, "drawImage", "(Ljavax/microedition/lcdui/Image;III)Z", &args), Ok(Some(i(1))));
    let (px, w, _) = m.tela();
    assert_eq!((px[(10 * w + 10) as usize], px[(13 * w + 13) as usize]), (0xFF0000FF, 0xFFFFFFFF)); // azul no 2x2, resto branco
    // translate + clip no Graphics da tela
    m.vm.chamar(&gc, "translate", "(II)V", &[tela, i(5), i(5)]).unwrap();
    m.vm.chamar(&gc, "setClip", "(IIII)V", &[tela, i(0), i(0), i(2), i(2)]).unwrap();
    m.vm.chamar(&gc, "setColor", "(I)V", &[tela, i(0xFF0000)]).unwrap();
    m.vm.chamar(&gc, "fillRect", "(IIII)V", &[tela, i(0), i(0), i(9), i(9)]).unwrap();
    let (px, w, _) = m.tela(); // fillRect em (5,5) deslocado, cortado pelo clip 2x2
    assert_eq!((px[(5 * w + 5) as usize], px[(6 * w + 6) as usize], px[(7 * w + 7) as usize]), (0xFFFF0000, 0xFFFF0000, 0xFF000000));
}
