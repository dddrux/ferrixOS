//! Carregador ELF32 (estatico, PIE e com PT_INTERP) e montagem da pilha inicial no layout do Linux (argc, argv, envp, auxv).
use crate::paging::{AddrSpace, Kind, PROT_R, PROT_W, PROT_X, USER_HI, USER_LO};
use alloc::{string::String, vec::Vec};
use kcore::elf::{self, Header, PT_INTERP, PT_LOAD};

pub struct Image { pub aspace: AddrSpace, pub entry: u32, pub sp: u32 }
const PIE_BASE: u32 = 0x0A00_0000; const INTERP_BASE: u32 = 0x4000_0000; const STACK_SIZE: u32 = 8 << 20;
const ENOENT: i32 = -2; const ENOEXEC: i32 = -8; const ENOMEM: i32 = -12; const E2BIG: i32 = -7;
static DEMO: &[u8] = include_bytes!("initdemo.elf");

/// Origem dos executaveis: o programa de teste embutido ou qualquer arquivo do VFS (/bin/rx e companhia vem embutidos, ver uland.rs).
pub fn read_file(path: &str) -> Result<Vec<u8>, i32> {
    if path == "/init-demo" { return Ok(DEMO.to_vec()) }
    let p = crate::vfs::norm(&crate::task::cur().cwd, path);
    crate::vfs::read_bytes_yielding(&p).map_err(|_| ENOENT)
}

struct Mapped { entry: u32, phdr: u32, phnum: u32, end: u32, interp: Option<String> }
fn map_elf(a: &mut AddrSpace, d: &[u8], h: &Header, base: u32) -> Result<Mapped, i32> {
    let (mut end, mut interp, mut phdr) = (0u32, None, 0u32);
    let mut executable_entry = false;
    for i in 0..h.phnum as usize {
        let p = elf::phdr(d, h, i).ok_or(ENOEXEC)?;
        let file_end = p.off.checked_add(p.filesz).ok_or(ENOEXEC)? as usize;
        if file_end > d.len() { return Err(ENOEXEC) }
        match p.kind {
            PT_INTERP => {
                if interp.is_some() || p.filesz < 2 { return Err(ENOEXEC) }
                let b = d.get(p.off as usize..file_end).ok_or(ENOEXEC)?;
                if b.last() != Some(&0) || b[..b.len() - 1].contains(&0) { return Err(ENOEXEC) }
                let path = core::str::from_utf8(&b[..b.len() - 1]).map_err(|_| ENOEXEC)?;
                if !path.starts_with('/') || path.len() > 255 { return Err(ENOEXEC) }
                interp = Some(path.into());
            }
            PT_LOAD => {
                if p.filesz > p.memsz { return Err(ENOEXEC) }
                if p.memsz == 0 { continue }
                if p.flags & !7 != 0 { return Err(ENOEXEC) }
                if p.align > 1 && (!p.align.is_power_of_two() || p.vaddr % p.align != p.off % p.align) { return Err(ENOEXEC) }
                let va = base.checked_add(p.vaddr).ok_or(ENOEXEC)?;
                let raw_end = va.checked_add(p.memsz).ok_or(ENOEXEC)?;
                let s = va & !0xFFF;
                let e = raw_end.checked_add(0xFFF).ok_or(ENOEXEC)? & !0xFFF;
                if s < USER_LO || e > USER_HI || e <= s { return Err(ENOEXEC) }
                let prot = (if p.flags & 4 != 0 { PROT_R } else { 0 })
                    | (if p.flags & 2 != 0 { PROT_W } else { 0 })
                    | (if p.flags & 1 != 0 { PROT_X } else { 0 });
                a.add_merge(s, e, prot);
                let src = d.get(p.off as usize..file_end).ok_or(ENOEXEC)?;
                if !a.write_force(va, src) { return Err(ENOMEM) }
                let ph_end = (h.phoff as usize).checked_add(
                    (h.phnum as usize).checked_mul(h.phentsize as usize).ok_or(ENOEXEC)?
                ).ok_or(ENOEXEC)?;
                if h.phoff >= p.off && ph_end <= file_end {
                    phdr = va.checked_add(h.phoff - p.off).ok_or(ENOEXEC)?;
                }
                if p.flags & 1 != 0 && h.entry >= p.vaddr && h.entry < p.vaddr.checked_add(p.memsz).ok_or(ENOEXEC)? {
                    executable_entry = true;
                }
                end = end.max(e);
            }
            _ => {}
        }
    }
    if end == 0 || !executable_entry { return Err(ENOEXEC) }
    let entry = base.checked_add(h.entry).ok_or(ENOEXEC)?;
    Ok(Mapped { entry, phdr, phnum: h.phnum as u32, end, interp })
}

