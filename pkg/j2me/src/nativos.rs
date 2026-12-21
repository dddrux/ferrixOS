//! Metodos nativos das classes embutidas (java.lang.*, PrintStream). Procurados pelo nome da classe na cadeia de heranca.
use crate::vm::{Nat, Obj, Th, Valor, Vm};
use alloc::{format, string::String, vec, vec::Vec};

type Rs = Result<Option<Valor>, Th>;
const SIOOBE: Th = Th::Throw("java/lang/StringIndexOutOfBoundsException");

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    if let Some(f) = crate::api::procurar(cls, nome, desc) { return Some(f) }
    let f: Nat = match (cls, nome, desc) {
        ("java/lang/Object", "<init>", "()V") | ("java/lang/String", "<init>", "()V") | ("java/lang/StringBuffer", "<init>", "()V") | ("java/lang/Throwable", "<init>", "()V")
        | ("java/lang/StringBuffer", "<init>", "(I)V") | ("java/lang/System", "gc", "()V") => nop,
        ("java/lang/Object", "hashCode", "()I") => hash_obj,
        ("java/lang/Object", "equals", "(Ljava/lang/Object;)Z") => eq_obj,
        ("java/lang/Object", "toString", "()Ljava/lang/String;") => obj_str,
        ("java/lang/String", "length", "()I") | ("java/lang/StringBuffer", "length", "()I") => s_len,
        ("java/lang/String", "charAt", "(I)C") => s_char,
        ("java/lang/String", "equals", "(Ljava/lang/Object;)Z") => s_eq,
        ("java/lang/String", "hashCode", "()I") => s_hash,
        ("java/lang/String", "substring", "(I)Ljava/lang/String;") => s_sub1,
        ("java/lang/String", "substring", "(II)Ljava/lang/String;") => s_sub2,
        ("java/lang/String", "toString", "()Ljava/lang/String;") => ret_this,
        ("java/lang/String", "indexOf", "(I)I") => s_idx,
        ("java/lang/String", "<init>", "([C)V") => s_init_c,
        ("java/lang/String", "<init>", "(Ljava/lang/String;)V") | ("java/lang/StringBuffer", "<init>", "(Ljava/lang/String;)V") => s_init_s,
        ("java/lang/String", "valueOf", "(I)Ljava/lang/String;") | ("java/lang/Integer", "toString", "(I)Ljava/lang/String;") => int_str,
        ("java/lang/StringBuffer", "append", "(Ljava/lang/String;)Ljava/lang/StringBuffer;") | ("java/lang/StringBuffer", "append", "(Ljava/lang/Object;)Ljava/lang/StringBuffer;") => sb_app_s,
        ("java/lang/StringBuffer", "append", "(I)Ljava/lang/StringBuffer;") => sb_app_i,
        ("java/lang/StringBuffer", "append", "(C)Ljava/lang/StringBuffer;") => sb_app_c,
        ("java/lang/StringBuffer", "append", "(J)Ljava/lang/StringBuffer;") => sb_app_l,
        ("java/lang/StringBuffer", "toString", "()Ljava/lang/String;") => sb_str,
        ("java/lang/Integer", "parseInt", "(Ljava/lang/String;)I") => parse_int,
        ("java/lang/Math", "abs", "(I)I") => m_abs,
        ("java/lang/Math", "min", "(II)I") => m_min,
        ("java/lang/Math", "max", "(II)I") => m_max,
        ("java/lang/System", "currentTimeMillis", "()J") => agora,
        ("java/lang/Runtime", "getRuntime", "()Ljava/lang/Runtime;") => rt_get,
        ("java/lang/Runtime", "freeMemory", "()J") => rt_livre,
        ("java/lang/Runtime", "totalMemory", "()J") => rt_total,
        ("java/lang/Runtime", "gc", "()V") => nop,
        ("java/lang/System", "arraycopy", "(Ljava/lang/Object;ILjava/lang/Object;II)V") => arraycopy,
        ("java/io/PrintStream", "println", "()V") => pr_ln0,
        ("java/io/PrintStream", "println", "(Ljava/lang/String;)V") | ("java/io/PrintStream", "println", "(Ljava/lang/Object;)V") => pr_lns,
        ("java/io/PrintStream", "println", "(I)V") => pr_lni,
        ("java/io/PrintStream", "print", "(Ljava/lang/String;)V") => pr_s,
        ("java/io/PrintStream", "print", "(I)V") => pr_i,
        ("java/lang/Throwable", "<init>", "(Ljava/lang/String;)V") => thr_init,
        ("java/lang/Throwable", "getMessage", "()Ljava/lang/String;") => thr_msg,
        ("java/lang/Throwable", "printStackTrace", "()V") => thr_print,
        ("java/lang/Integer", "<init>", "(I)V") => int_init,
        ("java/lang/Integer", "intValue", "()I") | ("java/lang/Integer", "hashCode", "()I") => int_val,
        ("java/lang/Integer", "equals", "(Ljava/lang/Object;)Z") => int_eq,
        ("java/lang/Integer", "toString", "()Ljava/lang/String;") => int_tostr,
        ("java/lang/Integer", "valueOf", "(Ljava/lang/String;)Ljava/lang/Integer;") => int_valueof,
        ("java/util/Vector", "<init>", "()V") | ("java/util/Vector", "<init>", "(I)V") | ("java/util/Hashtable", "<init>", "()V") | ("java/util/Hashtable", "<init>", "(I)V") => col_init,
        ("java/util/Vector", "addElement", "(Ljava/lang/Object;)V") => v_add,
        ("java/util/Vector", "elementAt", "(I)Ljava/lang/Object;") => v_at,
        ("java/util/Vector", "size", "()I") => v_size,
        ("java/util/Vector", "isEmpty", "()Z") => v_vazio,
        ("java/util/Vector", "removeElementAt", "(I)V") => v_rem_at,
        ("java/util/Vector", "insertElementAt", "(Ljava/lang/Object;I)V") => v_ins,
        ("java/util/Vector", "setElementAt", "(Ljava/lang/Object;I)V") => v_set,
        ("java/util/Vector", "removeAllElements", "()V") | ("java/util/Hashtable", "clear", "()V") => col_limpar,
        ("java/util/Vector", "removeElement", "(Ljava/lang/Object;)Z") => v_rem,
        ("java/util/Vector", "indexOf", "(Ljava/lang/Object;)I") => v_idx,
        ("java/util/Vector", "contains", "(Ljava/lang/Object;)Z") => v_cont,
        ("java/util/Vector", "firstElement", "()Ljava/lang/Object;") => v_first,
        ("java/util/Vector", "lastElement", "()Ljava/lang/Object;") => v_last,
        ("java/util/Vector", "elements", "()Ljava/util/Enumeration;") => v_elems,
        ("java/util/Stack", "push", "(Ljava/lang/Object;)Ljava/lang/Object;") => st_push,
        ("java/util/Stack", "pop", "()Ljava/lang/Object;") => st_pop,
        ("java/util/Stack", "peek", "()Ljava/lang/Object;") => st_peek,
        ("java/util/Stack", "empty", "()Z") => v_vazio,
        ("java/util/Enumeration", "hasMoreElements", "()Z") => en_has,
        ("java/util/Enumeration", "nextElement", "()Ljava/lang/Object;") => en_next,
        ("java/util/Hashtable", "put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;") => ht_put,
        ("java/util/Hashtable", "get", "(Ljava/lang/Object;)Ljava/lang/Object;") => ht_get,
        ("java/util/Hashtable", "remove", "(Ljava/lang/Object;)Ljava/lang/Object;") => ht_rem,
        ("java/util/Hashtable", "containsKey", "(Ljava/lang/Object;)Z") => ht_has,
        ("java/util/Hashtable", "size", "()I") => ht_size,
        ("java/util/Hashtable", "isEmpty", "()Z") => ht_vazio,
        ("java/util/Hashtable", "keys", "()Ljava/util/Enumeration;") => ht_keys,
        ("java/util/Hashtable", "elements", "()Ljava/util/Enumeration;") => ht_elems,
        ("java/util/Random", "<init>", "()V") => rnd_init,
        ("java/util/Random", "<init>", "(J)V") | ("java/util/Random", "setSeed", "(J)V") => rnd_seed,
        ("java/util/Random", "nextInt", "()I") => rnd_int,
        ("java/util/Random", "nextInt", "(I)I") => rnd_int_lim,
        ("java/util/Random", "nextLong", "()J") => rnd_long,
        ("java/util/Random", "nextFloat", "()F") => rnd_float,
        ("java/lang/Thread", "<init>", "(Ljava/lang/Runnable;)V") => thr_alvo,
        ("java/lang/Thread", "start", "()V") => thr_start,
        ("java/lang/Thread", "run", "()V") | ("java/lang/Thread", "setPriority", "(I)V") | ("java/lang/Thread", "yield", "()V") => nop,
        ("java/lang/Thread", "sleep", "(J)V") => thr_sleep,
        ("java/lang/Thread", "isAlive", "()Z") => thr_vivo,
        ("javax/microedition/midlet/MIDlet", "notifyDestroyed", "()V") => mid_destruido,
        ("javax/microedition/midlet/MIDlet", "notifyPaused", "()V") => mid_pausado,
        ("javax/microedition/midlet/MIDlet", "resumeRequest", "()V") => mid_retomar,
        ("javax/microedition/midlet/MIDlet", "getAppProperty", "(Ljava/lang/String;)Ljava/lang/String;") => mid_prop,
        ("javax/microedition/midlet/MIDlet", "platformRequest", "(Ljava/lang/String;)Z") => mid_plat,
        _ => return crate::compat::procurar(cls, nome, desc),
    };
    Some(f)
}

