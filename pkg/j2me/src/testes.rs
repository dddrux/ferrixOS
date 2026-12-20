use crate::class::{mutf8, Class, Const};
use crate::inflate::inflar;
use crate::zip::{crc32, Zip};
use crate::Erro;

const ZIP: &[u8] = include_bytes!("../tests/dados.zip");
const CLASSE: &[u8] = include_bytes!("../tests/Teste.class");

#[test]
fn crc_conhecido() { assert_eq!(crc32(b"123456789"), 0xCBF4_3926); }

#[test]
fn inflate_stored() {
    let d = [0x01, 3, 0, 0xfc, 0xff, b'a', b'b', b'c'];
    assert_eq!(inflar(&d, 3, 100), Ok(b"abc".to_vec()));
    assert_eq!(inflar(&d, 3, 2), Err(Erro::Grande));
    assert_eq!(inflar(&d[..6], 3, 100), Err(Erro::Truncado));
}

#[test]
fn zip_lista_e_acha() {
    let z = Zip::abrir(ZIP).unwrap();
    assert_eq!(z.entradas.len(), 4);
    assert!(z.achar("a.txt").is_some() && z.achar("nao.txt").is_none());
    assert_eq!(z.ler("nao.txt"), Err(Erro::Indice));
}

#[test]
fn zip_extrai() {
    let z = Zip::abrir(ZIP).unwrap();
    assert_eq!(z.ler("a.txt").unwrap(), "linha de teste do j2me\n".repeat(200).into_bytes()); // dinamico
    assert_eq!(z.ler("b.bin").unwrap(), (0..=255u8).collect::<Vec<u8>>()); // stored
    assert_eq!(z.ler("c.txt").unwrap(), b"hi".to_vec()); // huffman fixo
    let d = z.ler("d.txt").unwrap();
    assert_eq!(d.len(), z.achar("d.txt").unwrap().tamanho);
    assert!(d.windows(6).any(|w| w == &b"ferrix"[..]));
}

#[test]
fn zip_crc_ruim() {
    let mut v = ZIP.to_vec();
    let p = v.windows(8).position(|w| w == &[0u8, 1, 2, 3, 4, 5, 6, 7][..]).unwrap();
    v[p + 10] ^= 0xff;
    let z = Zip::abrir(&v).unwrap();
    assert_eq!(z.ler("b.bin"), Err(Erro::Crc));
    assert!(Zip::abrir(&v[..10]).is_err());
}

#[test]
fn class_basica() {
    let c = Class::parse(CLASSE).unwrap();
    assert_eq!((c.maior, c.menor), (46, 3));
    assert_eq!(c.nome(), &b"Teste"[..]);
    assert_eq!(c.nome_super(), Some(&b"java/lang/Object"[..]));
    assert_eq!(c.pool[8], Const::Int(42));
    assert_eq!(c.pool[9], Const::Long(123_456_789_012));
    assert_eq!(c.pool[10], Const::Nulo);
    assert_eq!(mutf8(c.utf8(11).unwrap()).unwrap(), "A\u{e7}\u{e3}o");
}

#[test]
fn class_metodo_e_codigo() {
    let c = Class::parse(CLASSE).unwrap();
    let m = c.achar_metodo(b"main", b"()V").unwrap();
    assert_eq!(m.acesso, 9);
    let k = c.codigo(m).unwrap().unwrap();
    assert_eq!((k.max_pilha, k.max_locais, k.codigo), (1, 1, &[0xb1u8][..]));
    assert_eq!(k.excecoes.len(), 1);
    assert!(c.achar_metodo(b"main", b"()I").is_none());
}

#[test]
fn class_erros() {
    let mut v = CLASSE.to_vec(); v[0] = 0;
    assert!(matches!(Class::parse(&v), Err(Erro::Magic)));
    assert!(matches!(Class::parse(&CLASSE[..50]), Err(Erro::Truncado)));
    let mut v = CLASSE.to_vec(); v[7] = 60;
    assert!(matches!(Class::parse(&v), Err(Erro::Versao)));
}

#[test]
fn mutf8_nul_e_invalido() {
    assert_eq!(mutf8(&[0xc0, 0x80]).unwrap(), "\0");
    assert_eq!(mutf8(&[0xff]), Err(Erro::Utf8));
}

#[test]
fn api_nova_rt_e_stub() {
    let mut v = crate::vm::Vm::novo(crate::vm::fonte_jar(include_bytes!("../tests/api.jar").to_vec()));
    let r = v.chamar("T", "run", "()I", &[]).unwrap().unwrap().i();
    assert_eq!(r, 1023, "bits ausentes: {:b}", 1023 ^ r);
}

#[test]
fn telas_form_list_alert() {
    let mut v = crate::vm::Vm::novo(crate::vm::fonte_jar(include_bytes!("../tests/ui.jar").to_vec()));
    v.definir_tela(240, 320);
    let r = v.chamar("U", "run", "()I", &[]).unwrap().unwrap().i();
    assert_eq!(r, 15);
}
