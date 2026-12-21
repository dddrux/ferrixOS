//! /home e /root persistentes na particao HOME do pendrive (formato em kcore::homefs), por INT 13h.
//! So o indice (pastas, nomes, tamanhos, extents) fica na RAM; o conteudo dos arquivos e lido do pendrive sob demanda.
//! Gravacao copy-on-write: dados novos vao para setores livres, o indice novo vai no slot mais antigo com o cabecalho por ultimo.
use crate::{bios, sync::IrqLock, vfs};
use alloc::{format, string::String, vec::Vec};
use core::sync::atomic::{AtomicBool, Ordering};
use kcore::home::{self, Adler};
use kcore::homefs::{self, Alloc, Ext, Head, Layout};

const CHUNK: usize = 256 * 1024;

struct St { drive: u8, lba: u64, lay: Layout, seq: u32, next: u32, alloc: Alloc, pending: Vec<Ext> }
static ST: IrqLock<Option<St>> = IrqLock::new(None);
static DIRTY: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static YIELD: AtomicBool = AtomicBool::new(false); // gravacao pedida por syscall: cede a CPU entre blocos

// ---- particao unica FAT32 "FERRIX" (formato atual): arquivos comuns, visiveis em qualquer PC ----
enum Op { Rm(String), Mv(String, String) }
static FAT: IrqLock<Option<(u8, u64)>> = IrqLock::new(None);
static OPS: IrqLock<Vec<Op>> = IrqLock::new(Vec::new());
pub fn fat_mode() -> bool { FAT.lock(|f| f.is_some()) }
pub fn removed(p: &str) { if fat_mode() && vfs::persisted(p) { OPS.lock(|o| o.push(Op::Rm(p.into()))) } }
pub fn renamed(a: &str, b: &str) { if fat_mode() { OPS.lock(|o| o.push(Op::Mv(a.into(), b.into()))) } }

fn attach_fat(drive: u8, lba: u64) -> Result<String, &'static str> {
    let mut sec = buffer(512)?;
    bios::read(drive, lba, &mut sec).map_err(|_| "erro de leitura da FAT32")?;
    let v = kcore::fatfs::Vol::parse(&sec).ok_or("particao sem FAT32 valida")?;
    let mut win = buffer(16 * 512)?; let mut base = u32::MAX;
    let mut next = |c: u32| -> u32 {
        let (o, w) = v.entry_pos(c); let w0 = ((o / 512) as u32) & !15;
        if w0 >= v.fat_sectors { return 0 }
        if base != w0 {
            let n = (v.fat_sectors - w0).min(16) as usize;
            if bios::read(drive, lba + v.fat_start as u64 + w0 as u64, &mut win[..n * 512]).is_err() { base = u32::MAX; return 0 }
            base = w0;
        }
        let off = (o - w0 as u64 * 512) as usize;
        v.entry_of(&win[off..off + w])
    };
    let mut rd = |s: u32, b: &mut [u8]| bios::read(drive, lba + s as u64, b).is_ok();
    let list = kcore::fatfs::scan_with(&v, &mut next, &mut rd)?;
    FAT.lock(|f| *f = Some((drive, lba)));
    vfs::restore_begin();
    let mut n = 0;
    for x in list {
        if x.path == "/LOG.TXT" || x.path.starts_with("/System Volume") || x.path.starts_with("/.") { continue }
        if vfs::mount_entry(&x.path, if x.dir { b'5' } else { b'0' }, x.size, x.ext) { n += 1 }
    }
    DIRTY.store(true, Ordering::SeqCst); // grava na FAT32 os arquivos de sistema que ainda so existem na RAM
    Ok(format!("disco: particao unica FAT32 com {} itens", n))
}

fn fat_rm(fs: &mut kcore::fatw::Fs<crate::discos::DevBlk>, p: &str) -> Result<(), &'static str> {
    if fs.stat(p)?.0 { for it in fs.list(p)? { if it.name != "." && it.name != ".." { fat_rm(fs, &format!("{}/{}", p, it.name))? } } }
    fs.remove(p)
}

