//! Log persistente: tudo que vai ao console tambem entra num buffer; `flush` grava no arquivo LOG.TXT da particao 1 do pendrive
//! (FAT16 criada pelo mkimage, arquivo pre-alocado e contiguo), por INT 13h (bios.rs). No PC o arquivo abre como texto normal.
use crate::{bios, sync::IrqLock};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use kcore::fat::{self, Bpb, Header, Scan};

pub const CAP: usize = 32 * 1024;     // janela em RAM; a sessao no arquivo nao tem limite
const KEEP: usize = 8 * 1024;         // texto ja gravado que fica na RAM para o dmesg

#[derive(Clone, Copy)]
struct Disk { drive: u8, file_lba: u64, file_sectors: u32, s0: u32, hdr: Header }
struct Log { buf: [u8; CAP], len: usize, flushed: usize, dropped: usize, disk: Option<Disk> }
static LOG: IrqLock<Log> = IrqLock::new(Log { buf: [0; CAP], len: 0, flushed: 0, dropped: 0, disk: None });
static BUSY: AtomicBool = AtomicBool::new(false);

/// Chamado pelo console para cada trecho de texto impresso.
pub fn push(b: &[u8]) {
    LOG.lock(|l| for &c in b {
        if l.len >= CAP - 512 { compact(l) }
        if l.len < CAP - 512 { l.buf[l.len] = c; l.len += 1 } else { l.dropped += 1 }   // sobra espaco para o aviso e o preenchimento
    })
}

/// Solta setores inteiros do comeco: os ja gravados (mantendo KEEP); sem disco, os mais antigos.
fn compact(l: &mut Log) {
    let done = if l.disk.is_some() { l.flushed } else { l.len };
    let cut = done.saturating_sub(KEEP) / 512 * 512;
    if cut == 0 { return }
    l.buf.copy_within(cut..l.len, 0); l.len -= cut; l.flushed = l.flushed.saturating_sub(cut);
    if let Some(d) = &mut l.disk { d.s0 += (cut / 512) as u32 }
}
/// Um evento do sistema, com o tempo desde o boot. So vai para o log (nao aparece na tela).
pub fn event(cat: &str, a: core::fmt::Arguments) {
    let us = crate::pit::micros();
    let mut s = alloc::format!("[{:6}.{:03}] {}: {}", us / 1_000_000, us / 1000 % 1000, cat, a);
    if s.len() > 240 { let mut n = 240; while !s.is_char_boundary(n) { n -= 1 } s.truncate(n) }
    s = s.replace('\n', " "); s.push('\n');
    push(s.as_bytes());
}
static LAST_LOG: AtomicU32 = AtomicU32::new(0);
static URGENT: AtomicU32 = AtomicU32::new(0);
/// Pede gravacao imediata do log no proximo ponto seguro (crash): seguro chamar de excecao/IRQ, so marca um flag.
pub fn urgent() { URGENT.store(1, Ordering::Relaxed) }
static LAST_HOME: AtomicU32 = AtomicU32::new(0);
/// Chamado em pontos seguros (sem travas), inclusive em toda syscall. Gravar pela BIOS para a maquina toda, entao so grava
/// (log a cada ~2 s, /home a cada ~10 s) quando ninguem mais esta pronto para rodar; ocupado, adia ate 30 s (log) / 60 s (/home)
/// ou ate o buffer passar de metade. `poll_idle` e chamado pelo laco ocioso do kernel e grava logo.
pub fn poll() { poll_inner(crate::task::busy()) }
pub fn poll_idle() { poll_inner(false) }
fn poll_inner(busy: bool) {
    let hz = crate::pit::HZ as u32;
    let now = crate::pit::ticks() as u32;
    if URGENT.swap(0, Ordering::Relaxed) != 0 { LAST_LOG.store(now, Ordering::Relaxed); flush_quiet(); return }
    let (dl, dh) = (now.wrapping_sub(LAST_LOG.load(Ordering::Relaxed)), now.wrapping_sub(LAST_HOME.load(Ordering::Relaxed)));
    if dl >= 2 * hz && (!busy || dl >= 30 * hz || LOG.lock(|l| l.len - l.flushed > CAP / 2)) {
        LAST_LOG.store(now, Ordering::Relaxed); flush_quiet();
    }
    if dh >= 10 * hz && (!busy || dh >= 60 * hz) { LAST_HOME.store(now, Ordering::Relaxed); crate::home::save_quiet() }
}
/// Antes de desligar/reiniciar.
pub fn shutdown(what: &str) { event("energia", format_args!("{}", what)); crate::home::save_quiet(); flush_quiet() }

fn rd(drive: u8, lba: u64, out: &mut [u8]) -> Result<(), &'static str> { bios::read(drive, lba, out).map_err(|_| "erro de leitura do disco (BIOS)") }

