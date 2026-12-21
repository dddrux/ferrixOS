//! Recursos do .jar (`Class.getResourceAsStream`/`InputStream`), `Image` a partir de PNG e RMS (`RecordStore` em memoria; o host grava/le com `exportar`/`importar`).
use crate::{grafico::Img, lcdui, nativos::txt, png, vm::{Nat, Obj, Th, Valor, Vm}, zip::Zip, Erro};
use alloc::{collections::BTreeMap, rc::Rc, string::String, vec, vec::Vec};

type Rs = Result<Option<Valor>, Th>;
const LIM_RMS: usize = 1 << 20; // 1 MiB de registros no total
const LIM_FLUXOS: usize = 32 << 20;
const IM: &str = "javax/microedition/lcdui/Image";
const RS: &str = "javax/microedition/rms/RecordStore";
const E_ABERTO: &str = "javax/microedition/rms/RecordStoreNotOpenException";
const E_ID: &str = "javax/microedition/rms/InvalidRecordIDException";
const E_ACHA: &str = "javax/microedition/rms/RecordStoreNotFoundException";
const E_CHEIO: &str = "javax/microedition/rms/RecordStoreFullException";
const E_RSE: &str = "javax/microedition/rms/RecordStoreException";
const E_IDX: &str = "java/lang/ArrayIndexOutOfBoundsException";

pub struct Loja { pub prox: i32, pub regs: BTreeMap<i32, Vec<u8>> }
/// Estado extra da VM: jar (recursos), fluxos de leitura abertos e lojas RMS.
#[derive(Default)]
pub struct Ext { pub jar: Option<Rc<Vec<u8>>>, pub fluxos: Vec<(Vec<u8>, usize)>, pub lojas: BTreeMap<String, Loja>, pub abertos: Vec<Option<String>>, pub rms_sujo: bool, pub telas: Vec<usize>, pub saidas: Vec<Vec<u8>>, pub(crate) bytes_fluxos: usize, pub(crate) marcas: BTreeMap<usize, usize>, pub som: crate::som::Som }