fn write_fat(drive: u8, lba: u64) -> Result<(), &'static str> {
    let mut fs = kcore::fatw::Fs::open(crate::discos::DevBlk { drive, lba }).ok_or("erro de leitura da FAT32")?;
    let t = crate::rtc::now(); fs.set_time(t.y as u32, t.mo as u32, t.d as u32, t.h as u32, t.mi as u32, t.s as u32);
    for op in OPS.lock(core::mem::take) {
        // "nao existe" e normal aqui: o arquivo pode ter sido criado e apagado antes de ir para o disco
        match op { Op::Rm(p) => { let _ = fat_rm(&mut fs, &p); } Op::Mv(a, b) => { let _ = fs.rename(&a, &b); } }
    }
    for (p, dir) in vfs::tree() {
        if dir && vfs::persisted(&p) && fs.stat(&p).is_err() { fs.mkdir(&p)? }
    }
    for p in vfs::persisted_files()? {
        let Some(snap) = vfs::file_snapshot(&p)? else { continue };
        fs.write_file(&p, &snap)?;
        let ext = fs.extents(&p)?.into_iter().map(|(start, n)| Ext { start, n }).collect();
        if !vfs::file_committed(&p, snap, ext) { DIRTY.store(true, Ordering::SeqCst) }
        if YIELD.load(Ordering::Relaxed) { crate::task::yield_cheap() }
    }
    fs.sync()
}

/// Chamado pelo vfs a cada alteracao.
pub fn touch(p: &str) { if vfs::persisted(p) { DIRTY.store(true, Ordering::SeqCst) } }
/// Setores de um arquivo apagado/substituido: so voltam a ser usados depois do proximo commit do indice (o anterior ainda os referencia).
pub fn release(ext: &[Ext]) { ST.lock(|s| if let Some(s) = s { s.pending.extend(ext.iter().copied().filter(|e| e.start & crate::discos::UFLAG == 0)) }) }

fn buffer(n: usize) -> Result<Vec<u8>, &'static str> {
    let mut v = Vec::new(); v.try_reserve_exact(n).map_err(|_| "sem memoria")?; v.resize(n, 0); Ok(v)
}
fn dev() -> Result<(u8, u64), &'static str> { if let Some(x) = FAT.lock(|f| *f) { return Ok(x) } ST.lock(|s| s.as_ref().map(|s| (s.drive, s.lba + s.lay.data as u64))).ok_or("sem particao HOME") }

/// Le `len` bytes a partir de `off` do conteudo de um arquivo guardado em `ext` (so os setores necessarios).
pub fn read_ext(ext: &[Ext], off: usize, len: usize) -> Result<Vec<u8>, &'static str> {
    if len == 0 { return Ok(Vec::new()) }
    let h = dev();
    let (s0, s1) = (off / 512, (off + len - 1) / 512);
    let mut buf = buffer((s1 - s0 + 1) * 512)?;
    let mut ls = 0usize;
    for e in ext {
        let (a, b) = (ls.max(s0), (ls + e.n as usize).min(s1 + 1));
        if a < b {
            let (drive, base, st) = if e.start & crate::discos::UFLAG != 0 { let (d, x) = crate::discos::map(e.start).ok_or("pendrive removido")?; (d, x, 0) } else { let (d, x) = h?; (d, x, e.start) };
            crate::discos::rd(drive, base + st as u64 + (a - ls) as u64, &mut buf[(a - s0) * 512..(b - s0) * 512]).map_err(|_| "erro de leitura do HOME")?; }
        ls += e.n as usize;
    }
    if ls <= s1 { return Err("HOME inconsistente") }
    buf.drain(..off - s0 * 512); buf.truncate(len);
    Ok(buf)
}
fn write_ext(drive: u8, base: u64, ext: &[Ext], data: &[u8]) -> Result<(), &'static str> {
    let mut off = 0usize;
    for e in ext {
        let bytes = e.n as usize * 512;
        let (mut at, mut o) = (base + e.start as u64, off);
        while o < off + bytes {
            let want = (off + bytes - o).min(CHUNK);
            let have = data.len().saturating_sub(o).min(want);
            let r = if have == want { bios::write(drive, at, &data[o..o + want]) } else { let mut t = buffer(want)?; t[..have].copy_from_slice(&data[o..o + have]); bios::write(drive, at, &t) };
            r.map_err(|_| "erro de gravacao")?;
            at += (want / 512) as u64; o += want;
            if YIELD.load(Ordering::Relaxed) { crate::task::yield_cheap() }
        }
        off += bytes;
    }
    Ok(())
}