pub(crate) fn txt(vm: &Vm, v: Valor) -> Result<Vec<u16>, Th> { match vm.obj(v.r())? { Obj::Str(s) | Obj::Sb(s) => Ok(s.clone()), _ => Err(Th::Fatal("nao e string")) } }
pub(crate) fn texto(vm: &Vm, v: Valor) -> Result<String, Th> {
    if v.r() == 0 { return Ok(String::from("null")) }
    Ok(match vm.obj(v.r())? { Obj::Str(s) | Obj::Sb(s) => String::from_utf16_lossy(s), _ => String::from("obj") })
}
pub(crate) fn nova(vm: &mut Vm, s: &str) -> Rs { let r = vm.nova_str(s); Ok(Some(Valor::R(r))) }
pub(crate) fn anexar(vm: &mut Vm, this: Valor, add: &[u16]) -> Rs {
    match vm.obj_mut(this.r())? { Obj::Sb(s) => s.extend_from_slice(add), _ => return Err(Th::Fatal("nao e StringBuffer")) }
    Ok(Some(this))
}

fn nop(_: &mut Vm, _: &[Valor]) -> Rs { Ok(None) }
fn hash_obj(_: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(a[0].r() as i32))) }
fn eq_obj(_: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I((a[0].r() == a[1].r()) as i32))) }
fn obj_str(vm: &mut Vm, a: &[Valor]) -> Rs { let s = format!("obj@{:x}", a[0].r()); nova(vm, &s) }
fn ret_this(_: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(a[0])) }
fn s_len(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(txt(vm, a[0])?.len() as i32))) }
fn s_char(vm: &mut Vm, a: &[Valor]) -> Rs { let t = txt(vm, a[0])?; t.get(a[1].i() as usize).map(|c| Some(Valor::I(*c as i32))).ok_or(SIOOBE) }
fn s_eq(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Ok(Some(Valor::I(0))) }
    let ok = match vm.obj(a[1].r())? { Obj::Str(o) => *o == txt(vm, a[0])?, _ => false };
    Ok(Some(Valor::I(ok as i32)))
}
fn s_hash(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(txt(vm, a[0])?.iter().fold(0i32, |h, &c| h.wrapping_mul(31).wrapping_add(c as i32))))) }
fn fatia(vm: &mut Vm, t: Vec<u16>, b: i32, e: i32) -> Rs {
    if b < 0 || e < b || e as usize > t.len() { return Err(SIOOBE) }
    let r = vm.alloc(Obj::Str(t[b as usize..e as usize].to_vec())); Ok(Some(Valor::R(r)))
}
fn s_sub1(vm: &mut Vm, a: &[Valor]) -> Rs { let t = txt(vm, a[0])?; let n = t.len() as i32; fatia(vm, t, a[1].i(), n) }
fn s_sub2(vm: &mut Vm, a: &[Valor]) -> Rs { let t = txt(vm, a[0])?; fatia(vm, t, a[1].i(), a[2].i()) }
fn s_idx(vm: &mut Vm, a: &[Valor]) -> Rs { let t = txt(vm, a[0])?; Ok(Some(Valor::I(t.iter().position(|&c| c as i32 == a[1].i()).map_or(-1, |p| p as i32)))) }
fn s_init_c(vm: &mut Vm, a: &[Valor]) -> Rs {
    let c = match vm.obj(a[1].r())? { Obj::Cs(v) => v.clone(), _ => return Err(Th::Fatal("esperava char[]")) };
    *vm.obj_mut(a[0].r())? = Obj::Str(c); Ok(None)
}
fn s_init_s(vm: &mut Vm, a: &[Valor]) -> Rs {
    let t = txt(vm, a[1])?; let o = vm.obj_mut(a[0].r())?;
    let sb = matches!(o, Obj::Sb(_)); *o = if sb { Obj::Sb(t) } else { Obj::Str(t) };
    Ok(None)
}
fn int_str(vm: &mut Vm, a: &[Valor]) -> Rs { let s = format!("{}", a[0].i()); nova(vm, &s) }
fn sb_app_s(vm: &mut Vm, a: &[Valor]) -> Rs { let t: Vec<u16> = texto(vm, a[1])?.encode_utf16().collect(); anexar(vm, a[0], &t) }
fn sb_app_i(vm: &mut Vm, a: &[Valor]) -> Rs { let t: Vec<u16> = format!("{}", a[1].i()).encode_utf16().collect(); anexar(vm, a[0], &t) }
fn sb_app_l(vm: &mut Vm, a: &[Valor]) -> Rs { let t: Vec<u16> = format!("{}", a[1].l()).encode_utf16().collect(); anexar(vm, a[0], &t) }
fn sb_app_c(vm: &mut Vm, a: &[Valor]) -> Rs { anexar(vm, a[0], &[a[1].i() as u16]) }
fn sb_str(vm: &mut Vm, a: &[Valor]) -> Rs { let t = txt(vm, a[0])?; let r = vm.alloc(Obj::Str(t)); Ok(Some(Valor::R(r))) }
fn parse_int(vm: &mut Vm, a: &[Valor]) -> Rs {
    let s = texto(vm, a[0])?;
    s.parse::<i32>().map(|v| Some(Valor::I(v))).map_err(|_| Th::Throw("java/lang/NumberFormatException"))
}
fn m_abs(_: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(a[0].i().wrapping_abs()))) }
fn m_min(_: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(a[0].i().min(a[1].i())))) }
fn rt_get(vm: &mut Vm, _: &[Valor]) -> Rs { let r = vm.novo_obj("java/lang/Runtime").map_err(|_| Th::Fatal("Runtime"))?; Ok(Some(Valor::R(r))) }
fn rt_livre(vm: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::L(vm.limite.saturating_sub(vm.bytes) as i64))) }
fn rt_total(vm: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::L(vm.limite as i64))) }
fn m_max(_: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(a[0].i().max(a[1].i())))) }
fn agora(vm: &mut Vm, _: &[Valor]) -> Rs {
    // Fora de fio (startApp etc.) cada leitura avanca 1 ms, senao uma espera ocupada travaria. Dentro de um fio o relogio so anda pelo host (dt real):
    // antes o +1 por chamada fazia o jogo ver ~22 s por quadro (menu de pause sozinho) e a espera ocupada gastava os 400 mil passos do quadro (lag).
    // Muitas leituras sem o tempo andar = espera ocupada: o fio cede ate o proximo quadro.
    if vm.em_fio { vm.leituras += 1; if vm.leituras > 32 { vm.leituras = 0; vm.dormir(1) } } else { vm.tempo += 1 }
    Ok(Some(Valor::L(if vm.ritmo == 100 { vm.tempo } else { vm.tempo * 100 / vm.ritmo.max(1) }))) // ritmo < 100: o jogo ve o tempo passar mais rapido (quadros por segundo maiores)
} // o host pode atualizar `vm.tempo` com o relogio real
fn arraycopy(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (src, sp, dst, dp, n) = (a[0].r(), a[1].i(), a[2].r(), a[3].i(), a[4].i());
    if sp < 0 || dp < 0 || n < 0 || sp as usize + n as usize > vm.alen(src)? || dp as usize + n as usize > vm.alen(dst)? { return Err(Th::Throw("java/lang/ArrayIndexOutOfBoundsException")) }
    let mut tmp = vec![Valor::I(0); n as usize];
    for k in 0..n { tmp[k as usize] = vm.aload(src, sp + k)?; }
    for k in 0..n { vm.astore(dst, dp + k, tmp[k as usize])?; }
    Ok(None)
}
fn escrever(vm: &mut Vm, s: &str, nl: bool) -> Rs { vm.saida.push_str(s); if nl { vm.saida.push('\n') } Ok(None) }
fn pr_ln0(vm: &mut Vm, _: &[Valor]) -> Rs { escrever(vm, "", true) }
fn pr_lns(vm: &mut Vm, a: &[Valor]) -> Rs { let s = texto(vm, a[1])?; escrever(vm, &s, true) }
fn pr_lni(vm: &mut Vm, a: &[Valor]) -> Rs { escrever(vm, &format!("{}", a[1].i()), true) }
fn pr_s(vm: &mut Vm, a: &[Valor]) -> Rs { let s = texto(vm, a[1])?; escrever(vm, &s, false) }
fn pr_i(vm: &mut Vm, a: &[Valor]) -> Rs { escrever(vm, &format!("{}", a[1].i()), false) }
fn thr_init(vm: &mut Vm, a: &[Valor]) -> Rs { if let Obj::Inst { f, .. } = vm.obj_mut(a[0].r())? { f[0] = a[1] } Ok(None) }
fn thr_msg(vm: &mut Vm, a: &[Valor]) -> Rs { match vm.obj(a[0].r())? { Obj::Inst { f, .. } => Ok(Some(f[0])), _ => Ok(Some(Valor::R(0))) } }
fn thr_print(vm: &mut Vm, a: &[Valor]) -> Rs { let c = vm.cls_de(a[0].r()); let n = vm.classes[c].nome.clone(); escrever(vm, &n, true) }

