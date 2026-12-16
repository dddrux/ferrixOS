//! Carregador de modulos externos: ELF32 i386 relocavel (ET_REL, `ld -r`) vindos do pacote anexado pela mkimage em `__modpack`.
#![allow(dead_code)]
//! Suporta R_386_32/PC32/PLT32. O modulo recebe a `KApi` (abi/kapi.rs) em `ferrix_module_init`.
use crate::{arch, hal, kapi::*, kmod::{self, Row, St}, pci, pit, sync::IrqLock};
use alloc::{alloc::{alloc_zeroed, dealloc, Layout}, string::String, vec::Vec, format};

extern "C" fn k_log(p: *const u8, n: usize) { crate::kprintln!("  {}", unsafe { core::str::from_utf8(core::slice::from_raw_parts(p, n)).unwrap_or("?") }) }
extern "C" fn k_alloc(n: usize, a: usize) -> *mut u8 { hal::dma_alloc(n, a) }
extern "C" fn k_free(p: *mut u8, n: usize, a: usize) { if let Ok(l) = Layout::from_size_align(n.max(1), a.max(16)) { unsafe { dealloc(p, l) } } }
extern "C" fn k_map(p: u32, _n: usize) -> *mut u8 { p as usize as *mut u8 }
extern "C" fn k_find(v: u16, d: u16, c: u32, out: *mut PciDev) -> i32 {
    match pci::find(v, d, if c == 0xFFFF_FFFF { 0xFFFF } else { c as u16 }) { Some(x) => { unsafe { *out = x }; 1 } None => 0 }
}
extern "C" fn k_r32(b: u8, d: u8, f: u8, o: u8) -> u32 { pci::read32(b, d, f, o) }
extern "C" fn k_w32(b: u8, d: u8, f: u8, o: u8, v: u32) { pci::write32(b, d, f, o, v) }
extern "C" fn k_outb(p: u16, v: u8) { unsafe { arch::outb(p, v) } }
extern "C" fn k_inb(p: u16) -> u8 { unsafe { arch::inb(p) } }
extern "C" fn k_outl(p: u16, v: u32) { unsafe { arch::outl(p, v) } }
extern "C" fn k_inl(p: u16) -> u32 { unsafe { arch::inl(p) } }
extern "C" fn k_delay(us: u32) { hal::delay_us(us) }
extern "C" fn k_ticks() -> u32 { pit::ticks() }
static KAPI: KApi = KApi { version: KAPI_VERSION, log: k_log, alloc: k_alloc, free: k_free, dma_alloc: k_alloc, map_phys: k_map, pci_find: k_find,
    pci_read32: k_r32, pci_write32: k_w32, outb: k_outb, inb: k_inb, outl: k_outl, inl: k_inl, delay_us: k_delay, ticks: k_ticks };

struct Ext { name: String, base: *mut u8, layout: Layout, exit: usize }
unsafe impl Send for Ext {}
static EXT: IrqLock<Vec<Ext>> = IrqLock::new(Vec::new());

fn range(f: &[u8], off: usize, len: usize) -> Result<&[u8], String> {
    let end = off.checked_add(len).ok_or_else(|| String::from("ELF: overflow de intervalo"))?;
    f.get(off..end).ok_or_else(|| String::from("ELF truncado"))
}
fn g16(f: &[u8], o: usize) -> Result<u32, String> {
    let b = range(f, o, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]) as u32)
}
fn g32(f: &[u8], o: usize) -> Result<u32, String> {
    let b = range(f, o, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
fn cstr(f: &[u8], o: usize) -> &str {
    let s = f.get(o..).unwrap_or(&[]);
    let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    core::str::from_utf8(&s[..n]).unwrap_or("?")
}
fn section_name<'a>(f: &'a [u8], off: usize, len: usize, name_off: usize) -> Result<&'a str, String> {
    let strings = range(f, off, len)?;
    let tail = strings.get(name_off..).ok_or_else(|| String::from("nome de secao fora da tabela"))?;
    let z = tail.iter().position(|&c| c == 0).ok_or_else(|| String::from("nome de secao sem NUL"))?;
    core::str::from_utf8(&tail[..z]).map_err(|_| String::from("nome de secao UTF-8 invalido"))
}
fn checked_section(shoff: usize, shsz: usize, i: usize, field: usize) -> Result<usize, String> {
    shoff.checked_add(i.checked_mul(shsz).ok_or_else(|| String::from("ELF: overflow de secao"))?)
        .and_then(|x| x.checked_add(field)).ok_or_else(|| String::from("ELF: overflow de secao"))
}

