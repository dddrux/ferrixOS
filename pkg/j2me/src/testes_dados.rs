//! Patch 7: ByteArray*/Data*Stream. Parte pelas natives direto na VM, parte pelo MIDlet `D` (bytecode com `new`).
use crate::{midlet::Midlet, vm::{Valor, Vm}};

const JAR: &[u8] = include_bytes!("../tests/recursos.jar");
fn vm() -> Vm { Vm::novo(alloc::boxed::Box::new(|_| None)) }
fn novo(vm: &mut Vm, c: &str, d: &str, args: &[Valor]) -> Valor {
    let o = Valor::R(vm.novo_obj(c).unwrap()); let mut a = alloc::vec![o]; a.extend_from_slice(args);
    vm.chamar(c, "<init>", d, &a).unwrap(); o
}
fn ch(vm: &mut Vm, c: &str, n: &str, d: &str, a: &[Valor]) -> Valor { vm.chamar(c, n, d, a).unwrap().unwrap_or(Valor::I(0)) }
fn bytes(vm: &Vm, r: Valor) -> alloc::vec::Vec<u8> { match vm.obj(r.r()).unwrap() { crate::vm::Obj::Bs(v) => v.iter().map(|&b| b as u8).collect(), _ => panic!() } }

#[test]
fn ida_e_volta_de_todos_os_tipos() {
    let mut v = vm(); let (bo, di, do_, bi) = ("java/io/ByteArrayOutputStream", "java/io/DataInputStream", "java/io/DataOutputStream", "java/io/ByteArrayInputStream");
    let b = novo(&mut v, bo, "()V", &[]); let d = novo(&mut v, do_, "(Ljava/io/OutputStream;)V", &[b]);
    ch(&mut v, do_, "writeByte", "(I)V", &[d, Valor::I(-3)]); ch(&mut v, do_, "writeBoolean", "(Z)V", &[d, Valor::I(1)]);
    ch(&mut v, do_, "writeShort", "(I)V", &[d, Valor::I(-2)]); ch(&mut v, do_, "writeChar", "(I)V", &[d, Valor::I(0x5A)]);
    ch(&mut v, do_, "writeInt", "(I)V", &[d, Valor::I(-123456)]); ch(&mut v, do_, "writeLong", "(J)V", &[d, Valor::L(0x1122334455667788)]);
    let s = Valor::R(v.nova_str("a\u{e9}\u{2603}\0")); ch(&mut v, do_, "writeUTF", "(Ljava/lang/String;)V", &[d, s]);
    assert_eq!(ch(&mut v, bo, "size", "()I", &[b]), Valor::I(1 + 1 + 2 + 2 + 4 + 8 + 2 + (1 + 2 + 3 + 2)));
    let arr = ch(&mut v, bo, "toByteArray", "()[B", &[b]);
    assert_eq!(&bytes(&v, arr)[..4], &[0xFD, 1, 0xFF, 0xFE]); // big-endian
    let i = novo(&mut v, bi, "([B)V", &[arr]); let r = novo(&mut v, di, "(Ljava/io/InputStream;)V", &[i]);
    let rd = |v: &mut Vm, n: &str, d: &str| ch(v, di, n, d, &[r]);
    assert_eq!(rd(&mut v, "readByte", "()B"), Valor::I(-3)); assert_eq!(rd(&mut v, "readBoolean", "()Z"), Valor::I(1));
    assert_eq!(rd(&mut v, "readShort", "()S"), Valor::I(-2)); assert_eq!(rd(&mut v, "readChar", "()C"), Valor::I(0x5A));
    assert_eq!(rd(&mut v, "readInt", "()I"), Valor::I(-123456)); assert_eq!(rd(&mut v, "readLong", "()J"), Valor::L(0x1122334455667788));
    let u = rd(&mut v, "readUTF", "()Ljava/lang/String;");
    assert_eq!(crate::nativos::txt(&v, u).unwrap(), "a\u{e9}\u{2603}\0".encode_utf16().collect::<alloc::vec::Vec<_>>());
    assert_eq!(ch(&mut v, "java/io/InputStream", "available", "()I", &[r]), Valor::I(0));
    assert!(v.chamar(di, "readInt", "()I", &[r]).is_err(), "fim do fluxo deve lancar EOFException");
}

#[test]
fn read_fully_skip_e_reset() {
    let mut v = vm(); let (bo, di, bi) = ("java/io/ByteArrayOutputStream", "java/io/DataInputStream", "java/io/ByteArrayInputStream");
    let b = novo(&mut v, bo, "(I)V", &[Valor::I(16)]);
    let a = Valor::R(v.alloc(crate::vm::Obj::Bs(alloc::vec![1, 2, 3, 4, 5, 6])));
    ch(&mut v, "java/io/OutputStream", "write", "([BII)V", &[b, a, Valor::I(1), Valor::I(4)]); ch(&mut v, "java/io/OutputStream", "write", "(I)V", &[b, Valor::I(0x1FF)]);
    let t = ch(&mut v, bo, "toByteArray", "()[B", &[b]); assert_eq!(bytes(&v, t), [2, 3, 4, 5, 0xFF]);
    ch(&mut v, bo, "reset", "()V", &[b]); assert_eq!(ch(&mut v, bo, "size", "()I", &[b]), Valor::I(0));
    let i = novo(&mut v, bi, "([BII)V", &[a, Valor::I(2), Valor::I(4)]); let r = novo(&mut v, di, "(Ljava/io/InputStream;)V", &[i]);
    assert_eq!(ch(&mut v, di, "skipBytes", "(I)I", &[r, Valor::I(1)]), Valor::I(1));
    let dest = Valor::R(v.alloc(crate::vm::Obj::Bs(alloc::vec![0; 5])));
    ch(&mut v, di, "readFully", "([BII)V", &[r, dest, Valor::I(1), Valor::I(3)]);
    assert_eq!(bytes(&v, dest), [0, 4, 5, 6, 0]);
    assert!(v.chamar(di, "readFully", "([B)V", &[r, dest]).is_err()); // so resta 0 bytes
    assert_eq!(ch(&mut v, "java/io/InputStream", "read", "()I", &[r]), Valor::I(-1)); // read() herdado: fim -> -1
}

#[test]
fn midlet_com_new_e_data_streams() {
    let mut m = Midlet::abrir(JAR.to_vec(), None, 1).unwrap(); m.iniciar().unwrap();
    let g = |m: &mut Midlet, n: &str| m.vm.chamar("D", n, "()I", &[]).unwrap().unwrap().i();
    assert_eq!((g(&mut m, "i"), g(&mut m, "u"), g(&mut m, "s"), g(&mut m, "z")), (0x01020304, 3, -2, 1));
}
