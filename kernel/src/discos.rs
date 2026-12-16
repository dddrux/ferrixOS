//! Pendrives e discos extras que a BIOS expoe (INT 13h, drives 0x80..0x87), montados somente-leitura em /mnt/<rotulo> (FAT16 e FAT32).
//! Nao ha pilha USB: so aparece o que a BIOS ja lista como disco (normalmente os pendrives ligados antes de ligar o micro);
//! abrir /mnt de novo refaz a busca (no maximo a cada 2 s). A arvore de cada volume so e lida na 1a vez que alguem abre a pasta.
use crate::{bios, sync::IrqLock, vfs};
use alloc::{format, string::{String, ToString}, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use kcore::{fat::mbr_parts, fatfs, homefs::Ext};

/// Bit 30 de `Ext::start` = extent de um volume de /mnt: bits 26..29 = indice do volume, bits 0..25 = numero do 1o cluster (ate 64 Mi clusters = 256 GiB com 4 KiB, 2 TiB com 32 KiB; `map` converte em setor). O bit 31 (ROMS) fica 0.
pub const UFLAG: u32 = 0x4000_0000;
const CL_MASK: u32 = 0x03FF_FFFF;
const MAX_VOLS: usize = 16;

struct Mnt { drive: u8, lba: u64, name: String, scanned: bool, v: fatfs::Vol }
static V: IrqLock<Vec<Mnt>> = IrqLock::new(Vec::new());
static LAST: AtomicU32 = AtomicU32::new(0);

/// (drive da BIOS, setor absoluto) do inicio de um extent de /mnt (`Ext::start` com `UFLAG`), para `home::read_ext`.
pub fn map(start: u32) -> Option<(u8, u64)> {
    let (slot, c) = (((start >> 26) & 15) as usize, (start & CL_MASK) as u64);
    V.lock(|v| v.get(slot).filter(|_| c >= 2).map(|m| (m.drive, m.lba + m.v.data_start as u64 + (c - 2) * m.v.spc as u64)))
}

fn buf(n: usize) -> Result<Vec<u8>, &'static str> { let mut b = Vec::new(); b.try_reserve_exact(n).map_err(|_| "sem memoria")?; b.resize(n, 0); Ok(b) }

/// Rotulo do volume (bytes 43..54 no FAT16, 71..82 no FAT32), so ASCII visivel e sem '/'.
fn label(sec: &[u8], fat32: bool) -> String {
    let r = if fat32 { &sec[71..82] } else { &sec[43..54] };
    let s: String = r.iter().map(|&c| if (32..127).contains(&c) && c != b'/' { c as char } else { '_' }).collect();
    s.trim().to_string()
}

pub fn init() { rescan(); }

/// Refaz a busca no maximo a cada 2 s (chamado ao listar /mnt).
pub fn maybe_rescan() { if crate::pit::ticks().wrapping_sub(LAST.load(Relaxed)) > 200 { rescan() } }

pub fn rescan() {
    LAST.store(crate::pit::ticks(), Relaxed);
    let Ok(mut sec) = buf(512) else { return };
    let mut found: Vec<Mnt> = Vec::new();
    for drive in 0x80u8..0x88 {
        if bios::read(drive, 0, &mut sec).is_err() { break }
        let mut cands: Vec<u64> = Vec::new();
        if fatfs::Vol::parse(&sec).is_some() { cands.push(0) } // "superfloppy": o setor 0 ja e o boot sector FAT
        else if let Some(parts) = mbr_parts(&sec) { for p in parts.iter().filter(|p| matches!(p.kind, 0x04 | 0x06 | 0x0B | 0x0C | 0x0E) && p.sectors >= 4096) { cands.push(p.lba as u64) } }
        for lba in cands {
            if found.len() >= MAX_VOLS { break }
            let Ok(mut b) = buf(512) else { break };
            if bios::read(drive, lba, &mut b).is_err() { continue }
            let Some(v) = fatfs::Vol::parse(&b) else { continue };
            let l = label(&b, v.fat32);
            if l == "ROMS" { continue } // ja aparece em /roms
            let base = if l.is_empty() || l == "NO NAME" { format!("usb{}", found.len()) } else { l };
            let mut name = base.clone(); let mut k = 2;
            while found.iter().any(|m| m.name == name) { name = format!("{} ({})", base, k); k += 1 }
            found.push(Mnt { drive, lba, name, scanned: false, v });
        }
    }
    let same = V.lock(|v| v.len() == found.len() && v.iter().zip(found.iter()).all(|(a, b)| a.drive == b.drive && a.lba == b.lba && a.name == b.name));
    if same { return }
    let old: Vec<String> = V.lock(|v| v.iter().map(|m| m.name.clone()).collect());
    for n in &old { vfs::unmount(&format!("/mnt/{}", n)) }
    vfs::mount_ro("/mnt", true, 0, Vec::new());
    for m in &found { vfs::mount_ro(&format!("/mnt/{}", m.name), true, 0, Vec::new()); crate::kprintln!("discos: /mnt/{} (drive {:#x}, setor {})", m.name, m.drive, m.lba) }
    V.lock(|v| *v = found);
}

/// Antes de acessar `path`: se estiver dentro de um volume de /mnt ainda nao lido, le a arvore dele agora.
pub fn ensure(path: &str) {
    let Some(rest) = path.strip_prefix("/mnt/") else { return };
    let name = rest.split('/').next().unwrap_or("");
    let slot = V.lock(|v| { let i = v.iter().position(|m| m.name == name && !m.scanned)?; v[i].scanned = true; Some(i) });
    if let Some(i) = slot { if let Err(e) = scan_vol(i, name) { crate::kprintln!("discos: /mnt/{}: {}", name, e) } }
}

fn scan_vol(slot: usize, name: &str) -> Result<(), &'static str> {
    let (drive, lba, v) = V.lock(|m| m.get(slot).map(|m| (m.drive, m.lba, m.v))).ok_or("volume sumiu")?;
    // FAT lida sob demanda (so os setores que as cadeias tocam), em janelas de 16 setores: funciona com FAT de qualquer tamanho
    let mut win = buf(16 * 512)?; let mut base = u32::MAX;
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
    for x in fatfs::scan_with(&v, &mut next, &mut rd)? {
        let cl = |e: &Ext| (e.start - v.data_start) / v.spc + 2;
        if !x.ext.iter().all(|e| cl(e) <= CL_MASK) { continue } // cluster alem do enderecavel: pula so este arquivo
        let ext = x.ext.iter().map(|e| Ext { start: cl(e) | UFLAG | ((slot as u32) << 26), n: e.n }).collect();
        vfs::mount_ro(&format!("/mnt/{}{}", name, x.path), x.dir, x.size, ext);
    }
    Ok(())
}
