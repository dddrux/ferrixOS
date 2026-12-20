//! Testes dos nativos de java.util / Integer, chamando-os pela mesma rota do interpretador (`Vm::chamar`).
use crate::vm::{Obj, Valor, Vm, VmErro};
use alloc::{boxed::Box, vec};

fn vm() -> Vm { Vm::novo(Box::new(|_: &str| None)) }
fn i(x: i32) -> Valor { Valor::I(x) }
fn novo(v: &mut Vm, cls: &str, init: &str, args: &[Valor]) -> Valor {
    let c = v.classe(cls).unwrap();
    let f = v.classes[c].padrao.clone(); // como faz o opcode `new`
    let r = Valor::R(v.alloc(Obj::Inst { cls: c, f }));
    let mut a = vec![r]; a.extend_from_slice(args);
    assert_eq!(v.chamar(cls, "<init>", init, &a), Ok(None)); r
}
fn texto(v: &mut Vm, s: &str) -> Valor { Valor::R(v.nova_str(s)) }
fn inteiro(v: &mut Vm, x: i32) -> Valor { novo(v, "java/lang/Integer", "(I)V", &[i(x)]) }
const O: &str = "Ljava/lang/Object;";

#[test]
fn vector_basico() {
    let mut v = vm();
    let vec = novo(&mut v, "java/util/Vector", "()V", &[]);
    let (a, b, c) = (texto(&mut v, "a"), texto(&mut v, "b"), texto(&mut v, "c"));
    for x in [a, b, c] { v.chamar("java/util/Vector", "addElement", &format!("({})V", O), &[vec, x]).unwrap(); }
    assert_eq!(v.chamar("java/util/Vector", "size", "()I", &[vec]), Ok(Some(i(3))));
    assert_eq!(v.chamar("java/util/Vector", "elementAt", &format!("(I){}", O), &[vec, i(1)]), Ok(Some(b)));
    let outro_b = texto(&mut v, "b"); // outra referencia, mesmo texto
    assert_eq!(v.chamar("java/util/Vector", "indexOf", &format!("({})I", O), &[vec, outro_b]), Ok(Some(i(1))));
    assert_eq!(v.chamar("java/util/Vector", "removeElement", &format!("({})Z", O), &[vec, outro_b]), Ok(Some(i(1))));
    v.chamar("java/util/Vector", "insertElementAt", &format!("({}I)V", O), &[vec, c, i(0)]).unwrap();
    assert_eq!(v.chamar("java/util/Vector", "firstElement", &format!("(){}", O), &[vec]), Ok(Some(c)));
    assert_eq!(v.chamar("java/util/Vector", "elementAt", &format!("(I){}", O), &[vec, i(9)]), Err(VmErro::Excecao("java/lang/ArrayIndexOutOfBoundsException".into())));
    v.chamar("java/util/Vector", "removeAllElements", "()V", &[vec]).unwrap();
    assert_eq!(v.chamar("java/util/Vector", "isEmpty", "()Z", &[vec]), Ok(Some(i(1))));
    assert_eq!(v.chamar("java/util/Vector", "lastElement", &format!("(){}", O), &[vec]), Err(VmErro::Excecao("java/util/NoSuchElementException".into())));
}

#[test]
fn enumeration_e_stack() {
    let mut v = vm();
    let st = novo(&mut v, "java/util/Stack", "()V", &[]); // <init> herdado de Vector
    let (x, y) = (inteiro(&mut v, 10), inteiro(&mut v, 20));
    v.chamar("java/util/Stack", "push", &format!("({}){}", O, O), &[st, x]).unwrap();
    v.chamar("java/util/Stack", "push", &format!("({}){}", O, O), &[st, y]).unwrap();
    let e = v.chamar("java/util/Stack", "elements", "()Ljava/util/Enumeration;", &[st]).unwrap().unwrap();
    assert_eq!(v.chamar("java/util/Enumeration", "nextElement", &format!("(){}", O), &[e]), Ok(Some(x)));
    assert_eq!(v.chamar("java/util/Enumeration", "hasMoreElements", "()Z", &[e]), Ok(Some(i(1))));
    v.chamar("java/util/Enumeration", "nextElement", &format!("(){}", O), &[e]).unwrap();
    assert_eq!(v.chamar("java/util/Enumeration", "hasMoreElements", "()Z", &[e]), Ok(Some(i(0))));
    assert_eq!(v.chamar("java/util/Stack", "peek", &format!("(){}", O), &[st]), Ok(Some(y)));
    assert_eq!(v.chamar("java/util/Stack", "pop", &format!("(){}", O), &[st]), Ok(Some(y)));
    assert_eq!(v.chamar("java/util/Stack", "pop", &format!("(){}", O), &[st]), Ok(Some(x)));
    assert_eq!(v.chamar("java/util/Stack", "empty", "()Z", &[st]), Ok(Some(i(1))));
    assert_eq!(v.chamar("java/util/Stack", "pop", &format!("(){}", O), &[st]), Err(VmErro::Excecao("java/util/EmptyStackException".into())));
}

