//! Patch 6: PNG, recursos do jar (InputStream), Image.createImage e RMS. MIDlet `P` montado por tests/gerar.py.
use crate::{midlet::Midlet, png, vm::Valor};

const JAR: &[u8] = include_bytes!("../tests/recursos.jar");
const RGBA: &[u8] = include_bytes!("../tests/rgba4.png");
const PAL4: &[u8] = include_bytes!("../tests/pal4.png");
const GRAY1: &[u8] = include_bytes!("../tests/gray1.png");

fn estatico(m: &mut Midlet, nome: &str) -> i32 { m.vm.chamar("P", nome, "()I", &[]).unwrap().unwrap().i() }

#[test]
fn png_rgba_com_todos_os_filtros() {
    let (w, h, px) = png::decodificar(RGBA).unwrap(); assert_eq!((w, h), (4, 4));
    for y in 0..4u32 { for x in 0..4u32 {
        assert_eq!(px[(y * 4 + x) as usize], (255 - x * 50) << 24 | (x * 60) << 16 | (y * 60) << 8 | 100, "pixel {},{}", x, y);
    } }
}

#[test]
fn png_paleta_4bits_com_trns_e_cinza_1bit() {
    let (w, h, px) = png::decodificar(PAL4).unwrap(); assert_eq!((w, h), (5, 2));
    let (r, g, b) = (0xFFFF0000u32, 0x8000FF00u32, 0xFF0000FFu32);
    assert_eq!(px, [r, g, b, g, r, b, b, r, r, g]);
    let (w, h, px) = png::decodificar(GRAY1).unwrap(); assert_eq!((w, h), (9, 1));
    let esperado: Vec<u32> = [1, 0, 1, 1, 0, 0, 1, 0, 1].iter().map(|&v| if v == 1 { 0xFFFFFFFF } else { 0xFF000000 }).collect();
    assert_eq!(px, esperado);
}

#[test]
fn png_invalido_vira_erro() {
    assert!(png::decodificar(b"nao e png").is_err());
    assert!(png::decodificar(&RGBA[..RGBA.len() - 20]).is_err()); // truncado
}

#[test]
fn midlet_le_recurso_imagem_e_rms() {
    let mut m = Midlet::abrir(JAR.to_vec(), None, 0).unwrap(); m.tamanho_tela(10, 10);
    m.iniciar().unwrap();
    assert_eq!(estatico(&mut m, "w"), 4); // Image.createImage("/rgba4.png").getWidth()
    assert_eq!(estatico(&mut m, "b"), 137); // primeiro byte do PNG via getResourceAsStream().read()
    assert_eq!((estatico(&mut m, "r"), estatico(&mut m, "n")), (9, 1)); // addRecord/getRecord/getNumRecords
    assert!(m.rms_alterado()); assert!(!m.rms_alterado());
}

#[test]
fn rms_persiste_pelo_host() {
    let mut a = Midlet::abrir(JAR.to_vec(), None, 0).unwrap(); a.iniciar().unwrap();
    let salvo = a.exportar_rms(); assert_eq!(&salvo[..4], b"J2RS");
    let mut b = Midlet::abrir(JAR.to_vec(), None, 0).unwrap();
    b.importar_rms(&salvo).unwrap(); b.iniciar().unwrap();
    assert_eq!(estatico(&mut b, "n"), 2); // o registro antigo + o novo
    assert!(b.importar_rms(&salvo[..salvo.len() - 1]).is_err()); // truncado: erro e nada muda
    assert_eq!(b.vm.ext.lojas["s"].regs.len(), 2);
    assert!(b.importar_rms(b"XXXX").is_err());
}

#[test]
fn recurso_inexistente_da_null_e_rms_erros() {
    let mut m = Midlet::abrir(JAR.to_vec(), None, 0).unwrap();
    let c = m.vm.chamar("java/lang/Object", "getClass", "()Ljava/lang/Class;", &[Valor::R(m.obj)]).unwrap().unwrap();
    let nome = Valor::R(m.vm.nova_str("/nao-existe.png"));
    let r = m.vm.chamar("java/lang/Class", "getResourceAsStream", "(Ljava/lang/String;)Ljava/io/InputStream;", &[c, nome]).unwrap().unwrap();
    assert_eq!(r, Valor::R(0));
    let loja = Valor::R(m.vm.nova_str("x"));
    let e = m.vm.chamar("javax/microedition/rms/RecordStore", "openRecordStore", "(Ljava/lang/String;Z)Ljavax/microedition/rms/RecordStore;", &[loja, Valor::I(0)]);
    assert!(e.is_err(), "abrir loja inexistente sem criar deve lancar RecordStoreNotFoundException");
}