pub fn load(name: &str, f: &[u8]) -> Result<String, String> {
    // ELF32 little-endian, ET_REL, EM_386. Valide todos os offsets antes de
    // qualquer indexacao ou calculo de endereco derivado do arquivo.
    if f.len() < 52 || range(f, 0, 4)? != b"\x7fELF" || f[4] != 1 || f[5] != 1 || f[6] != 1
        || g16(f, 16)? != 1 || g16(f, 18)? != 3 || g32(f, 20)? != 1
        || g16(f, 40)? != 52 || g16(f, 46)? != 40 {
        return Err("nao e ELF32 little-endian i386 relocavel valido".into());
    }
    let (shoff, shsz, shn, shstr_i) = (g32(f, 0x20)? as usize, g16(f, 0x2E)? as usize,
        g16(f, 0x30)? as usize, g16(f, 0x32)? as usize);
    if shn == 0 || shn > 4096 || shsz != 40 || shstr_i >= shn {
        return Err("tabela de secoes ELF invalida".into());
    }
    let sht_len = shn.checked_mul(shsz).ok_or_else(|| String::from("ELF: tabela grande demais"))?;
    range(f, shoff, sht_len)?;
    let sh = |i: usize, k: usize| -> Result<u32, String> {
        if i >= shn || k > 36 { return Err("indice de secao ELF invalido".into()) }
        g32(f, checked_section(shoff, shsz, i, k)?)
    };
    if sh(shstr_i, 4)? != 3 { return Err("SHSTRTAB ELF invalida".into()) }
    let shstr_off = sh(shstr_i, 16)? as usize;
    let shstr_len = sh(shstr_i, 20)? as usize;
    range(f, shstr_off, shstr_len)?;

    // 1) Layout: somente secoes SHF_ALLOC. Validar alinhamento e tamanho antes
    // de alocar; rejeitar tamanhos que nao cabem no espaco de enderecos i386.
    let mut off: Vec<Option<usize>> = Vec::new();
    let (mut total, mut amax) = (0usize, 16usize);
    for i in 0..shn {
        let (ty, fl, sz, al) = (sh(i, 4)?, sh(i, 8)?, sh(i, 20)? as usize, sh(i, 32)? as usize);
        if al > 1 && (!al.is_power_of_two() || al > 4096) { return Err("alinhamento ELF invalido".into()) }
        if fl & 2 == 0 || ty == 0 || section_name(f, shstr_off, shstr_len, sh(i, 0)? as usize)?.starts_with(".eh_frame") {
            off.push(None); continue;
        }
        let al = al.max(1);
        total = total.checked_add(al - 1).ok_or_else(|| String::from("ELF: overflow de layout"))? & !(al - 1);
        off.push(Some(total));
        total = total.checked_add(sz).ok_or_else(|| String::from("ELF: overflow de layout"))?;
        if total > 0x7FFF_FFFF { return Err("modulo ELF excede limite de tamanho".into()) }
        amax = amax.max(al);
        if ty != 8 { range(f, sh(i, 16)? as usize, sz)?; }
    }
    let layout = Layout::from_size_align(total.max(16), amax.min(4096)).map_err(|_| String::from("layout ELF invalido"))?;
    let base = unsafe { alloc_zeroed(layout) };
    if base.is_null() { return Err("sem memoria".into()) }
    let fail = |m: String| { unsafe { dealloc(base, layout) }; Err::<String, String>(m) };
    for i in 0..shn {
        if let Some(o) = off[i] {
            if sh(i, 4)? != 8 {
                let (fo, sz) = (sh(i, 16)? as usize, sh(i, 20)? as usize);
                let d = match range(f, fo, sz) { Ok(d) => d, Err(e) => return fail(e) };
                unsafe { core::ptr::copy_nonoverlapping(d.as_ptr(), base.add(o), sz) }
            }
        }
    }

    // 2) Simbolos: validar symtab/strtab, entry size, link e indices antes
    // de ler qualquer simbolo.
    let Some(si) = (0..shn).find(|&i| sh(i, 4).map_or(false, |t| t == 2)) else { return fail("sem .symtab".into()) };
    let (symoff, symsz, syment, str_i) = (sh(si, 16)? as usize, sh(si, 20)? as usize,
        sh(si, 36)? as usize, sh(si, 24)? as usize);
    if syment != 16 || symsz % syment != 0 || str_i >= shn || sh(str_i, 4)? != 3 {
        return fail("tabela de simbolos ELF invalida".into());
    }
    let nsym = symsz / syment;
    range(f, symoff, symsz)?;
    let (strtab, strsz) = (sh(str_i, 16)? as usize, sh(str_i, 20)? as usize);
    range(f, strtab, strsz)?;
    let sym = |n: usize| -> Result<(String, u32), String> {
        if n >= nsym { return Err("indice de simbolo ELF invalido".into()) }
        let e = symoff.checked_add(n.checked_mul(16).ok_or_else(|| String::from("indice de simbolo overflow"))?)
            .ok_or_else(|| String::from("indice de simbolo overflow"))?;
        let nm = g32(f, e)? as usize;
        let val = g32(f, e + 4)?;
        let shndx = g16(f, e + 14)? as usize;
        let strings = range(f, strtab, strsz)?;
        let tail = strings.get(nm..).ok_or_else(|| String::from("nome de simbolo fora da strtab"))?;
        let z = tail.iter().position(|&c| c == 0).ok_or_else(|| String::from("nome de simbolo sem NUL"))?;
        let name = core::str::from_utf8(&tail[..z]).map_err(|_| String::from("nome de simbolo UTF-8 invalido"))?;
        match shndx {
            0 => match ksym(name) { Some(a) => Ok((String::from(name), a)), None => Err(format!("simbolo indefinido: {}", name)) },
            0xFFF1 => Ok((String::from(name), val)),
            0xFFF2 => Err(format!("COMMON nao suportado: {}", name)),
            x if x < shn => match off.get(x).copied().flatten() {
                Some(o) if (val as usize) <= sh(x, 20)? as usize => {
                    let addr = (base as usize).checked_add(o).and_then(|v| v.checked_add(val as usize))
                        .filter(|&v| v <= u32::MAX as usize).ok_or_else(|| String::from("endereco de simbolo invalido"))?;
                    Ok((String::from(name), addr as u32))
                }
                _ => Err(format!("simbolo em secao nao carregada ou fora dela: {}", name)),
            },
            _ => Err(format!("indice de secao de simbolo invalido: {}", name)),
        }
    };

    // 3) Relocacoes REL: validar secao alvo, tamanho, offset e indice de simbolo.
    for i in 0..shn {
        let ty = sh(i, 4)?;
        if ty == 4 { return fail("RELA nao suportado".into()) }
        if ty != 9 { continue }
        let target = sh(i, 28)? as usize;
        let to = match off.get(target).copied() { Some(Some(to)) => to, Some(None) => continue, None => return fail("secao alvo de relocacao invalida".into()) };
        let (roff, rsz, rent) = (sh(i, 16)? as usize, sh(i, 20)? as usize, sh(i, 36)? as usize);
        if rent != 8 || rsz % rent != 0 { return fail("tabela REL invalida".into()) }
        if sh(i, 24)? as usize != si { return fail("REL referencia symtab inesperada".into()) }
        if let Err(e) = range(f, roff, rsz) { return fail(e) }
        for r in 0..rsz / rent {
            let e = match roff.checked_add(r.checked_mul(rent).unwrap_or(usize::MAX)) {
                Some(e) => e, None => return fail("offset REL overflow".into())
            };
            let (ro, ri) = match (g32(f, e), g32(f, e + 4)) { (Ok(a), Ok(b)) => (a as usize, b), (Err(m), _) | (_, Err(m)) => return fail(m) };
            let typ = ri & 0xFF;
            if typ == 0 { continue }
            if !matches!(typ, 1 | 2 | 4) { return fail(format!("relocacao tipo {} nao suportada", typ)) }
            let symidx = (ri >> 8) as usize;
            let width = 4usize;
            if ro.checked_add(width).map_or(true, |e| e > sh(target, 20).unwrap_or(0) as usize) {
                return fail("relocacao fora da secao alvo".into());
            }
            let patch_off = match to.checked_add(ro) { Some(x) => x, None => return fail("offset de relocacao overflow".into()) };
            if patch_off.checked_add(width).map_or(true, |e| e > total) { return fail("relocacao fora do modulo".into()) }
            let p = unsafe { base.add(patch_off) as *mut u32 };
            let (sv, addend) = match sym(symidx) { Ok((_, sv)) => (sv, unsafe { p.read_unaligned() }), Err(m) => return fail(m) };
            let value = match typ { 1 => sv.wrapping_add(addend), 2 | 4 => sv.wrapping_add(addend).wrapping_sub(p as u32), _ => unreachable!() };
            unsafe { p.write_unaligned(value) }
        }
    }

    // 4) Pontos de entrada: somente simbolos validados.
    let find = |want: &str| (0..nsym).find_map(|n| sym(n).ok().filter(|(nm, _)| nm == want).map(|(_, a)| a));
    let Some(init) = find("ferrix_module_init") else { return fail("sem ferrix_module_init".into()) };
    let exit = find("ferrix_module_exit").unwrap_or(0) as usize;
    let rc = unsafe { core::mem::transmute::<usize, extern "C" fn(&'static KApi) -> i32>(init as usize)(&KAPI) };
    if rc != 0 { return fail(format!("init devolveu {}", rc)) }
    EXT.lock(|v| v.push(Ext { name: name.into(), base, layout, exit }));
    Ok(format!("{} KiB em {:#x}", total / 1024 + 1, base as usize))
}

fn ksym(n: &str) -> Option<u32> {
    use core::ffi::c_void;
    extern "C" { fn memcpy(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void; fn memset(d: *mut c_void, c: i32, n: usize) -> *mut c_void; fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32; fn memmove(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void; }
    Some(match n { "memcpy" => memcpy as *const () as usize, "memset" => memset as *const () as usize, "memcmp" => memcmp as *const () as usize, "memmove" => memmove as *const () as usize, _ => return None } as u32)
}
/// Carrega todos os .ko do pacote (formato: "FXMP", n, depois n x [nome 24][tam u32][dados alinhados em 4]).
pub fn load_pack() {
    extern "C" { static __modpack: u8; }
    // kernel.ld reserva exatamente 32 KiB para o pacote. Nunca confiamos no
    // contador/tamanho armazenado dentro da imagem para criar slices ilimitados.
    const PACK_MAX: usize = 0x8000;
    let p = unsafe { &__modpack as *const u8 };
    let pack = unsafe { core::slice::from_raw_parts(p, PACK_MAX) };
    if range(pack, 0, 8).is_err() || &pack[..4] != b"FXMP" { return }
    let count = match g32(pack, 4) { Ok(n) if n <= 32 => n as usize, _ => return };
    let mut o = 8usize;
    for _ in 0..count {
        let hdr = match range(pack, o, 28) { Ok(h) => h, Err(_) => break };
        let name_bytes = &hdr[..24];
        let Some(nul) = name_bytes.iter().position(|&b| b == 0) else { break };
        if nul == 0 { break }
        let name = match core::str::from_utf8(&name_bytes[..nul]) { Ok(n) => n, Err(_) => break };
        let len = u32::from_le_bytes([hdr[24], hdr[25], hdr[26], hdr[27]]) as usize;
        let data_off = match o.checked_add(28) { Some(v) => v, None => break };
        let data = match range(pack, data_off, len) { Ok(d) => d, Err(_) => break };
        let r = load(name, data);
        let padded = match len.checked_add(3).map(|v| v & !3) { Some(v) => v, None => break };
        o = match data_off.checked_add(padded) { Some(v) if v <= PACK_MAX => v, _ => break };
        let (st, info) = match r { Ok(s) => (St::Ok, s), Err(e) => (St::Fail, e) };
        kmod::push(Row { m: None, kind: "ext", name: name.into(), st, info });
    }
}
