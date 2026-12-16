//! Log persistente: tudo que vai ao console tambem entra num buffer; `flush` grava no arquivo FERRIX.LOG da particao 1 do pendrive
//! (FAT16 criada pelo mkimage, arquivo pre-alocado e contiguo), por INT 13h (bios.rs). No PC o arquivo abre como texto normal.
use crate::{bios, sync::IrqLock};
use core::sync::atomic::{AtomicBool, Ordering};
use kcore::fat::{self, Bpb, Header, Scan};

pub const CAP: usize = 8 * 1024;      // maximo por sessao de boot (16 setores); mantem o .bss do kernel longe da EBDA (~0x9FC00)
const SECS: u32 = (CAP / 512) as u32;

#[derive(Clone, Copy)]
struct Disk { drive: u8, file_lba: u64, file_sectors: u32, s0: u32, hdr: Header }
struct Log { buf: [u8; CAP], len: usize, flushed: usize, dropped: usize, disk: Option<Disk> }
static LOG: IrqLock<Log> = IrqLock::new(Log { buf: [0; CAP], len: 0, flushed: 0, dropped: 0, disk: None });
static BUSY: AtomicBool = AtomicBool::new(false);

/// Chamado pelo console para cada trecho de texto impresso.
pub fn push(b: &[u8]) {
    LOG.lock(|l| for &c in b {
        if l.len < CAP - 64 { l.buf[l.len] = c; l.len += 1 } else { l.dropped += 1 }   // sobra espaco para o aviso final
    })
}

fn rd(drive: u8, lba: u64, out: &mut [u8]) -> Result<(), &'static str> { bios::read(drive, lba, out).map_err(|_| "erro de leitura do disco (BIOS)") }

/// Acha a particao de log, valida o arquivo e abre uma nova sessao. `Ok(resumo)` ou `Err(motivo)` (log fica so na memoria).
pub fn attach() -> Result<alloc::string::String, &'static str> {
    use alloc::format;
    let drive = bios::boot_drive();
    let parts = fat::mbr_parts(bios::boot_sector()).ok_or("sem tabela de particoes (imagem antiga? rode make e grave de novo)")?;
    let mut sec = [0u8; 512];
    let (mut found, mut part_lba) = (None, 0u64);
    for p in parts.iter().filter(|p| p.kind == 0x0E || p.kind == 0x06) {
        rd(drive, p.lba as u64, &mut sec)?;
        if let Some(b) = Bpb::parse(&sec) { found = Some(b); part_lba = p.lba as u64; break }
    }
    let bpb = found.ok_or("particao FERRIXLOG nao encontrada")?;
    let (mut first, mut size) = (0u32, 0u32);
    'raiz: for i in 0..bpb.root_sectors() {
        rd(drive, part_lba + (bpb.root_start() + i) as u64, &mut sec)?;
        match fat::scan_root(&sec) { Scan::Found { first: f, size: s } => { first = f as u32; size = s; break 'raiz } Scan::End => break, Scan::More => {} }
    }
    if first < 2 || size < 1024 * 1024 || size % 512 != 0 { return Err("FERRIX.LOG nao encontrado (ou pequeno demais) na particao") }
    let clusters = (size + bpb.cluster_bytes() - 1) / bpb.cluster_bytes();
    let (mut cache_lba, mut cache) = (u64::MAX, [0u8; 512]);
    let ok = fat::contiguous(first, clusters, |c| {
        let lba = part_lba + bpb.reserved as u64 + (c / 256) as u64;
        if lba != cache_lba { if rd(drive, lba, &mut cache).is_err() { return None } cache_lba = lba }
        Some(fat::fat16_entry(&cache, c))
    });
    if !ok { return Err("FERRIX.LOG fragmentado/movido (recrie com ./install.sh); o log ficou so na memoria") }
    let file_lba = part_lba + bpb.cluster_sector(first) as u64;
    let file_sectors = size / 512;
    rd(drive, file_lba, &mut sec)?;
    let mut h = fat::parse_header(&sec).unwrap_or(Header { next: 1, wraps: 0, boots: 0 });
    if h.next < 1 || h.next + SECS > file_sectors { h.next = 1; h.wraps += 1 }
    h.boots += 1;
    let s0 = h.next;
    LOG.lock(|l| l.disk = Some(Disk { drive, file_lba, file_sectors, s0, hdr: h }));
    Ok(format!("log: drive {:#04x}, FERRIX.LOG em LBA {} ({} KiB), boot #{} no setor {}{}", drive, file_lba, size / 1024, h.boots, s0, if h.wraps > 0 { ", arquivo ja deu a volta" } else { "" }))
}

fn flush_inner(l: &mut Log) -> Result<usize, &'static str> {
    let d = l.disk.ok_or("log so na memoria (sem particao FERRIXLOG)")?;
    if l.flushed == l.len { return Ok(0) }
    if l.dropped > 0 && l.len < CAP { let m = b"\n[log cheio: texto descartado]\n"; l.buf[l.len..l.len + m.len()].copy_from_slice(m); l.len += m.len(); l.dropped = 0 }
    let first = l.flushed / 512;
    let start = first * 512;
    let nsec = (l.len - start + 511) / 512;
    let end = start + nsec * 512;
    for b in &mut l.buf[l.len..end] { *b = b' ' }              // completa o ultimo setor; a proxima gravacao reescreve esse setor
    let lba = d.file_lba + (d.s0 as usize + first) as u64;
    if (d.s0 as usize + first + nsec) as u32 > d.file_sectors { return Err("fim do arquivo de log") }
    bios::write(d.drive, lba, &l.buf[start..end]).map_err(|_| "erro de gravacao do disco (BIOS)")?;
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