/// Leitor sequencial (blocos de CHUNK bytes).
struct Rd { drive: u8, lba: u64, left: usize, buf: Vec<u8>, pos: usize, end: usize }
impl Rd {
    fn new(drive: u8, lba: u64, len: usize) -> Result<Rd, &'static str> { Ok(Rd { drive, lba, left: len, buf: buffer(CHUNK.min(len.max(512)))?, pos: 0, end: 0 }) }
    fn fill(&mut self) -> Result<(), &'static str> {
        let n = self.left.min(self.buf.len());
        if n == 0 { return Err("HOME truncado") }
        bios::read(self.drive, self.lba, &mut self.buf[..n]).map_err(|_| "erro de leitura do HOME")?;
        self.lba += (n / 512) as u64; self.left -= n; self.pos = 0; self.end = n; Ok(())
    }
}
fn adler_of(drive: u8, lba: u64, len: usize) -> Result<u32, &'static str> {
    let mut r = Rd::new(drive, lba, len)?; let mut a = Adler::new();
    while r.left > 0 || r.pos < r.end { if r.pos == r.end { r.fill()? } a.update(&r.buf[r.pos..r.end]); r.pos = r.end }
    Ok(a.finish())
}
/// Le o indice de um slot (verifica o Adler-32) e confere se os extents cabem e nao se sobrepoem.
fn read_index(drive: u8, lba: u64, lay: Layout, h: Head) -> Result<Option<(Vec<u8>, Alloc)>, &'static str> {
    if adler_of(drive, lba + 1, h.len as usize)? != h.sum { return Ok(None) }
    let mut body = buffer(h.len as usize)?;
    bios::read(drive, lba + 1, &mut body).map_err(|_| "erro de leitura do HOME")?;
    let mut al = Alloc::new(lay.data_sectors);
    for e in homefs::entries(&body) {
        let e = e?;
        let max = (e.len as u64 + 511) / 512;
        if e.ext.iter().map(|x| x.n as u64).sum::<u64>() < max { return Ok(None) }
        for x in e.ext { if !al.take(x) { return Ok(None) } }
    }
    Ok(Some((body, al)))
}

