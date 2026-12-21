//! APIs de java.lang que faltavam (Math, String, StringBuffer, Integer, clone de arrays). Consultado antes de `nativos`.
use crate::mat::{cos, sin, sqrt};
use crate::vm::{Nat, Obj, Th, Valor, Vm};
use alloc::{format, string::String, vec::Vec};

type Rs = Result<Option<Valor>, Th>;
const NPE: Th = Th::Throw("java/lang/NullPointerException");
const M: &str = "java/lang/Math";
const S: &str = "java/lang/String";
const SB: &str = "java/lang/StringBuffer";
const PI: f64 = core::f64::consts::PI;
const LN2: f64 = core::f64::consts::LN_2;

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let f: Nat = match (cls, nome, desc) {
        (M, "floor", "(D)D") => |_, a| d(floor(a[0].d())),
        (M, "ceil", "(D)D") => |_, a| d(-floor(-a[0].d())),
        (M, "round", "(F)I") => |_, a| Ok(Some(Valor::I(floor(a[0].f() as f64 + 0.5) as i32))),
        (M, "round", "(D)J") => |_, a| Ok(Some(Valor::L(floor(a[0].d() + 0.5) as i64))),
        (M, "rint", "(D)D") => |_, a| d(floor(a[0].d() + 0.5)),
        (M, "pow", "(DD)D") => |_, a| d(pow(a[0].d(), a[1].d())),
        (M, "exp", "(D)D") => |_, a| d(exp(a[0].d())),
        (M, "log", "(D)D") => |_, a| d(log(a[0].d())),
        (M, "atan", "(D)D") => |_, a| d(atan(a[0].d())),
        (M, "atan2", "(DD)D") => |_, a| d(atan2(a[0].d(), a[1].d())),
        (M, "asin", "(D)D") => |_, a| d(atan2(a[0].d(), sqrt(1.0 - a[0].d() * a[0].d()))),
        (M, "acos", "(D)D") => |_, a| d(atan2(sqrt(1.0 - a[0].d() * a[0].d()), a[0].d())),
        (M, "max", "(FF)F") => |_, a| Ok(Some(Valor::F(if a[0].f() >= a[1].f() { a[0].f() } else { a[1].f() }))),
        (M, "min", "(FF)F") => |_, a| Ok(Some(Valor::F(if a[0].f() <= a[1].f() { a[0].f() } else { a[1].f() }))),
        (M, "max", "(DD)D") => |_, a| d(if a[0].d() >= a[1].d() { a[0].d() } else { a[1].d() }),
        (M, "min", "(DD)D") => |_, a| d(if a[0].d() <= a[1].d() { a[0].d() } else { a[1].d() }),
        (M, "sqrt", "(F)F") => |_, a| Ok(Some(Valor::F(sqrt(a[0].f() as f64) as f32))),
        (S, "length", "()I") | (SB, "length", "()I") => |vm, a| Ok(Some(Valor::I(buf(vm, a[0])?.len() as i32))),
        (S, "charAt", "(I)C") | (SB, "charAt", "(I)C") => |vm, a| {
            let i = a[1].i(); buf(vm, a[0])?.get(i as usize).filter(|_| i >= 0).map(|c| Some(Valor::I(*c as i32))).ok_or(Th::Throw("java/lang/StringIndexOutOfBoundsException")) },
        (S, "toCharArray", "()[C") => |vm, a| { let t = buf(vm, a[0])?.to_vec(); Ok(Some(Valor::R(vm.alloc(Obj::Cs(t))))) },
        (S, "toUpperCase", "()Ljava/lang/String;") => |vm, a| mapear(vm, a[0], |c| if (c >= 0x61 && c <= 0x7A) || (c >= 0xE0 && c <= 0xFE && c != 0xF7) { c - 32 } else { c }),
        (S, "toLowerCase", "()Ljava/lang/String;") => |vm, a| mapear(vm, a[0], |c| if (c >= 0x41 && c <= 0x5A) || (c >= 0xC0 && c <= 0xDE && c != 0xD7) { c + 32 } else { c }),
        (S, "replace", "(CC)Ljava/lang/String;") => |vm, a| { let (x, y) = (a[1].i() as u16, a[2].i() as u16); mapear(vm, a[0], move |c| if c == x { y } else { c }) },
        (S, "lastIndexOf", "(I)I") => |vm, a| Ok(Some(Valor::I(buf(vm, a[0])?.iter().rposition(|&c| c as i32 == a[1].i()).map_or(-1, |p| p as i32)))),
        (S, "indexOf", "(II)I") => |vm, a| { let t = buf(vm, a[0])?; let s = a[2].i().max(0) as usize; Ok(Some(Valor::I(if s >= t.len() { -1 } else { t[s..].iter().position(|&c| c as i32 == a[1].i()).map_or(-1, |p| (p + s) as i32) }))) },
        (S, "equalsIgnoreCase", "(Ljava/lang/String;)Z") => |vm, a| {
            if a[1].r() == 0 { return Ok(Some(Valor::I(0))) }
            let l = |c: &u16| if *c >= 0x41 && *c <= 0x5A { *c + 32 } else { *c };
            let (x, y) = (buf(vm, a[0])?, buf(vm, a[1])?);
            Ok(Some(Valor::I((x.len() == y.len() && x.iter().map(l).eq(y.iter().map(l))) as i32))) },
        (S, "concat", "(Ljava/lang/String;)Ljava/lang/String;") => |vm, a| { if a[1].r() == 0 { return Err(NPE) } let mut t = buf(vm, a[0])?.to_vec(); t.extend_from_slice(buf(vm, a[1])?); Ok(Some(Valor::R(vm.alloc(Obj::Str(t))))) },
        (S, "intern", "()Ljava/lang/String;") => |_, a| Ok(Some(a[0])),
        (S, "getBytes", "()[B") | (S, "getBytes", "(Ljava/lang/String;)[B") => |vm, a| { let t = String::from_utf16_lossy(buf(vm, a[0])?); let b: Vec<i8> = t.bytes().map(|x| x as i8).collect(); Ok(Some(Valor::R(vm.alloc(Obj::Bs(b))))) },
        (S, "valueOf", "(C)Ljava/lang/String;") => |vm, a| Ok(Some(Valor::R(vm.alloc(Obj::Str(alloc::vec![a[0].i() as u16]))))),
        (S, "valueOf", "(Z)Ljava/lang/String;") => |vm, a| nova(vm, if a[0].i() != 0 { "true" } else { "false" }),
        (S, "valueOf", "(J)Ljava/lang/String;") => |vm, a| nova(vm, &format!("{}", a[0].l())),
        (S, "valueOf", "([C)Ljava/lang/String;") | (S, "copyValueOf", "([C)Ljava/lang/String;") => |vm, a| { let t = match vm.obj(a[0].r())? { Obj::Cs(v) => v.clone(), _ => return Err(NPE) }; Ok(Some(Valor::R(vm.alloc(Obj::Str(t))))) },
        (S, "valueOf", "(Ljava/lang/Object;)Ljava/lang/String;") => |vm, a| { if a[0].r() == 0 { return nova(vm, "null") } let t = buf(vm, a[0]).map(|b| b.to_vec()).unwrap_or_else(|_| "obj".encode_utf16().collect()); Ok(Some(Valor::R(vm.alloc(Obj::Str(t))))) },
        (SB, "reverse", "()Ljava/lang/StringBuffer;") => |vm, a| { if let Obj::Sb(s) = vm.obj_mut(a[0].r())? { s.reverse() } Ok(Some(a[0])) },
        (SB, "setLength", "(I)V") => |vm, a| { if let Obj::Sb(s) = vm.obj_mut(a[0].r())? { s.resize(a[1].i().max(0) as usize, 0) } Ok(None) },
        (SB, "setCharAt", "(IC)V") => |vm, a| { if let Obj::Sb(s) = vm.obj_mut(a[0].r())? { let i = a[1].i(); if i < 0 || i as usize >= s.len() { return Err(Th::Throw("java/lang/StringIndexOutOfBoundsException")) } s[i as usize] = a[2].i() as u16 } Ok(None) },
        (SB, "deleteCharAt", "(I)Ljava/lang/StringBuffer;") => |vm, a| { if let Obj::Sb(s) = vm.obj_mut(a[0].r())? { let i = a[1].i(); if i < 0 || i as usize >= s.len() { return Err(Th::Throw("java/lang/StringIndexOutOfBoundsException")) } s.remove(i as usize); } Ok(Some(a[0])) },
        (SB, "insert", "(ILjava/lang/String;)Ljava/lang/StringBuffer;") => |vm, a| { let t = if a[2].r() == 0 { "null".encode_utf16().collect() } else { buf(vm, a[2])?.to_vec() }; ins(vm, a[0], a[1].i(), &t) },
        (SB, "insert", "(IC)Ljava/lang/StringBuffer;") => |vm, a| ins(vm, a[0], a[1].i(), &[a[2].i() as u16]),
        (SB, "insert", "(II)Ljava/lang/StringBuffer;") => |vm, a| { let t: Vec<u16> = format!("{}", a[2].i()).encode_utf16().collect(); ins(vm, a[0], a[1].i(), &t) },
        (SB, "append", "([C)Ljava/lang/StringBuffer;") => |vm, a| { let t = match vm.obj(a[1].r())? { Obj::Cs(v) => v.clone(), _ => return Err(NPE) }; crate::nativos::anexar(vm, a[0], &t) },
        (SB, "append", "([CII)Ljava/lang/StringBuffer;") => |vm, a| { let t = match vm.obj(a[1].r())? { Obj::Cs(v) => v.get(a[2].i().max(0) as usize..(a[2].i() + a[3].i()).max(0) as usize).ok_or(Th::Throw("java/lang/ArrayIndexOutOfBoundsException"))?.to_vec(), _ => return Err(NPE) }; crate::nativos::anexar(vm, a[0], &t) },
        (SB, "substring", "(I)Ljava/lang/String;") => |vm, a| { let t = buf(vm, a[0])?; let i = a[1].i(); if i < 0 || i as usize > t.len() { return Err(Th::Throw("java/lang/StringIndexOutOfBoundsException")) } let t = t[i as usize..].to_vec(); Ok(Some(Valor::R(vm.alloc(Obj::Str(t))))) },
        (SB, "substring", "(II)Ljava/lang/String;") => |vm, a| { let t = buf(vm, a[0])?; let (i, j) = (a[1].i(), a[2].i()); if i < 0 || j < i || j as usize > t.len() { return Err(Th::Throw("java/lang/StringIndexOutOfBoundsException")) } let t = t[i as usize..j as usize].to_vec(); Ok(Some(Valor::R(vm.alloc(Obj::Str(t))))) },
        ("java/lang/Integer", "toHexString", "(I)Ljava/lang/String;") => |vm, a| nova(vm, &format!("{:x}", a[0].i())),
        ("java/lang/Integer", "toOctalString", "(I)Ljava/lang/String;") => |vm, a| nova(vm, &format!("{:o}", a[0].i())),
        ("java/lang/Integer", "toBinaryString", "(I)Ljava/lang/String;") => |vm, a| nova(vm, &format!("{:b}", a[0].i())),
        ("java/lang/Integer", "parseInt", "(Ljava/lang/String;I)I") => |vm, a| {
            if a[0].r() == 0 { return Err(Th::Throw("java/lang/NumberFormatException")) }
            let t = String::from_utf16_lossy(buf(vm, a[0])?);
            i32::from_str_radix(t.strip_prefix('+').unwrap_or(&t), a[1].i().clamp(2, 36) as u32).map(|v| Some(Valor::I(v))).map_err(|_| Th::Throw("java/lang/NumberFormatException")) },
        ("java/lang/Object", "clone", "()Ljava/lang/Object;") => |vm, a| {
            let o = match vm.obj(a[0].r())? { Obj::Bs(v) => Obj::Bs(v.clone()), Obj::Cs(v) => Obj::Cs(v.clone()), Obj::Ss(v) => Obj::Ss(v.clone()), Obj::Is(v) => Obj::Is(v.clone()), Obj::Ls(v) => Obj::Ls(v.clone()),
                Obj::Fs(v) => Obj::Fs(v.clone()), Obj::Ds(v) => Obj::Ds(v.clone()), Obj::Rs(v) => Obj::Rs(v.clone()), Obj::Inst { cls, f } => Obj::Inst { cls: *cls, f: f.clone() }, _ => return Ok(Some(a[0])) };
            Ok(Some(Valor::R(vm.alloc(o)))) },
        ("java/lang/System", "identityHashCode", "(Ljava/lang/Object;)I") => |_, a| Ok(Some(Valor::I(a[0].r() as i32))),
        ("java/lang/Thread", "currentThread", "()Ljava/lang/Thread;") => |vm, _| { let r = vm.raiz_fio_obj(); Ok(Some(Valor::R(r))) },
        ("java/lang/Thread", "join", "()V") | ("java/lang/Thread", "interrupt", "()V") | ("java/lang/Thread", "setDaemon", "(Z)V") => |_, _| Ok(None),
        ("java/lang/Float", "<init>", "(F)V") => |vm, a| { if let Obj::Inst { f, .. } = vm.obj_mut(a[0].r())? { f[0] = Valor::F(a[1].f()) } Ok(None) },
        ("java/lang/Double", "<init>", "(D)V") => |vm, a| { if let Obj::Inst { f, .. } = vm.obj_mut(a[0].r())? { f[0] = Valor::D(a[1].d()) } Ok(None) },
        ("java/lang/Float", "floatValue", "()F") | ("java/lang/Double", "doubleValue", "()D") => |vm, a| match vm.obj(a[0].r())? { Obj::Inst { f, .. } => Ok(Some(f[0])), _ => Err(NPE) },
        ("java/lang/Float", "intValue", "()I") | ("java/lang/Double", "intValue", "()I") => |vm, a| match vm.obj(a[0].r())? { Obj::Inst { f, .. } => Ok(Some(Valor::I(f[0].d() as i32))), _ => Err(NPE) },
        ("java/lang/Float", "parseFloat", "(Ljava/lang/String;)F") => |vm, a| { let v = pdbl(vm, a[0])?; Ok(Some(Valor::F(v as f32))) },
        ("java/lang/Double", "parseDouble", "(Ljava/lang/String;)D") => |vm, a| { let v = pdbl(vm, a[0])?; d(v) },
        ("java/lang/Float", "toString", "(F)Ljava/lang/String;") => |vm, a| nova(vm, &fmt(a[0].f() as f64)),
        ("java/lang/Double", "toString", "(D)Ljava/lang/String;") => |vm, a| nova(vm, &fmt(a[0].d())),
        ("java/lang/Float", "isNaN", "(F)Z") => |_, a| Ok(Some(Valor::I(a[0].f().is_nan() as i32))),
        ("java/lang/Double", "isNaN", "(D)Z") => |_, a| Ok(Some(Valor::I(a[0].d().is_nan() as i32))),
        ("javax/microedition/lcdui/Screen", "ferrixListener", "()Ljavax/microedition/lcdui/CommandListener;") => |vm, a| match vm.obj(a[0].r())? { Obj::Inst { f, .. } => Ok(Some(f[0])), _ => Err(NPE) },
        ("javax/microedition/lcdui/Display", "setCurrent", "(Ljavax/microedition/lcdui/Alert;Ljavax/microedition/lcdui/Displayable;)V") => |vm, a| {
            let al = a[1].r(); if al == 0 { return Err(NPE) }
            let c = vm.cls_de(al);
            if let Some(s) = vm.slot_pub(c, "next", "Ljavax/microedition/lcdui/Displayable;") { if let Obj::Inst { f, .. } = vm.obj_mut(al)? { f[s] = Valor::R(a[2].r()) } }
            vm.atual = al; vm.sujo = true; Ok(None) },
        _ => return None,
    };
    Some(f)
}