// ---------- java.lang.Integer ----------
fn novo_int(vm: &mut Vm, x: i32) -> Valor {
    let cls = vm.classe("java/lang/Integer").unwrap_or(0);
    Valor::R(vm.alloc(Obj::Inst { cls, f: vec![Valor::I(x)] }))
}
fn int_de(vm: &Vm, r: u32) -> Option<i32> {
    match vm.obj(r) { Ok(Obj::Inst { cls, f }) if Some(*cls) == vm.classe("java/lang/Integer") => Some(f[0].i()), _ => None }
}
fn int_init(vm: &mut Vm, a: &[Valor]) -> Rs { if let Obj::Inst { f, .. } = vm.obj_mut(a[0].r())? { f[0] = Valor::I(a[1].i()) } Ok(None) }
fn int_val(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(int_de(vm, a[0].r()).ok_or(Th::Fatal("nao e Integer"))?))) }
fn int_eq(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I((int_de(vm, a[1].r()).is_some() && int_de(vm, a[1].r()) == int_de(vm, a[0].r())) as i32))) }
fn int_tostr(vm: &mut Vm, a: &[Valor]) -> Rs { let s = format!("{}", int_de(vm, a[0].r()).ok_or(Th::Fatal("nao e Integer"))?); nova(vm, &s) }
fn int_valueof(vm: &mut Vm, a: &[Valor]) -> Rs {
    let s = texto(vm, a[0])?;
    let x = s.parse::<i32>().map_err(|_| Th::Throw("java/lang/NumberFormatException"))?;
    Ok(Some(novo_int(vm, x)))
}