/// Acha a particao de log, valida o arquivo e abre uma nova sessao. `Ok(resumo)` ou `Err(motivo)` (log fica so na memoria).
pub fn attach() -> Result<alloc::string::String, &'static str> {
    use alloc::format;
    let drive = bios::boot_drive();
    let parts = fat::mbr_parts(bios::boot_sector()).ok_or("sem tabela de particoes (imagem antiga? rode make e grave de novo)")?;
    let mut sec = [0u8; 512];
    let (mut found, mut part_lba) = (None, 0u64);
    // imagens antigas listam o log na MBR; nas novas ele fica fora dela, no setor kcore::datapack::PART_LBA (4096 nas antigas)
    for lba in parts.iter().filter(|p| p.kind == 0x0E || p.kind == 0x06).map(|p| p.lba as u64).chain([kcore::datapack::PART_LBA as u64, 4096]) {
        rd(drive, lba, &mut sec)?;
        if let Some(b) = Bpb::parse(&sec) { found = Some(b); part_lba = lba; break }
    }
    let bpb = found.ok_or("particao FERRIXLOG nao encontrada")?;
    let (mut first, mut size) = (0u32, 0u32);
    'raiz: for i in 0..bpb.root_sectors() {
        rd(drive, part_lba + (bpb.root_start() + i) as u64, &mut sec)?;
        match fat::scan_root(&sec) { Scan::Found { first: f, size: s } => { first = f as u32; size = s; break 'raiz } Scan::End => break, Scan::More => {} }
    }
    if first < 2 || size < 1024 * 1024 || size % 512 != 0 { return Err("LOG.TXT nao encontrado (ou pequeno demais) na particao") }
    let clusters = (size + bpb.cluster_bytes() - 1) / bpb.cluster_bytes();
    let (mut cache_lba, mut cache) = (u64::MAX, [0u8; 512]);
    let ok = fat::contiguous(first, clusters, |c| {
        let lba = part_lba + bpb.reserved as u64 + (c / 256) as u64;
        if lba != cache_lba { if rd(drive, lba, &mut cache).is_err() { return None } cache_lba = lba }
        Some(fat::fat16_entry(&cache, c))
    });
    if !ok { return Err("LOG.TXT fragmentado/movido (recrie com ./install.sh); o log ficou so na memoria") }
    let file_lba = part_lba + bpb.cluster_sector(first) as u64;
    let file_sectors = size / 512;
    rd(drive, file_lba, &mut sec)?;
    let mut h = fat::parse_header(&sec).unwrap_or(Header { next: 1, wraps: 0, boots: 0 });
    if h.next < 1 || h.next + (CAP / 512) as u32 > file_sectors { h.next = 1; h.wraps += 1 }
    h.boots += 1;
    let s0 = h.next;
    LOG.lock(|l| l.disk = Some(Disk { drive, file_lba, file_sectors, s0, hdr: h }));
    let t = crate::rtc::now();
    event("boot", format_args!("sessao #{} em {} (epoch UTC)", h.boots, crate::rtc::epoch(&t)));
    Ok(format!("log: drive {:#04x}, LOG.TXT em LBA {} ({} KiB), boot #{} no setor {}{}", drive, file_lba, size / 1024, h.boots, s0, if h.wraps > 0 { ", arquivo ja deu a volta" } else { "" }))
}

fn flush_inner(l: &mut Log) -> Result<usize, &'static str> {
    let mut d = l.disk.ok_or("log so na memoria (sem particao FERRIXLOG)")?;
    if l.flushed == l.len { return Ok(0) }
    if l.dropped > 0 && l.len < CAP - 512 { let m = b"\n[log cheio: texto descartado]\n"; l.buf[l.len..l.len + m.len()].copy_from_slice(m); l.len += m.len(); l.dropped = 0 }
    let first = l.flushed / 512;
    let start = first * 512;
    let nsec = (l.len - start + 511) / 512;
    let end = start + nsec * 512;
    for b in &mut l.buf[l.len..end] { *b = b' ' }              // completa o ultimo setor; a proxima gravacao reescreve esse setor
    if d.s0 + (first + nsec) as u32 > d.file_sectors {          // fim do arquivo: volta ao setor 1
        l.buf.copy_within(start..end, 0); l.len -= start; l.flushed = 0;
        d.s0 = 1; d.hdr.wraps += 1; l.disk = Some(d);
        return flush_inner(l);
    }
    bios::write(d.drive, d.file_lba + (d.s0 as usize + first) as u64, &l.buf[start..end]).map_err(|_| "erro de gravacao do disco (BIOS)")?;
    let h = Header { next: d.s0 + ((l.len + 511) / 512) as u32, ..d.hdr };
    bios::write(d.drive, d.file_lba, &fat::format_header(h)).map_err(|_| "erro ao gravar o cabecalho do log")?;
    let n = l.len - l.flushed;
    l.flushed = l.len;
    Ok(n)
}

/// Grava no pendrive o que ainda nao foi gravado. Devolve quantos bytes foram gravados.
pub fn flush() -> Result<usize, &'static str> {
    if BUSY.swap(true, Ordering::SeqCst) { return Err("gravacao ja em andamento") }
    let r = LOG.lock(flush_inner);
    BUSY.store(false, Ordering::SeqCst);
    r
}
/// `flush` sem relatar nada (uso depois de cada acao do menu e no panico).
/// Texto do log desta sessao de boot (para o `dmesg`).
pub fn text() -> alloc::string::String { LOG.lock(|l| alloc::string::String::from_utf8_lossy(&l.buf[..l.len]).into_owned()) }
pub fn flush_quiet() { let _ = flush(); }
/// (bytes capturados, bytes ainda nao gravados, descartados, ligado ao disco)
pub fn status() -> (usize, usize, usize, bool) { LOG.lock(|l| (l.len, l.len - l.flushed, l.dropped, l.disk.is_some())) }
