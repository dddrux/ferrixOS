//! APIs pequenas de java.lang que jogos reais chamam e que faltavam: `System.getProperty`, `String.trim/startsWith/endsWith/indexOf(String)`,
//! `StringBuffer.delete/append(double|float)`, `Object.wait/notify` (threads cooperativas) e `System.exit`.
use crate::nativos::{anexar, nova, texto, txt};
use crate::vm::{Nat, Obj, Th, Valor, Vm};
use alloc::{format, string::String, vec::Vec};

type Rs = Result<Option<Valor>, Th>;
const NPE: Th = Th::Throw("java/lang/NullPointerException");
const SIOOBE: Th = Th::Throw("java/lang/StringIndexOutOfBoundsException");

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let f: Nat = match (cls, nome, desc) {
        ("java/lang/System", "getProperty", "(Ljava/lang/String;)Ljava/lang/String;") => sys_prop,
        ("java/lang/System", "exit", "(I)V") => sair,
        ("java/lang/String", "<init>", "([B)V") | ("java/lang/String", "<init>", "([BLjava/lang/String;)V") => s_init_b,
        ("java/lang/String", "<init>", "([BII)V") | ("java/lang/String", "<init>", "([BIILjava/lang/String;)V") => s_init_b3,
        ("java/lang/String", "compareTo", "(Ljava/lang/String;)I") => s_cmp,
        ("java/lang/StringBuffer", "append", "(Z)Ljava/lang/StringBuffer;") => sb_app_z,
        ("java/lang/Integer", "byteValue", "()B") => int_byte,
        ("java/lang/Integer", "shortValue", "()S") => int_short,
        ("java/lang/String", "trim", "()Ljava/lang/String;") => s_trim,
        ("java/lang/String", "indexOf", "(Ljava/lang/String;)I") => s_idx_s,
        ("java/lang/String", "startsWith", "(Ljava/lang/String;)Z") => s_starts,
        ("java/lang/String", "endsWith", "(Ljava/lang/String;)Z") => s_ends,
        ("java/lang/StringBuffer", "delete", "(II)Ljava/lang/StringBuffer;") => sb_delete,
        ("java/lang/StringBuffer", "append", "(D)Ljava/lang/StringBuffer;") => sb_app_d,
        ("java/lang/StringBuffer", "append", "(F)Ljava/lang/StringBuffer;") => sb_app_f,
        ("java/lang/Object", "wait", "()V") => espera0,
        ("java/lang/Object", "wait", "(J)V") => espera,
        ("java/lang/Object", "notify", "()V") | ("java/lang/Object", "notifyAll", "()V") => nada,
        _ => return crate::mat::procurar(cls, nome, desc),
    };
    Some(f)
}

fn nada(_: &mut Vm, _: &[Valor]) -> Rs { Ok(None) }
fn sair(vm: &mut Vm, _: &[Valor]) -> Rs { vm.destruido = true; Ok(None) }

/// `System.getProperty` (CLDC 1.1 / MIDP 2.0). Atributos do JAD/manifest com o mesmo nome têm prioridade; desconhecida = null.
fn sys_prop(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[0].r() == 0 { return Err(NPE) }
    let k = texto(vm, a[0])?;
    if let Some(v) = vm.props.get(&k).cloned() { return nova(vm, &v) }
    let v = match k.as_str() {
        "microedition.platform" => "Ferrix",
        "microedition.encoding" => "ISO-8859-1",
        "microedition.configuration" => "CLDC-1.1",
        "microedition.profiles" => "MIDP-2.0",
        "microedition.locale" => "pt-BR",
        "microedition.hostname" => "ferrix",
        _ => return Ok(Some(Valor::R(0))),
    };
    nova(vm, v)
}

fn s_idx_s(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(NPE) }
    let (t, n) = (txt(vm, a[0])?, txt(vm, a[1])?);
    let p = if n.is_empty() { Some(0) } else { t.windows(n.len()).position(|w| w == &n[..]) };
    Ok(Some(Valor::I(p.map_or(-1, |p| p as i32))))
}
fn s_trim(vm: &mut Vm, a: &[Valor]) -> Rs {
    let t = txt(vm, a[0])?;
    let (mut i, mut j) = (0, t.len());
    while i < j && t[i] <= 0x20 { i += 1 }
    while j > i && t[j - 1] <= 0x20 { j -= 1 }
    let r = vm.alloc(Obj::Str(t[i..j].to_vec())); Ok(Some(Valor::R(r)))
}
fn s_starts(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(NPE) }
    let (t, n) = (txt(vm, a[0])?, txt(vm, a[1])?); Ok(Some(Valor::I(t.starts_with(&n[..]) as i32)))
}
fn s_ends(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(NPE) }
    let (t, n) = (txt(vm, a[0])?, txt(vm, a[1])?); Ok(Some(Valor::I(t.ends_with(&n[..]) as i32)))
}