// ---------- java.util: Vector / Stack / Hashtable / Enumeration (listas lineares; bom para as poucas centenas de itens de um MIDlet) ----------
const NSEE: Th = Th::Throw("java/util/NoSuchElementException");
const AIOOBE: Th = Th::Throw("java/lang/ArrayIndexOutOfBoundsException");

/// Igualdade de chaves/elementos sem chamar bytecode: mesma referencia, mesmo texto ou mesmo Integer.
fn igual(vm: &Vm, a: Valor, b: Valor) -> bool {
    let (x, y) = (a.r(), b.r());
    if x == y { return true }
    if x == 0 || y == 0 { return false }
    match (vm.obj(x), vm.obj(y)) {
        (Ok(Obj::Str(p)), Ok(Obj::Str(q))) => p == q,
        _ => match (int_de(vm, x), int_de(vm, y)) { (Some(p), Some(q)) => p == q, _ => false },
    }
}
fn col(vm: &mut Vm, r: Valor) -> Result<(&mut Vec<Valor>, &mut Vec<Valor>, &mut usize), Th> {
    match vm.obj_mut(r.r())? { Obj::Col { v, k, p, .. } => Ok((v, k, p)), _ => Err(Th::Fatal("nao e colecao")) }
}
fn achar(vm: &Vm, lista: &[Valor], x: Valor) -> Option<usize> { lista.iter().position(|&e| igual(vm, e, x)) }
fn col_init(vm: &mut Vm, a: &[Valor]) -> Rs {
    let cls = vm.cls_de(a[0].r());
    *vm.obj_mut(a[0].r())? = Obj::Col { cls, v: Vec::new(), k: Vec::new(), p: 0 }; Ok(None)
}
fn col_limpar(vm: &mut Vm, a: &[Valor]) -> Rs { let (v, k, _) = col(vm, a[0])?; v.clear(); k.clear(); Ok(None) }
fn idx(n: usize, i: i32) -> Result<usize, Th> { if i < 0 || i as usize >= n { Err(AIOOBE) } else { Ok(i as usize) } }
fn v_add(vm: &mut Vm, a: &[Valor]) -> Rs { col(vm, a[0])?.0.push(a[1]); Ok(None) }
fn v_at(vm: &mut Vm, a: &[Valor]) -> Rs { let v = col(vm, a[0])?.0; let i = idx(v.len(), a[1].i())?; Ok(Some(v[i])) }
fn v_size(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(col(vm, a[0])?.0.len() as i32))) }
fn v_vazio(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(col(vm, a[0])?.0.is_empty() as i32))) }
fn v_rem_at(vm: &mut Vm, a: &[Valor]) -> Rs { let v = col(vm, a[0])?.0; let i = idx(v.len(), a[1].i())?; v.remove(i); Ok(None) }
fn v_ins(vm: &mut Vm, a: &[Valor]) -> Rs {
    let v = col(vm, a[0])?.0; let i = a[2].i();
    if i < 0 || i as usize > v.len() { return Err(AIOOBE) }
    v.insert(i as usize, a[1]); Ok(None)
}
fn v_set(vm: &mut Vm, a: &[Valor]) -> Rs { let v = col(vm, a[0])?.0; let i = idx(v.len(), a[2].i())?; v[i] = a[1]; Ok(None) }
fn v_idx(vm: &mut Vm, a: &[Valor]) -> Rs { let l = col(vm, a[0])?.0.clone(); Ok(Some(Valor::I(achar(vm, &l, a[1]).map_or(-1, |p| p as i32)))) }
fn v_cont(vm: &mut Vm, a: &[Valor]) -> Rs { let l = col(vm, a[0])?.0.clone(); Ok(Some(Valor::I(achar(vm, &l, a[1]).is_some() as i32))) }
fn v_rem(vm: &mut Vm, a: &[Valor]) -> Rs {
    let l = col(vm, a[0])?.0.clone();
    match achar(vm, &l, a[1]) { Some(p) => { col(vm, a[0])?.0.remove(p); Ok(Some(Valor::I(1))) } None => Ok(Some(Valor::I(0))) }
}
fn v_first(vm: &mut Vm, a: &[Valor]) -> Rs { col(vm, a[0])?.0.first().map(|&x| Some(x)).ok_or(NSEE) }
fn v_last(vm: &mut Vm, a: &[Valor]) -> Rs { col(vm, a[0])?.0.last().map(|&x| Some(x)).ok_or(NSEE) }
fn enumerar(vm: &mut Vm, itens: Vec<Valor>) -> Rs {
    let cls = vm.classe("java/util/Enumeration").unwrap_or(0);
    Ok(Some(Valor::R(vm.alloc(Obj::Col { cls, v: itens, k: Vec::new(), p: 0 }))))
}
fn v_elems(vm: &mut Vm, a: &[Valor]) -> Rs { let l = col(vm, a[0])?.0.clone(); enumerar(vm, l) }
fn en_has(vm: &mut Vm, a: &[Valor]) -> Rs { let (v, _, p) = col(vm, a[0])?; Ok(Some(Valor::I((*p < v.len()) as i32))) }
fn en_next(vm: &mut Vm, a: &[Valor]) -> Rs { let (v, _, p) = col(vm, a[0])?; let x = *v.get(*p).ok_or(NSEE)?; *p += 1; Ok(Some(x)) }
fn st_push(vm: &mut Vm, a: &[Valor]) -> Rs { col(vm, a[0])?.0.push(a[1]); Ok(Some(a[1])) }
fn st_pop(vm: &mut Vm, a: &[Valor]) -> Rs { col(vm, a[0])?.0.pop().map(Some).ok_or(Th::Throw("java/util/EmptyStackException")) }
fn st_peek(vm: &mut Vm, a: &[Valor]) -> Rs { col(vm, a[0])?.0.last().map(|&x| Some(x)).ok_or(Th::Throw("java/util/EmptyStackException")) }
fn ht_put(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 || a[2].r() == 0 { return Err(Th::Throw("java/lang/NullPointerException")) }
    let ks = col(vm, a[0])?.1.clone();
    match achar(vm, &ks, a[1]) {
        Some(p) => { let v = col(vm, a[0])?.0; let antigo = v[p]; v[p] = a[2]; Ok(Some(antigo)) }
        None => { let (v, k, _) = col(vm, a[0])?; k.push(a[1]); v.push(a[2]); Ok(Some(Valor::R(0))) }
    }
}
fn ht_get(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(Th::Throw("java/lang/NullPointerException")) }
    let ks = col(vm, a[0])?.1.clone();
    Ok(Some(match achar(vm, &ks, a[1]) { Some(p) => col(vm, a[0])?.0[p], None => Valor::R(0) }))
}
fn ht_rem(vm: &mut Vm, a: &[Valor]) -> Rs {
    let ks = col(vm, a[0])?.1.clone();
    match achar(vm, &ks, a[1]) { Some(p) => { let (v, k, _) = col(vm, a[0])?; k.remove(p); Ok(Some(v.remove(p))) } None => Ok(Some(Valor::R(0))) }
}
fn ht_has(vm: &mut Vm, a: &[Valor]) -> Rs { let ks = col(vm, a[0])?.1.clone(); Ok(Some(Valor::I(achar(vm, &ks, a[1]).is_some() as i32))) }
fn ht_size(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(col(vm, a[0])?.1.len() as i32))) }
fn ht_vazio(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(col(vm, a[0])?.1.is_empty() as i32))) }
fn ht_keys(vm: &mut Vm, a: &[Valor]) -> Rs { let l = col(vm, a[0])?.1.clone(); enumerar(vm, l) }
fn ht_elems(vm: &mut Vm, a: &[Valor]) -> Rs { let l = col(vm, a[0])?.0.clone(); enumerar(vm, l) }