pub fn load(path: &str, argv: &[String], envp: &[String]) -> Result<Image, i32> {
    // Limites conservadores para evitar consumo excessivo de heap durante execve.
    const MAX_VECTOR_ITEMS: usize = 256;
    const MAX_ARG_ENV_BYTES: usize = 128 * 1024;
    if argv.len() > MAX_VECTOR_ITEMS || envp.len() > MAX_VECTOR_ITEMS { return Err(E2BIG) }
    let total = argv.iter().chain(envp.iter()).try_fold(0usize, |n, item| {
        if item.len() > 4095 { return None }
        n.checked_add(item.len().checked_add(1)?)
    }).ok_or(E2BIG)?;
    if total > MAX_ARG_ENV_BYTES { return Err(E2BIG) }
    let data = read_file(path)?;
    let h = elf::parse_header(&data).map_err(|_| ENOEXEC)?;
    let mut a = AddrSpace::new().ok_or(ENOMEM)?;
    let m = map_elf(&mut a, &data, &h, if h.etype == elf::ET_DYN { PIE_BASE } else { 0 })?;
    a.brk_start = m.end; a.brk = m.end;
    let (entry, ibase) = match &m.interp {
        Some(ip) => { let d = read_file(ip)?; let ih = elf::parse_header(&d).map_err(|_| ENOEXEC)?; (map_elf(&mut a, &d, &ih, INTERP_BASE)?.entry, INTERP_BASE) }
        None => (m.entry, 0),
    };
    // pilha
    a.vmas.push(crate::paging::Vma { start: USER_HI - STACK_SIZE, end: USER_HI, prot: PROT_R | PROT_W, kind: Kind::Anon });
    let mut sp = USER_HI - 16;
    let stack_floor = USER_HI - STACK_SIZE;
    let mut push = |a: &mut AddrSpace, b: &[u8]| -> Result<u32, i32> {
        let n = u32::try_from(b.len()).map_err(|_| E2BIG)?;
        sp = sp.checked_sub(n).filter(|&v| v >= stack_floor).ok_or(E2BIG)?;
        if a.write_force(sp, b) { Ok(sp) } else { Err(ENOMEM) }
    };
    let strings_size = argv.iter().chain(envp).try_fold(0usize, |n, s| n.checked_add(s.len() + 1)).ok_or(E2BIG)?;
    let pointer_words = argv.len().checked_add(envp.len()).and_then(|n| n.checked_add(2 + 14 * 2 + 6)).ok_or(E2BIG)?;
    let pointer_size = pointer_words.checked_mul(4).ok_or(E2BIG)?;
    if strings_size.checked_add(pointer_size).map_or(true, |n| n > (STACK_SIZE as usize).saturating_sub(256)) { return Err(E2BIG) }
    let mut ptrs = |a: &mut AddrSpace, v: &[String]| -> Result<Vec<u32>, i32> { let mut o = Vec::new(); for s in v { let mut b = Vec::from(s.as_bytes()); b.push(0); o.push(push(a, &b)?) } Ok(o) };
    let (pe, pa) = (ptrs(&mut a, envp)?, ptrs(&mut a, argv)?);
    let plat = push(&mut a, b"i686\0")?;
    let mut seed = crate::pit::ticks().wrapping_mul(2_654_435_761) ^ 0x9E37_79B9; let mut rnd = [0u8; 16];
    for b in rnd.iter_mut() { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; *b = seed as u8 }
    let rp = push(&mut a, &rnd)?;
    let (_, _, _, hwcap) = crate::arch::cpuid(1);
    let aux: [(u32, u32); 14] = [(3, m.phdr), (4, 32), (5, m.phnum), (6, 4096), (7, ibase), (8, 0), (9, m.entry), (11, 0), (12, 0), (13, 0), (14, 0), (16, hwcap), (25, rp), (15, plat)];
    let mut w: Vec<u32> = Vec::new();
    w.push(pa.len() as u32); w.extend(&pa); w.push(0); w.extend(&pe); w.push(0);
    for (k, v) in aux { w.push(k); w.push(v) } w.push(17); w.push(100); w.push(23); w.push(0); w.push(0); w.push(0);   // CLKTCK, SECURE, AT_NULL
    let words_bytes = u32::try_from(w.len()).ok().and_then(|n| n.checked_mul(4)).ok_or(E2BIG)?;
    let top = sp.checked_sub(words_bytes).map(|v| v & !15).filter(|&v| v >= stack_floor).ok_or(E2BIG)?;
    let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
    if !a.write_force(top, &bytes) { return Err(ENOMEM) }
    Ok(Image { aspace: a, entry, sp: top })
}