impl Ext {
    fn total(&self) -> usize { self.lojas.values().map(|l| l.regs.values().map(|r| r.len()).sum::<usize>()).sum() }
    /// Serializa todas as lojas (formato "J2RS", little-endian) para o host gravar em disco.
    pub fn exportar(&self) -> Vec<u8> {
        let mut o = Vec::new(); o.extend_from_slice(b"J2RS"); o.extend_from_slice(&(self.lojas.len() as u32).to_le_bytes());
        for (n, l) in &self.lojas {
            o.extend_from_slice(&(n.len() as u32).to_le_bytes()); o.extend_from_slice(n.as_bytes());
            o.extend_from_slice(&l.prox.to_le_bytes()); o.extend_from_slice(&(l.regs.len() as u32).to_le_bytes());
            for (id, r) in &l.regs { o.extend_from_slice(&id.to_le_bytes()); o.extend_from_slice(&(r.len() as u32).to_le_bytes()); o.extend_from_slice(r) }
        }
        o
    }
    /// Substitui as lojas pelo conteudo de `exportar`. Em erro nada muda.
    pub fn importar(&mut self, d: &[u8]) -> Result<(), Erro> {
        fn fat<'a>(d: &'a [u8], p: &mut usize, n: usize) -> Result<&'a [u8], Erro> { let e = p.checked_add(n).ok_or(Erro::Truncado)?; let r = d.get(*p..e).ok_or(Erro::Truncado)?; *p = e; Ok(r) }
        fn u(d: &[u8], p: &mut usize) -> Result<u32, Erro> { let b = fat(d, p, 4)?; Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }
        if d.get(..4) != Some(&b"J2RS"[..]) { return Err(Erro::Magic) }
        let mut p = 4; let n = u(d, &mut p)?; let (mut m, mut total) = (BTreeMap::new(), 0usize);
        for _ in 0..n {
            let ln = u(d, &mut p)? as usize; let nome = core::str::from_utf8(fat(d, &mut p, ln)?).map_err(|_| Erro::Utf8)?;
            let prox = u(d, &mut p)? as i32; let nr = u(d, &mut p)?; let mut regs = BTreeMap::new();
            for _ in 0..nr {
                let id = u(d, &mut p)? as i32; let l = u(d, &mut p)? as usize; let r = fat(d, &mut p, l)?;
                total += l; if total > LIM_RMS { return Err(Erro::Grande) }
                regs.insert(id, r.to_vec());
            }
            m.insert(String::from(nome), Loja { prox, regs });
        }
        self.lojas = m; Ok(())
    }
}

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let f: Nat = match (cls, nome, desc) {
        ("java/lang/Object", "getClass", "()Ljava/lang/Class;") => get_class,
        ("java/lang/Class", "getResourceAsStream", "(Ljava/lang/String;)Ljava/io/InputStream;") => res_stream,
        ("java/io/InputStream", "read", "()I") => is_read,
        ("java/io/InputStream", "read", "([B)I") => is_read_a,
        ("java/io/InputStream", "read", "([BII)I") => is_read_b,
        ("java/io/InputStream", "available", "()I") => is_avail,
        ("java/io/InputStream", "skip", "(J)J") => is_skip,
        ("java/io/InputStream", "mark", "(I)V") | ("java/io/DataInputStream", "mark", "(I)V") | ("java/io/ByteArrayInputStream", "mark", "(I)V") => is_mark,
        ("java/io/InputStream", "reset", "()V") | ("java/io/DataInputStream", "reset", "()V") | ("java/io/ByteArrayInputStream", "reset", "()V") => is_reset,
        ("java/io/InputStream", "markSupported", "()Z") | ("java/io/DataInputStream", "markSupported", "()Z") | ("java/io/ByteArrayInputStream", "markSupported", "()Z") => is_mark_ok,
        ("java/io/InputStream", "close", "()V") => is_close,
        (IM, "createImage", "(Ljava/lang/String;)Ljavax/microedition/lcdui/Image;") => img_res,
        (IM, "createImage", "([BII)Ljavax/microedition/lcdui/Image;") => img_bytes,
        (RS, "openRecordStore", "(Ljava/lang/String;Z)Ljavax/microedition/rms/RecordStore;") => rs_open,
        (RS, "closeRecordStore", "()V") => rs_close,
        (RS, "deleteRecordStore", "(Ljava/lang/String;)V") => rs_del,
        (RS, "listRecordStores", "()[Ljava/lang/String;") => rs_list,
        (RS, "addRecord", "([BII)I") => rs_add,
        (RS, "getRecord", "(I)[B") => rs_get,
        (RS, "getRecord", "(I[BI)I") => rs_get_b,
        (RS, "setRecord", "(I[BII)V") => rs_set,
        (RS, "deleteRecord", "(I)V") => rs_delrec,
        (RS, "getNumRecords", "()I") => rs_num,
        (RS, "getNextRecordID", "()I") => rs_prox,
        (RS, "getSize", "()I") => rs_tam,
        (RS, "getSizeAvailable", "()I") => rs_livre,
        (RS, "getName", "()Ljava/lang/String;") => rs_nome,
        _ => return crate::dados::procurar(cls, nome, desc),
    };
    Some(f)
}

