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