fn d(x: f64) -> Rs { Ok(Some(Valor::D(x))) }
fn nova(vm: &mut Vm, s: &str) -> Rs { let r = vm.nova_str(s); Ok(Some(Valor::R(r))) }
fn fmt(x: f64) -> String { let mut t = format!("{}", x); if x.is_finite() && !t.contains('.') && !t.contains('e') { t.push_str(".0") } t }
fn pdbl(vm: &Vm, v: Valor) -> Result<f64, Th> {
    if v.r() == 0 { return Err(NPE) }
    String::from_utf16_lossy(buf(vm, v)?).trim().parse::<f64>().map_err(|_| Th::Throw("java/lang/NumberFormatException"))
}
fn buf(vm: &Vm, v: Valor) -> Result<&[u16], Th> { match vm.obj(v.r())? { Obj::Str(s) | Obj::Sb(s) => Ok(s), _ => Err(Th::Fatal("nao e string")) } }
fn mapear(vm: &mut Vm, v: Valor, f: impl Fn(u16) -> u16) -> Rs { let t: Vec<u16> = buf(vm, v)?.iter().map(|&c| f(c)).collect(); Ok(Some(Valor::R(vm.alloc(Obj::Str(t))))) }
fn ins(vm: &mut Vm, this: Valor, i: i32, t: &[u16]) -> Rs {
    if let Obj::Sb(s) = vm.obj_mut(this.r())? { if i < 0 || i as usize > s.len() { return Err(Th::Throw("java/lang/StringIndexOutOfBoundsException")) } let tail = s.split_off(i as usize); s.extend_from_slice(t); s.extend_from_slice(&tail); }
    Ok(Some(this))
}