fn inst(vm: &mut Vm, cls: &str, f: Vec<Valor>) -> Valor { let c = vm.classe(cls).unwrap_or(0); Valor::R(vm.alloc(Obj::Inst { cls: c, f })) }
fn texto(vm: &Vm, v: Valor) -> Result<String, Th> { Ok(String::from_utf16_lossy(&txt(vm, v)?)) }
fn alen(vm: &Vm, r: Valor) -> Result<usize, Th> { match vm.obj(r.r())? { Obj::Bs(v) => Ok(v.len()), _ => Err(Th::Fatal("esperava byte[]")) } }
fn novo_bs(vm: &mut Vm, d: &[u8]) -> Valor { Valor::R(vm.alloc(Obj::Bs(d.iter().map(|&b| b as i8).collect()))) }
/// `arr[off..off+len]` como bytes; `null` so vale com len 0.
fn dados(vm: &Vm, arr: Valor, off: i32, len: i32) -> Result<Vec<u8>, Th> {
    if arr.r() == 0 && len == 0 { return Ok(Vec::new()) }
    match vm.obj(arr.r())? {
        Obj::Bs(v) => { if off < 0 || len < 0 || (off as usize).saturating_add(len as usize) > v.len() { return Err(Th::Throw(E_IDX)) } Ok(v[off as usize..(off + len) as usize].iter().map(|&b| b as u8).collect()) }
        _ => Err(Th::Fatal("esperava byte[]")),
    }
}
fn escrever(vm: &mut Vm, arr: Valor, off: usize, d: &[u8]) -> Result<(), Th> { if let Obj::Bs(v) = vm.obj_mut(arr.r())? { for (k, &b) in d.iter().enumerate() { v[off + k] = b as i8 } } Ok(()) }

// ---------- recursos do jar ----------
fn ler_jar(vm: &Vm, nome: &str) -> Option<Vec<u8>> { let j = vm.ext.jar.as_ref()?; Zip::abrir(j).ok()?.ler(nome.trim_start_matches('/')).ok() }
fn get_class(vm: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(inst(vm, "java/lang/Class", Vec::new()))) }
fn res_stream(vm: &mut Vm, a: &[Valor]) -> Rs {
    let n = texto(vm, a[1])?;
    let Some(d) = ler_jar(vm, &n) else { return Ok(Some(Valor::R(0))) };
    if vm.ext.bytes_fluxos + d.len() > LIM_FLUXOS { return Err(Th::Throw("java/lang/OutOfMemoryError")) }
    vm.ext.bytes_fluxos += d.len(); vm.ext.fluxos.push((d, 0));
    let i = vm.ext.fluxos.len() as i32 - 1;
    Ok(Some(inst(vm, "java/io/InputStream", vec![Valor::I(i)])))
}
fn fl(vm: &Vm, this: Valor) -> Result<usize, Th> { let i = lcdui::campo(vm, this, 0)?.i() as usize; if i < vm.ext.fluxos.len() { Ok(i) } else { Err(Th::Fatal("fluxo invalido")) } }
fn is_read(vm: &mut Vm, a: &[Valor]) -> Rs {
    let i = fl(vm, a[0])?; let (d, p) = &mut vm.ext.fluxos[i];
    if *p >= d.len() { return Ok(Some(Valor::I(-1))) }
    let b = d[*p]; *p += 1; Ok(Some(Valor::I(b as i32)))
}
fn is_read_a(vm: &mut Vm, a: &[Valor]) -> Rs { let l = alen(vm, a[1])? as i32; is_read_b(vm, &[a[0], a[1], Valor::I(0), Valor::I(l)]) }
fn is_read_b(vm: &mut Vm, a: &[Valor]) -> Rs {
    let i = fl(vm, a[0])?; let (off, len) = (a[2].i(), a[3].i()); let tam = alen(vm, a[1])?;
    if off < 0 || len < 0 || (off as usize).saturating_add(len as usize) > tam { return Err(Th::Throw(E_IDX)) }
    if len == 0 { return Ok(Some(Valor::I(0))) }
    let (d, p) = &mut vm.ext.fluxos[i]; let disp = d.len() - *p;
    if disp == 0 { return Ok(Some(Valor::I(-1))) }
    let n = disp.min(len as usize); let pedaco = d[*p..*p + n].to_vec(); *p += n;
    escrever(vm, a[1], off as usize, &pedaco)?; Ok(Some(Valor::I(n as i32)))
}
fn is_avail(vm: &mut Vm, a: &[Valor]) -> Rs { let i = fl(vm, a[0])?; let (d, p) = &vm.ext.fluxos[i]; Ok(Some(Valor::I((d.len() - *p) as i32))) }
fn is_mark(vm: &mut Vm, a: &[Valor]) -> Rs { let i = fl(vm, a[0])?; let p = vm.ext.fluxos[i].1; vm.ext.marcas.insert(i, p); Ok(None) }
fn is_reset(vm: &mut Vm, a: &[Valor]) -> Rs { let i = fl(vm, a[0])?; let m = vm.ext.marcas.get(&i).copied().unwrap_or(0); vm.ext.fluxos[i].1 = m.min(vm.ext.fluxos[i].0.len()); Ok(None) }
fn is_mark_ok(_: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::I(1))) }
fn is_skip(vm: &mut Vm, a: &[Valor]) -> Rs {
    let i = fl(vm, a[0])?; let (d, p) = &mut vm.ext.fluxos[i];
    let n = (a[1].l().max(0) as u64).min((d.len() - *p) as u64) as usize; *p += n; Ok(Some(Valor::L(n as i64)))
}
fn is_close(vm: &mut Vm, a: &[Valor]) -> Rs {
    let i = fl(vm, a[0])?; let (d, p) = &mut vm.ext.fluxos[i]; let n = d.len();
    *d = Vec::new(); *p = 0; vm.ext.bytes_fluxos -= n; Ok(None)
}