/// Instalador: grava a arvore atual do sistema na particao HOME (nova, `sectors` setores) do disco alvo.
/// Feito aos pedacos (uma chamada por quadro) para a tela nao congelar no fim da instalacao.
struct Job { al: Alloc, body: Vec<u8>, list: Vec<(String, bool)>, i: usize, data: Vec<u8>, parts: Vec<(u64, usize, usize)> }
static JOB: IrqLock<Option<Job>> = IrqLock::new(None);
pub fn clone_abort() { JOB.lock(|j| *j = None) }
/// `Ok(None)` = terminou; `Ok(Some(p))` = andamento 0..99.
pub fn clone_step(drive: u8, lba: u64, sectors: u32) -> Result<Option<u32>, &'static str> {
    let lay = homefs::layout(sectors).ok_or("particao HOME pequena demais")?;
    let mut j = match JOB.lock(|j| j.take()) { Some(j) => j, None => Job { al: Alloc::new(lay.data_sectors), body: Vec::new(), list: vfs::tree(), i: 0, data: Vec::new(), parts: Vec::new() } };
    let (mut budget, mut items) = (4usize, 64usize);
    while budget > 0 && items > 0 {
        if let Some((at, off, want)) = j.parts.pop() {
            let have = j.data.len().saturating_sub(off).min(want);
            let r = if have == want { bios::write(drive, at, &j.data[off..off + want]) } else { let mut t = buffer(want)?; t[..have].copy_from_slice(&j.data[off..off + have]); bios::write(drive, at, &t) };
            r.map_err(|_| "erro de gravacao")?;
            budget -= 1; continue;
        }
        if j.i >= j.list.len() { break }
        let (p, dir) = j.list[j.i].clone(); j.i += 1; items -= 1;
        if dir { homefs::put(&mut j.body, &p, b'5', 0, &[])?; continue }
        j.data = vfs::read_bytes(&p)?;
        if j.data.len() > CHUNK { crate::kprintln!("instalador: copiando {} ({} KiB)", p, j.data.len() / 1024) }
        let ext = j.al.alloc(((j.data.len() + 511) / 512) as u32).ok_or("disco cheio")?;
        let mut off = 0;
        for e in &ext {
            let (mut o, fim) = (off, off + e.n as usize * 512);
            while o < fim { let want = (fim - o).min(CHUNK); j.parts.push((lba + lay.data as u64 + e.start as u64 + ((o - off) / 512) as u64, o, want)); o += want }
            off = fim;
        }
        homefs::put(&mut j.body, &p, b'0', j.data.len() as u32, &ext)?;
    }
    if j.i < j.list.len() || !j.parts.is_empty() {
        let pct = (j.i * 99 / j.list.len().max(1)) as u32;
        JOB.lock(|x| *x = Some(j));
        return Ok(Some(pct.min(99)));
    }
    let body = &mut j.body;
    body.push(0); body.resize((body.len() + 511) & !511, 0);
    if body.len() > homefs::max_index(lay.idx) { return Err("indice maior que o slot") }
    bios::write(drive, lba + 1, body).map_err(|_| "erro de gravacao")?;
    bios::write(drive, lba, &homefs::head_format(Head { seq: 1, len: body.len() as u32, sum: home::sum(body) })).map_err(|_| "erro de gravacao")?;
    Ok(None)
}

pub fn attach() -> Result<String, &'static str> {
    let drive = bios::boot_drive();
    if let Some(p) = kcore::fat::mbr_parts(bios::boot_sector()).and_then(|p| p.into_iter().find(|p| p.kind == 0x0C || p.kind == 0x0B)) { return attach_fat(drive, p.lba as u64) }
    let p = kcore::fat::mbr_parts(bios::boot_sector()).and_then(|p| p.into_iter().find(|p| p.kind == home::KIND && p.sectors >= 2 * 64)).ok_or("sem particao HOME")?;
    let lba = p.lba as u64;
    let lay = homefs::layout(p.sectors).ok_or("particao HOME pequena demais")?;
    let max = homefs::max_index(lay.idx);
    let mut sec = buffer(512)?;
    let mut heads: [Option<Head>; 2] = [None; 2];
    for i in 0..2 { bios::read(drive, lba + (i as u32 * lay.idx) as u64, &mut sec).map_err(|_| "erro de leitura (pendrive pequeno demais?)")?; heads[i] = homefs::head_parse(&sec, max) }
    let cap = (lay.data_sectors as u64 * 512) >> 20;
    if heads.iter().any(Option::is_some) {
        let seq = |h: &Option<Head>| h.map_or(0, |h| h.seq);
        let newest = if seq(&heads[1]) > seq(&heads[0]) { 1 } else { 0 };
        for i in [newest, 1 - newest] {
            let Some(h) = heads[i] else { continue };
            let Some((body, al)) = read_index(drive, lba + (i as u32 * lay.idx) as u64, lay, h)? else { continue };
            let mut n = 0;
            for e in homefs::entries(&body) { let e = e?; if vfs::mount_entry(e.path, e.kind, e.len, e.ext) { n += 1 } }
            vfs::restore_begin();
            if vfs::installed() { DIRTY.store(true, Ordering::SeqCst) }
            let used = cap - ((al.free_sectors() as u64 * 512) >> 20);
            ST.lock(|s| *s = Some(St { drive, lba, lay, seq: seq(&heads[newest]).max(h.seq), next: 1 - i as u32, alloc: al, pending: Vec::new() }));
            return Ok(format!("home: {} itens no pendrive ({} MiB usados de {} MiB; so o indice fica na RAM)", n, used, cap));
        }
        return Err("HOME corrompido nos dois slots; nada sera gravado");
    }
    ST.lock(|s| *s = Some(St { drive, lba, lay, seq: 0, next: 0, alloc: Alloc::new(lay.data_sectors), pending: Vec::new() }));
    Ok(format!("home: particao nova (vazia), capacidade {} MiB", cap))
}