fn floor(x: f64) -> f64 {
    if !x.is_finite() || fabs(x) >= 4.5e15 { return x }
    let t = x as i64 as f64; if t > x { t - 1.0 } else { t }
}
fn exp(x: f64) -> f64 {
    if x.is_nan() { return x } if x > 709.78 { return f64::INFINITY } if x < -745.0 { return 0.0 }
    let k = floor(x / LN2 + 0.5); let r = x - k * LN2;
    let (mut t, mut s) = (1.0, 1.0); for n in 1..20 { t *= r / n as f64; s += t }
    let mut p = 1.0f64; let mut e = k as i32; let b = if e < 0 { e = -e; 0.5 } else { 2.0 }; let mut bb = b; while e > 0 { if e & 1 == 1 { p *= bb } bb *= bb; e >>= 1 }
    s * p
}
fn log(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 { return f64::NAN } if x == 0.0 { return f64::NEG_INFINITY } if x.is_infinite() { return x }
    let bits = x.to_bits(); let mut e = ((bits >> 52) & 0x7FF) as i32 - 1023; let mut m = f64::from_bits((bits & 0xFFFFFFFFFFFFF) | 0x3FF0000000000000);
    if e == -1023 { return log(x * 4503599627370496.0) - 52.0 * LN2 }
    if m > 1.4142135623730951 { m *= 0.5; e += 1 }
    let s = (m - 1.0) / (m + 1.0); let s2 = s * s; let (mut t, mut sum) = (s, 0.0);
    for n in 0..30 { sum += t / (2 * n + 1) as f64; t *= s2 }
    2.0 * sum + e as f64 * LN2
}
fn atan(x: f64) -> f64 {
    if x.is_nan() { return x } if x < 0.0 { return -atan(-x) } if x > 1.0 { return PI / 2.0 - atan(1.0 / x) }
    let y = x / (1.0 + sqrt(1.0 + x * x)); let y = y / (1.0 + sqrt(1.0 + y * y)); // x = 4*atan(y') com y' pequeno
    let y2 = y * y; let (mut t, mut s) = (y, 0.0);
    for n in 0..20 { s += t / (2 * n + 1) as f64 * if n % 2 == 0 { 1.0 } else { -1.0 }; t *= y2 }
    4.0 * s
}
fn atan2(y: f64, x: f64) -> f64 {
    if y.is_nan() || x.is_nan() { return f64::NAN }
    if x > 0.0 { atan(y / x) } else if x < 0.0 { if y >= 0.0 { atan(y / x) + PI } else { atan(y / x) - PI } } else if y > 0.0 { PI / 2.0 } else if y < 0.0 { -PI / 2.0 } else { 0.0 }
}
fn pow(x: f64, y: f64) -> f64 {
    if y == 0.0 { return 1.0 } if x.is_nan() || y.is_nan() { return f64::NAN }
    if y == floor(y) && fabs(y) < 1024.0 { let mut n = fabs(y) as u32; let (mut b, mut r) = (x, 1.0); while n > 0 { if n & 1 == 1 { r *= b } b *= b; n >>= 1 } return if y < 0.0 { 1.0 / r } else { r } }
    if x < 0.0 { return f64::NAN } if x == 0.0 { return if y > 0.0 { 0.0 } else { f64::INFINITY } }
    exp(y * log(x))
}
#[allow(dead_code)] fn _u() { let _ = (sin(0.0), cos(0.0)); }

#[inline] fn fabs(x: f64) -> f64 { f64::from_bits(x.to_bits() & !(1u64 << 63)) }
