use crate::vm::{Valor, Vm, VmErro};

fn vm() -> Vm {
    let b: &'static [u8] = include_bytes!("../tests/Vm.class");
    Vm::novo(Box::new(move |n: &str| if n == "Vm" { Some(b.to_vec()) } else { None }))
}
fn i(x: i32) -> Valor { Valor::I(x) }

#[test]
fn aritmetica_e_recursao() {
    let mut v = vm();
    assert_eq!(v.chamar("Vm", "soma", "(II)I", &[i(2), i(3)]), Ok(Some(i(5))));
    assert_eq!(v.chamar("Vm", "fat", "(I)I", &[i(5)]), Ok(Some(i(120))));
    assert_eq!(v.chamar("Vm", "somar", "(I)I", &[i(10)]), Ok(Some(i(55))));
}

#[test]
fn excecoes() {
    let mut v = vm();
    assert_eq!(v.chamar("Vm", "dividir", "(II)I", &[i(7), i(2)]), Ok(Some(i(3))));
    assert_eq!(v.chamar("Vm", "dividir", "(II)I", &[i(1), i(0)]), Ok(Some(i(-1))));
    assert_eq!(v.chamar("Vm", "lancar", "()V", &[]), Err(VmErro::Excecao("java/lang/RuntimeException".into())));
}

#[test]
fn saida_padrao() {
    let mut v = vm();
    assert_eq!(v.chamar("Vm", "ola", "()V", &[]), Ok(None));
    assert_eq!(v.saida, "Ola\n42\n");
}

#[test]
fn objetos_estaticos_arrays_strings() {
    let mut v = vm();
    assert_eq!(v.chamar("Vm", "objeto", "()I", &[]), Ok(Some(i(42))));
    assert_eq!(v.chamar("Vm", "getk", "()I", &[]), Ok(Some(i(7)))); // <clinit> rodou
    assert_eq!(v.chamar("Vm", "arr", "()I", &[]), Ok(Some(i(14))));
    assert_eq!(v.chamar("Vm", "texto", "()I", &[]), Ok(Some(i(3))));
}

#[test]
fn erros_de_carga() {
    let mut v = vm();
    assert_eq!(v.chamar("Nada", "x", "()V", &[]), Err(VmErro::NaoAchada("Nada".into())));
    assert_eq!(v.chamar("Vm", "nao_existe", "()V", &[]), Err(VmErro::SemMetodo));
}

#[test]
fn gc_libera_objetos() {
    let mut v = vm(); v.limite = 4096;
    for _ in 0..200 { assert_eq!(v.chamar("Vm", "arr", "()I", &[]), Ok(Some(i(14)))); }
    assert!(v.bytes < 4096 + 1024);
}