#[test]
fn hashtable() {
    let mut v = vm();
    let h = novo(&mut v, "java/util/Hashtable", "()V", &[]);
    let (k1, v1, v2) = (texto(&mut v, "chave"), inteiro(&mut v, 1), inteiro(&mut v, 2));
    let put = format!("({}{}){}", O, O, O);
    assert_eq!(v.chamar("java/util/Hashtable", "put", &put, &[h, k1, v1]), Ok(Some(Valor::R(0))));
    let k1b = texto(&mut v, "chave");
    assert_eq!(v.chamar("java/util/Hashtable", "put", &put, &[h, k1b, v2]), Ok(Some(v1))); // devolve o valor antigo
    assert_eq!(v.chamar("java/util/Hashtable", "get", &format!("({}){}", O, O), &[h, k1]), Ok(Some(v2)));
    let k2 = inteiro(&mut v, 7); let k2b = inteiro(&mut v, 7); // Integer compara por valor
    v.chamar("java/util/Hashtable", "put", &put, &[h, k2, v1]).unwrap();
    assert_eq!(v.chamar("java/util/Hashtable", "containsKey", &format!("({})Z", O), &[h, k2b]), Ok(Some(i(1))));
    assert_eq!(v.chamar("java/util/Hashtable", "size", "()I", &[h]), Ok(Some(i(2))));
    assert_eq!(v.chamar("java/util/Hashtable", "remove", &format!("({}){}", O, O), &[h, k2b]), Ok(Some(v1)));
    assert_eq!(v.chamar("java/util/Hashtable", "get", &format!("({}){}", O, O), &[h, k2b]), Ok(Some(Valor::R(0))));
    assert_eq!(v.chamar("java/util/Hashtable", "put", &put, &[h, Valor::R(0), v1]), Err(VmErro::Excecao("java/lang/NullPointerException".into())));
    let ks = v.chamar("java/util/Hashtable", "keys", "()Ljava/util/Enumeration;", &[h]).unwrap().unwrap();
    assert_eq!(v.chamar("java/util/Enumeration", "nextElement", &format!("(){}", O), &[ks]), Ok(Some(k1)));
}

#[test]
fn integer_e_random() {
    let mut v = vm();
    let n = inteiro(&mut v, -5);
    assert_eq!(v.chamar("java/lang/Integer", "intValue", "()I", &[n]), Ok(Some(i(-5))));
    let t123 = texto(&mut v, "123");
    let s = v.chamar("java/lang/Integer", "valueOf", "(Ljava/lang/String;)Ljava/lang/Integer;", &[t123]).unwrap().unwrap();
    assert_eq!(v.chamar("java/lang/Integer", "intValue", "()I", &[s]), Ok(Some(i(123))));
    let tx = texto(&mut v, "x1");
    assert_eq!(v.chamar("java/lang/Integer", "valueOf", "(Ljava/lang/String;)Ljava/lang/Integer;", &[tx]), Err(VmErro::Excecao("java/lang/NumberFormatException".into())));
    // valores de referencia do java.util.Random do JDK (semente 42)
    let r = novo(&mut v, "java/util/Random", "(J)V", &[Valor::L(42)]);
    assert_eq!(v.chamar("java/util/Random", "nextInt", "()I", &[r]), Ok(Some(i(-1170105035))));
    assert_eq!(v.chamar("java/util/Random", "nextInt", "()I", &[r]), Ok(Some(i(234785527))));
    let r0 = novo(&mut v, "java/util/Random", "(J)V", &[Valor::L(0)]);
    assert_eq!(v.chamar("java/util/Random", "nextInt", "()I", &[r0]), Ok(Some(i(-1155484576))));
}