/// Grava se houve alteracao.
/// `save` chamado por syscall (sync): outros processos (rx) seguem rodando entre os blocos gravados.
pub fn save_bg() -> Result<(), &'static str> { YIELD.store(true, Ordering::Relaxed); let r = save(); YIELD.store(false, Ordering::Relaxed); r }
pub fn save() -> Result<(), &'static str> {
    if !fat_mode() && ST.lock(|s| s.is_none()) { return Err("sem particao HOME") }
    if BUSY.swap(true, Ordering::SeqCst) { return Err("gravacao em andamento") }
    let r = if !DIRTY.swap(false, Ordering::SeqCst) { Ok(()) } else if let Some((d, l)) = FAT.lock(|f| *f) { write_fat(d, l) } else { write() };
    if r.is_err() { DIRTY.store(true, Ordering::SeqCst) }
    BUSY.store(false, Ordering::SeqCst);
    r
}
fn write() -> Result<(), &'static str> {
    let (drive, base) = dev()?;
    // 1. dados: cada arquivo so na RAM vai para setores livres; depois vira "Disk" (a RAM do conteudo e liberada)
    for p in vfs::persisted_files()? {
        let Some(snap) = vfs::file_snapshot(&p)? else { continue };
        let ext = ST.lock(|s| s.as_mut().and_then(|s| s.alloc.alloc(((snap.len() + 511) / 512) as u32))).ok_or("pendrive cheio")?;
        let undo = |ext: &[Ext]| ST.lock(|s| if let Some(s) = s { for e in ext { s.alloc.free(*e) } });
        if let Err(e) = write_ext(drive, base, &ext, &snap) { undo(&ext); return Err(e) }
        if !vfs::file_committed(&p, snap, ext.clone()) { undo(&ext); DIRTY.store(true, Ordering::SeqCst) }
    }
    // 2. indice no slot mais antigo, cabecalho por ultimo
    let released = ST.lock(|s| s.as_mut().map(|s| core::mem::take(&mut s.pending))).unwrap_or_default();
    let (lay, lba, slot, seq) = ST.lock(|s| s.as_ref().map(|s| (s.lay, s.lba, s.next, s.seq))).ok_or("sem particao HOME")?;
    let r = (|| {
        let (body, left) = vfs::index_body(homefs::max_index(lay.idx))?;
        if left { DIRTY.store(true, Ordering::SeqCst) }
        let at = lba + (slot * lay.idx) as u64;
        bios::write(drive, at + 1, &body).map_err(|_| "erro de gravacao")?;
        bios::write(drive, at, &homefs::head_format(Head { seq: seq + 1, len: body.len() as u32, sum: home::sum(&body) })).map_err(|_| "erro de gravacao")?;
        Ok(())
    })();
    ST.lock(|s| if let Some(s) = s {
        if r.is_ok() { s.seq = seq + 1; s.next = 1 - slot; for e in &released { s.alloc.free(*e) } } else { s.pending.extend_from_slice(&released) }
    });
    r
}
/// `save` para os caminhos sem retorno (shell, desligar).
pub fn save_quiet() { if let Err(e) = save() { if e != "sem particao HOME" { crate::kprintln!("home: NAO salvo - {}", e) } } }