fn sb_delete(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (ini, fim) = (a[1].i(), a[2].i());
    match vm.obj_mut(a[0].r())? {
        Obj::Sb(s) => {
            let fim = fim.min(s.len() as i32);
            if ini < 0 || ini > fim { return Err(SIOOBE) }
            s.drain(ini as usize..fim as usize);
        }
        _ => return Err(Th::Fatal("nao e StringBuffer")),
    }
    Ok(Some(a[0]))
}
/// Formato Java de double/float: sempre com parte fracionária ("1.0").
fn fmt_real(x: f64) -> String {
    let mut t = format!("{}", x);
    if x.is_finite() && !t.contains('.') && !t.contains('e') { t.push_str(".0") }
    t
}
fn sb_app_d(vm: &mut Vm, a: &[Valor]) -> Rs { let t: Vec<u16> = fmt_real(a[1].d()).encode_utf16().collect(); anexar(vm, a[0], &t) }
fn sb_app_f(vm: &mut Vm, a: &[Valor]) -> Rs { let t: Vec<u16> = fmt_real(a[1].f() as f64).encode_utf16().collect(); anexar(vm, a[0], &t) }

/// Threads cooperativas: `wait` vira um `sleep` curto (despertar espúrio é válido em Java; quem espera uma condição reavalia em laço).
fn espera(vm: &mut Vm, a: &[Valor]) -> Rs { let ms = a[1].l(); vm.dormir(if ms <= 0 { 10 } else { ms.min(1000) }); Ok(None) }
fn espera0(vm: &mut Vm, _: &[Valor]) -> Rs { vm.dormir(10); Ok(None) }

// ---- String(byte[]) / compareTo / append(boolean) / Integer.byteValue (usados por jogos Gameloft etc.) ----
fn decodificar(b: &[i8]) -> Vec<u16> {
    let u: Vec<u8> = b.iter().map(|&x| x as u8).collect();
    match core::str::from_utf8(&u) { Ok(t) => t.encode_utf16().collect(), Err(_) => u.iter().map(|&c| c as u16).collect() } // senao ISO-8859-1
}
fn s_init_b(vm: &mut Vm, a: &[Valor]) -> Rs {
    let c = match vm.obj(a[1].r())? { Obj::Bs(v) => decodificar(v), _ => return Err(NPE) };
    *vm.obj_mut(a[0].r())? = Obj::Str(c); Ok(None)
}
fn s_init_b3(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (off, n) = (a[2].i(), a[3].i());
    let c = match vm.obj(a[1].r())? { Obj::Bs(v) => { if off < 0 || n < 0 || (off as usize + n as usize) > v.len() { return Err(Th::Throw("java/lang/ArrayIndexOutOfBoundsException")) } decodificar(&v[off as usize..(off + n) as usize]) } _ => return Err(NPE) };
    *vm.obj_mut(a[0].r())? = Obj::Str(c); Ok(None)
}
fn s_cmp(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(NPE) }
    let (x, y) = (txt(vm, a[0])?, txt(vm, a[1])?);
    for (p, q) in x.iter().zip(y.iter()) { if p != q { return Ok(Some(Valor::I(*p as i32 - *q as i32))) } }
    Ok(Some(Valor::I(x.len() as i32 - y.len() as i32)))
}
fn sb_app_z(vm: &mut Vm, a: &[Valor]) -> Rs { let t: Vec<u16> = (if a[1].i() != 0 { "true" } else { "false" }).encode_utf16().collect(); anexar(vm, a[0], &t) }
fn int_valor(vm: &Vm, r: u32) -> Result<i32, Th> { match vm.obj(r)? { Obj::Inst { f, .. } if !f.is_empty() => Ok(f[0].i()), _ => Err(NPE) } }
fn int_byte(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(int_valor(vm, a[0].r())? as i8 as i32))) }
fn int_short(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(int_valor(vm, a[0].r())? as i16 as i32))) }