// ---------- Image a partir de PNG ----------
fn img_de(vm: &mut Vm, d: &[u8]) -> Result<Valor, Th> {
    let (w, h, px) = png::decodificar(d).map_err(|_| Th::Throw("java/io/IOException"))?;
    lcdui::registrar(vm, Img { w, h, px, mutavel: false }).map(|v| v.unwrap_or(Valor::R(0)))
}
fn img_res(vm: &mut Vm, a: &[Valor]) -> Rs { let n = texto(vm, a[0])?; let d = ler_jar(vm, &n).ok_or(Th::Throw("java/io/IOException"))?; img_de(vm, &d).map(Some) }
fn img_bytes(vm: &mut Vm, a: &[Valor]) -> Rs {
    let d = dados(vm, a[0], a[1].i(), a[2].i())?;
    img_de(vm, &d).map(Some).map_err(|e| if matches!(e, Th::Throw("java/io/IOException")) { Th::Throw("java/lang/IllegalArgumentException") } else { e })
}

// ---------- RMS ----------
fn aberto(vm: &Vm, this: Valor) -> Result<String, Th> {
    let i = lcdui::campo(vm, this, 0)?.i(); if i < 0 { return Err(Th::Throw(E_ABERTO)) }
    vm.ext.abertos.get(i as usize).cloned().flatten().ok_or(Th::Throw(E_ABERTO))
}
fn loja<'a>(vm: &'a mut Vm, n: &str) -> Result<&'a mut Loja, Th> { vm.ext.lojas.get_mut(n).ok_or(Th::Throw(E_ABERTO)) }
fn rs_open(vm: &mut Vm, a: &[Valor]) -> Rs {
    let n = texto(vm, a[0])?; if n.is_empty() || n.chars().count() > 32 { return Err(Th::Throw("java/lang/IllegalArgumentException")) }
    if !vm.ext.lojas.contains_key(&n) {
        if a[1].i() == 0 { return Err(Th::Throw(E_ACHA)) }
        vm.ext.lojas.insert(n.clone(), Loja { prox: 1, regs: BTreeMap::new() }); vm.ext.rms_sujo = true;
    }
    let i = match vm.ext.abertos.iter().position(|x| x.is_none()) { Some(p) => { vm.ext.abertos[p] = Some(n); p } None => { vm.ext.abertos.push(Some(n)); vm.ext.abertos.len() - 1 } };
    Ok(Some(inst(vm, RS, vec![Valor::I(i as i32)])))
}
fn rs_close(vm: &mut Vm, a: &[Valor]) -> Rs {
    aberto(vm, a[0])?; let i = lcdui::campo(vm, a[0], 0)?.i() as usize;
    vm.ext.abertos[i] = None; lcdui::set_campo(vm, a[0], 0, Valor::I(-1))?; Ok(None)
}
fn rs_del(vm: &mut Vm, a: &[Valor]) -> Rs {
    let n = texto(vm, a[0])?;
    if vm.ext.abertos.iter().any(|x| x.as_deref() == Some(n.as_str())) { return Err(Th::Throw(E_RSE)) }
    if vm.ext.lojas.remove(&n).is_none() { return Err(Th::Throw(E_ACHA)) }
    vm.ext.rms_sujo = true; Ok(None)
}
fn rs_list(vm: &mut Vm, _: &[Valor]) -> Rs {
    let nomes: Vec<String> = vm.ext.lojas.keys().cloned().collect();
    if nomes.is_empty() { return Ok(Some(Valor::R(0))) }
    let rs: Vec<u32> = nomes.iter().map(|n| vm.nova_str(n)).collect();
    Ok(Some(Valor::R(vm.alloc(Obj::Rs(rs)))))
}
fn rs_add(vm: &mut Vm, a: &[Valor]) -> Rs {
    let n = aberto(vm, a[0])?; let d = dados(vm, a[1], a[2].i(), a[3].i())?;
    if vm.ext.total() + d.len() > LIM_RMS { return Err(Th::Throw(E_CHEIO)) }
    let l = loja(vm, &n)?; let id = l.prox; l.prox += 1; l.regs.insert(id, d); vm.ext.rms_sujo = true; Ok(Some(Valor::I(id)))
}
fn rec(vm: &mut Vm, this: Valor, id: i32) -> Result<Vec<u8>, Th> { let n = aberto(vm, this)?; loja(vm, &n)?.regs.get(&id).cloned().ok_or(Th::Throw(E_ID)) }
fn rs_get(vm: &mut Vm, a: &[Valor]) -> Rs { let d = rec(vm, a[0], a[1].i())?; Ok(Some(novo_bs(vm, &d))) }
fn rs_get_b(vm: &mut Vm, a: &[Valor]) -> Rs {
    let d = rec(vm, a[0], a[1].i())?; let (tam, off) = (alen(vm, a[2])?, a[3].i());
    if off < 0 || (off as usize).saturating_add(d.len()) > tam { return Err(Th::Throw(E_IDX)) }
    escrever(vm, a[2], off as usize, &d)?; Ok(Some(Valor::I(d.len() as i32)))
}
fn rs_set(vm: &mut Vm, a: &[Valor]) -> Rs {
    let antigo = rec(vm, a[0], a[1].i())?.len(); let d = dados(vm, a[2], a[3].i(), a[4].i())?;
    if vm.ext.total() - antigo + d.len() > LIM_RMS { return Err(Th::Throw(E_CHEIO)) }
    let n = aberto(vm, a[0])?; loja(vm, &n)?.regs.insert(a[1].i(), d); vm.ext.rms_sujo = true; Ok(None)
}
fn rs_delrec(vm: &mut Vm, a: &[Valor]) -> Rs {
    let n = aberto(vm, a[0])?; if loja(vm, &n)?.regs.remove(&a[1].i()).is_none() { return Err(Th::Throw(E_ID)) }
    vm.ext.rms_sujo = true; Ok(None)
}
fn rs_num(vm: &mut Vm, a: &[Valor]) -> Rs { let n = aberto(vm, a[0])?; Ok(Some(Valor::I(loja(vm, &n)?.regs.len() as i32))) }
fn rs_prox(vm: &mut Vm, a: &[Valor]) -> Rs { let n = aberto(vm, a[0])?; Ok(Some(Valor::I(loja(vm, &n)?.prox))) }
fn rs_tam(vm: &mut Vm, a: &[Valor]) -> Rs { let n = aberto(vm, a[0])?; Ok(Some(Valor::I(loja(vm, &n)?.regs.values().map(|r| r.len()).sum::<usize>() as i32))) }
fn rs_livre(vm: &mut Vm, a: &[Valor]) -> Rs { aberto(vm, a[0])?; Ok(Some(Valor::I(LIM_RMS.saturating_sub(vm.ext.total()) as i32))) }
fn rs_nome(vm: &mut Vm, a: &[Valor]) -> Rs { let n = aberto(vm, a[0])?; Ok(Some(Valor::R(vm.nova_str(&n)))) }