// ---------- java.util.Random (LCG de 48 bits, identico ao do Java: mesma semente => mesma sequencia) ----------
const MASC: i64 = (1 << 48) - 1;
fn rnd_set(vm: &mut Vm, r: Valor, semente: i64) -> Rs {
    let cls = vm.cls_de(r.r());
    *vm.obj_mut(r.r())? = Obj::Col { cls, v: vec![Valor::L((semente ^ 0x5DEECE66D) & MASC)], k: Vec::new(), p: 0 }; Ok(None)
}
fn rnd_init(vm: &mut Vm, a: &[Valor]) -> Rs { let t = vm.tempo.wrapping_mul(181783497276652981); vm.tempo += 1; rnd_set(vm, a[0], t) }
fn rnd_seed(vm: &mut Vm, a: &[Valor]) -> Rs { rnd_set(vm, a[0], a[1].l()) }
fn rnd_next(vm: &mut Vm, r: Valor, bits: u32) -> Result<i32, Th> {
    let v = col(vm, r)?.0;
    let s = match v.first() { Some(Valor::L(s)) => s.wrapping_mul(0x5DEECE66D).wrapping_add(0xB) & MASC, _ => return Err(Th::Fatal("Random sem semente")) };
    v[0] = Valor::L(s); Ok((s >> (48 - bits)) as i32)
}
fn rnd_int(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(rnd_next(vm, a[0], 32)?))) }
/// nextInt(bound) como no Java 2 (potencia de 2: bits altos; senao rejeicao). bound <= 0 -> IllegalArgumentException.
fn rnd_int_lim(vm: &mut Vm, a: &[Valor]) -> Rs {
    let n = a[1].i(); if n <= 0 { return Err(Th::Throw("java/lang/IllegalArgumentException")) }
    if n & (n - 1) == 0 { return Ok(Some(Valor::I(((n as i64 * rnd_next(vm, a[0], 31)? as i64) >> 31) as i32))) }
    loop { let bits = rnd_next(vm, a[0], 31)?; let v = bits % n; if bits.wrapping_sub(v).wrapping_add(n - 1) >= 0 { return Ok(Some(Valor::I(v))) } }
}
fn rnd_long(vm: &mut Vm, a: &[Valor]) -> Rs { let h = rnd_next(vm, a[0], 32)? as i64; let l = rnd_next(vm, a[0], 32)? as i64; Ok(Some(Valor::L((h << 32).wrapping_add(l)))) }
fn rnd_float(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::F(rnd_next(vm, a[0], 24)? as f32 / (1u32 << 24) as f32))) }

