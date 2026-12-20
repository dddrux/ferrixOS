//! Manifesto/JAD, ciclo de vida do MIDlet e Thread cooperativo, com classes montadas por `tests/gerar.py` (sem javac).
use crate::manifest::Atributos;
use crate::midlet::{listar, Midlet};
use crate::vm::{fonte_jar, Valor, Vm};
use alloc::vec::Vec;

const JAR: &[u8] = include_bytes!("../tests/midlet.jar");
fn i(x: i32) -> Valor { Valor::I(x) }

#[test]
fn manifesto_e_jad() {
    let a = Atributos::parse("Manifest-Version: 1.0\r\nMIDlet-1: Jogo, /i.png, br.Jogo\r\nMIDlet-2: Outro,,br.Outro\r\nDescricao: linha longa\r\n  continua\r\n\r\nNome: outra-secao\r\n");
    assert_eq!(a.get("midlet-1"), Some("Jogo, /i.png, br.Jogo"));
    assert_eq!(a.get("Descricao"), Some("linha longa continua"));
    assert_eq!(a.get("Nome"), None); // so a secao principal
    let m = a.midlets();
    assert_eq!((m.len(), m[0].classe.as_str(), m[0].icone.as_str(), m[1].nome.as_str()), (2, "br.Jogo", "/i.png", "Outro"));
    let mut b = a.clone(); b.mesclar(&Atributos::parse("Descricao: do jad\nNovo: x"));
    assert_eq!((b.get("Descricao"), b.get("Novo")), (Some("do jad"), Some("x")));
}

#[test]
fn listar_do_jar() {
    let (at, m) = listar(JAR, Some("MIDlet-Vendor: JAD\nExtra: 1")).unwrap();
    assert_eq!((m.len(), m[0].nome.as_str(), m[0].classe.as_str(), m[1].classe.as_str()), (2, "Teste", "M", "G"));
    assert_eq!((at.get("MIDlet-Vendor"), at.get("Extra")), (Some("JAD"), Some("1"))); // jad vence
}

#[test]
fn ciclo_de_vida() {
    let mut m = Midlet::abrir(JAR.to_vec(), None, 0).unwrap();
    assert_eq!(m.nome, "Teste");
    m.iniciar().unwrap();
    assert_eq!(m.vm.chamar("M", "est", "()I", &[]), Ok(Some(i(1))));
    m.pausar().unwrap();
    assert_eq!(m.vm.chamar("M", "est", "()I", &[]), Ok(Some(i(2))));
    assert!(!m.vm.destruido);
    m.destruir().unwrap();
    assert_eq!(m.vm.chamar("M", "est", "()I", &[]), Ok(Some(i(3))));
    assert!(m.vm.destruido); // notifyDestroyed
}

#[test]
fn propriedades_do_aplicativo() {
    let mut m = Midlet::abrir(JAR.to_vec(), Some("Cor: azul"), 0).unwrap();
    let k = Valor::R(m.vm.nova_str("Cor"));
    let r = m.vm.chamar("M", "getAppProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[Valor::R(m.obj), k]).unwrap().unwrap();
    assert_eq!(m.vm.saida, ""); assert!(r.r() != 0);
    let k2 = Valor::R(m.vm.nova_str("Inexistente"));
    assert_eq!(m.vm.chamar("M", "getAppProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[Valor::R(m.obj), k2]), Ok(Some(Valor::R(0))));
}

#[test]
fn thread_com_sleep_roda_de_forma_cooperativa() {
    let mut m = Midlet::abrir(JAR.to_vec(), None, 0).unwrap();
    m.iniciar().unwrap(); // startApp cria e inicia um W (extends Thread)
    assert_eq!(m.vm.fios_vivos(), 1);
    assert_eq!(m.vm.chamar("W", "n", "()I", &[]), Ok(Some(i(0)))); // ainda nao rodou
    assert_eq!(m.passo(0, 1000), Ok(1)); // 1a fatia: n=1, dorme 10 ms
    assert_eq!(m.vm.chamar("W", "n", "()I", &[]), Ok(Some(i(1))));
    assert_eq!(m.passo(5, 1000), Ok(1)); // ainda dormindo (5 < 10)
    assert_eq!(m.vm.chamar("W", "n", "()I", &[]), Ok(Some(i(1))));
    let mut vivos = 1;
    for _ in 0..10 { if vivos == 0 { break } vivos = m.passo(10, 1000).unwrap(); }
    assert_eq!(vivos, 0);
    assert_eq!(m.vm.chamar("W", "n", "()I", &[]), Ok(Some(i(3))));
}

#[test]
fn thread_com_runnable() {
    let jar: Vec<u8> = JAR.to_vec();
    let mut v = Vm::novo(fonte_jar(jar));
    let t = v.novo_obj("java/lang/Thread").unwrap();
    let r = v.novo_obj("R").unwrap();
    v.raizes.push(t); v.raizes.push(r);
    v.chamar("java/lang/Thread", "<init>", "(Ljava/lang/Runnable;)V", &[Valor::R(t), Valor::R(r)]).unwrap();
    assert_eq!(v.chamar("java/lang/Thread", "isAlive", "()Z", &[Valor::R(t)]), Ok(Some(i(0)))); // so apos start()
    v.chamar("java/lang/Thread", "start", "()V", &[Valor::R(t)]).unwrap();
    assert_eq!(v.chamar("java/lang/Thread", "isAlive", "()Z", &[Valor::R(t)]), Ok(Some(i(1))));
    assert_eq!(v.rodar_fios(100), Ok(0));
    assert_eq!(v.chamar("R", "r", "()I", &[]), Ok(Some(i(1))));
    assert_eq!(v.chamar("java/lang/Thread", "isAlive", "()Z", &[Valor::R(t)]), Ok(Some(i(0))));
}