// ---------- java.lang.Thread (cooperativo: ver Vm::rodar_fios) / javax.microedition.midlet.MIDlet ----------
fn thr_alvo(vm: &mut Vm, a: &[Valor]) -> Rs { if let Obj::Inst { f, .. } = vm.obj_mut(a[0].r())? { f[0] = a[1] } Ok(None) }
fn thr_start(vm: &mut Vm, a: &[Valor]) -> Rs { vm.lancar_fio(a[0].r())?; Ok(None) }
/// `vm.ritmo` (% do tempo pedido): o host encurta o `sleep` de jogos que se limitam a poucos quadros/s (LBC: 64 ms -> 50 ms = 20 fps).
fn thr_sleep(vm: &mut Vm, a: &[Valor]) -> Rs { let ms = a[0].l(); vm.dormir(if ms > 1 { (ms * vm.ritmo / 100).max(1) } else { ms }); Ok(None) }
fn thr_vivo(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(vm.fio_vivo(a[0].r()) as i32))) }
fn mid_destruido(vm: &mut Vm, _: &[Valor]) -> Rs { vm.destruido = true; Ok(None) }
fn mid_pausado(vm: &mut Vm, _: &[Valor]) -> Rs { vm.pausado = true; Ok(None) }
fn mid_retomar(vm: &mut Vm, _: &[Valor]) -> Rs { vm.pausado = false; Ok(None) }
fn mid_plat(_: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::I(0))) }
fn mid_prop(vm: &mut Vm, a: &[Valor]) -> Rs {
    let k = texto(vm, a[1])?;
    // Jogos da Gameloft fazem getAppProperty(..).trim()/.equals() sem testar null: esperam o .jad da operadora.
    // Sem ele, a NPE abortava a inicializacao pela metade e o menu travava (Little Big City). Para eles, ausente = "".
    let gameloft = vm.props.get("MIDlet-Vendor").map_or(false, |v| v.starts_with("Gameloft"));
    match vm.props.get(&k).cloned() { Some(v) => nova(vm, &v), None if gameloft => nova(vm, ""), None => Ok(Some(Valor::R(0))) }
}
