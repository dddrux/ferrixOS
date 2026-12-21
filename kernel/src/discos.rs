//! Pendrives e discos extras montados em /mnt/<rotulo> (FAT16 e FAT32), com leitura e ESCRITA (P19): discos da BIOS (INT 13h, drives 0x80..0x87)
//! e pendrives da pilha USB propria (`usb.rs`, drives 0xA0..; hotplug). Abrir /mnt de novo refaz a busca (no maximo a cada 2 s) e examina as portas USB.
//! Escrita = write-through: cada operacao abre `kcore::fatw::Fs` sobre o volume, grava, `sync` (FAT + SYNCHRONIZE CACHE) e invalida a arvore do volume no VFS. A arvore de cada volume so e lida na 1a vez que alguem abre a pasta.
use crate::{bios, sync::IrqLock, vfs};
use alloc::{format, string::{String, ToString}, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use kcore::{fat::mbr_parts, fatfs, fatw, homefs::Ext};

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

/// Leitura/escrita de setores de qualquer drive: BIOS (< 0xA0) ou USB (>= 0xA0).
pub fn rd(drive: u8, lba: u64, b: &mut [u8]) -> Result<(), u8> { if drive >= crate::uhci::DRIVE0 { crate::uhci::read((drive - crate::uhci::DRIVE0) as usize, lba, b) } else if drive >= crate::usb::DRIVE0 { crate::usb::read((drive - crate::usb::DRIVE0) as usize, lba, b) } else { bios::read(drive, lba, b) } }
pub fn wr(drive: u8, lba: u64, b: &[u8]) -> Result<(), u8> { if drive >= crate::uhci::DRIVE0 { crate::uhci::write((drive - crate::uhci::DRIVE0) as usize, lba, b) } else if drive >= crate::usb::DRIVE0 { crate::usb::write((drive - crate::usb::DRIVE0) as usize, lba, b) } else { bios::write(drive, lba, b) } }

fn buf(n: usize) -> Result<Vec<u8>, &'static str> { let mut b = Vec::new(); b.try_reserve_exact(n).map_err(|_| "sem memoria")?; b.resize(n, 0); Ok(b) }

/// Rotulo do volume (bytes 43..54 no FAT16, 71..82 no FAT32), so ASCII visivel e sem '/'.
fn label(sec: &[u8], fat32: bool) -> String {
    let r = if fat32 { &sec[71..82] } else { &sec[43..54] };
    let s: String = r.iter().map(|&c| if (32..127).contains(&c) && c != b'/' { c as char } else { '_' }).collect();
    s.trim().to_string()
}

/// O driver EHCI reseta o controlador e a BIOS perde os discos USB: se o boot pode ser USB, nao liga (senao toda gravacao falha).
pub fn init(usbnativo: bool) {
    // EHCI ainda nao validado em hardware: so liga a pedido, inclusive no boot pelo HD
    if !usbnativo { crate::kprintln!("usb: EHCI desligado (opcao 'USB nativo' no menu); pendrives pela BIOS") }
    else if crate::bios::boot_fora_do_usb() { crate::usb::init() }
    else { adotar_boot() }
    if usbnativo { crate::uhci::init() }
    rescan();
}

/// Boot por pendrive: guarda o setor 0 (BIOS), liga o EHCI e reencontra o mesmo disco.
fn adotar_boot() {
    let Ok(mut s) = buf(512) else { return };
    if bios::read(bios::boot_drive(), 0, &mut s).is_err() { crate::kprintln!("usb: nao li o disco de boot; EHCI segue desligado"); return }
    crate::console::set_quiet(false); // as mensagens do USB precisam aparecer: o log nao sera gravado se falhar
    crate::usb::init();
    if !crate::usb::ativo() { return }
    // apos o reset do controlador o pendrive pode demorar a reaparecer: insiste por ate 5 s
    let mut achou = crate::usb::adotar_boot(&s);
    let fim = crate::pit::ticks().wrapping_add(5 * crate::pit::HZ);
    while !achou && (crate::pit::ticks().wrapping_sub(fim) as i32) < 0 {
        crate::arch::hlt();
        if crate::usb::poll() { achou = crate::usb::adotar_boot(&s) }
    }
    if achou { crate::kprintln!("usb: disco de boot agora pelo EHCI") }
    else {
        // a BIOS ja perdeu o pendrive: seguir assim perderia tudo que fosse salvo
        crate::usb::diagnostico();
        crate::kprintln!("usb: ERRO: pendrive de boot nao reencontrado. FOTOGRAFE a tela; reinicio em 30 s");
        let fim = crate::pit::ticks().wrapping_add(30 * crate::pit::HZ);
        while (crate::pit::ticks().wrapping_sub(fim) as i32) < 0 { crate::arch::hlt() }
        crate::arch::reboot()
    }
}

/// Refaz a busca no maximo a cada 2 s (chamado ao listar /mnt).
pub fn maybe_rescan() { if crate::pit::ticks().wrapping_sub(LAST.load(Relaxed)) > 200 { crate::usb::poll(); rescan() } }

/// P65b: hotplug sem abrir /mnt. Chamado do laco ocioso; a cada ~2 s sonda portas EHCI/UHCI e remonta se algo mudou.
pub fn hotplug_idle() {
    if !crate::usb::ativo() && !crate::uhci::ativo() { return }
    let t = crate::pit::ticks();
    if t.wrapping_sub(HP.load(Relaxed)) < 200 { return }
    HP.store(t, Relaxed);
    let a = crate::usb::poll(); let b = crate::uhci::poll();
    if a || b { LAST.store(t, Relaxed); rescan() }
}
static HP: AtomicU32 = AtomicU32::new(0);
pub fn rescan() {
    LAST.store(crate::pit::ticks(), Relaxed);
    let Ok(mut sec) = buf(512) else { return };
    let mut found: Vec<Mnt> = Vec::new();
    let mut sigs: Vec<u32> = Vec::new();
    let mut drives: Vec<u8> = Vec::new();
    for drive in 0x80u8..0x88 { if bios::read(drive, 0, &mut sec).is_err() { break } sigs.push(u32::from_le_bytes([sec[440], sec[441], sec[442], sec[443]])); drives.push(drive) }
    // com o EHCI ligado a BIOS perde os pendrives: os repetidos (mesma assinatura) passam para o driver nativo.
    // O disco de boot adotado continua como drive da BIOS (bios::xfer o redireciona).
    for i in 0..crate::usb::slots() {
        if crate::usb::boot_idx() == Some(i) { continue }
        let Some((_, sig)) = crate::usb::info(i) else { continue };
        if sig != 0 { let boot = crate::bios::boot_drive(); drives.retain(|&d| d >= crate::usb::DRIVE0 || d == boot || sigs.get((d - 0x80) as usize) != Some(&sig)) }
        drives.push(crate::usb::DRIVE0 + i as u8);
    }
    for i in 0..crate::uhci::slots() {   // UHCI (USB 1.1): mesmo tratamento de duplicados da BIOS
        let Some((_, sig)) = crate::uhci::info(i) else { continue };
        if sig != 0 { let boot = crate::bios::boot_drive(); drives.retain(|&d| d >= crate::usb::DRIVE0 || d == boot || sigs.get((d - 0x80) as usize) != Some(&sig)) }
        drives.push(crate::uhci::DRIVE0 + i as u8);
    }
    for drive in drives {
        if rd(drive, 0, &mut sec).is_err() { continue }
        let mut cands: Vec<u64> = Vec::new();
        if fatfs::Vol::parse(&sec).is_some() { cands.push(0) } // "superfloppy": o setor 0 ja e o boot sector FAT
        else if let Some(parts) = mbr_parts(&sec) { for p in parts.iter().filter(|p| matches!(p.kind, 0x04 | 0x06 | 0x0B | 0x0C | 0x0E) && p.sectors >= 4096) { cands.push(p.lba as u64) } }
        for lba in cands {
            if found.len() >= MAX_VOLS { break }
            let Ok(mut b) = buf(512) else { break };
            if rd(drive, lba, &mut b).is_err() { continue }
            let Some(v) = fatfs::Vol::parse(&b) else { continue };
            let l = label(&b, v.fat32);
            if l == "ROMS" || (l == "FERRIX" && drive == crate::bios::boot_drive()) { continue } // ja aparece em /roms ou e a propria raiz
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
            if rd(drive, lba + v.fat_start as u64 + w0 as u64, &mut win[..n * 512]).is_err() { base = u32::MAX; return 0 }
            base = w0;
        }
        let off = (o - w0 as u64 * 512) as usize;
        v.entry_of(&win[off..off + w])
    };
    let mut rd = |s: u32, b: &mut [u8]| rd(drive, lba + s as u64, b).is_ok();
    for x in fatfs::scan_with(&v, &mut next, &mut rd)? {
        let cl = |e: &Ext| (e.start - v.data_start) / v.spc + 2;
        if !x.ext.iter().all(|e| cl(e) <= CL_MASK) { continue } // cluster alem do enderecavel: pula so este arquivo
        let ext = x.ext.iter().map(|e| Ext { start: cl(e) | UFLAG | ((slot as u32) << 26), n: e.n }).collect();
        vfs::mount_ro(&format!("/mnt/{}{}", name, x.path), x.dir, x.size, ext);
    }
    Ok(())
}

// ---- escrita (P19) ----
pub(crate) struct DevBlk { pub drive: u8, pub lba: u64 }
impl fatw::Blk for DevBlk {
    fn rd(&mut self, s: u32, b: &mut [u8]) -> bool { rd(self.drive, self.lba + s as u64, b).is_ok() }
    fn wr(&mut self, s: u32, b: &[u8]) -> bool { wr(self.drive, self.lba + s as u64, b).is_ok() }
}
/// "/mnt/<vol>/a/b" -> (indice do volume, "/a/b"). `None` se nao for dentro de um volume.
fn split(path: &str) -> Option<(usize, String, String)> {
    let rest = path.strip_prefix("/mnt/")?; let (name, sub) = match rest.find('/') { Some(i) => (&rest[..i], &rest[i..]), None => (rest, "") };
    let slot = V.lock(|v| v.iter().position(|m| m.name == name))?; Some((slot, name.to_string(), sub.to_string()))
}
fn with_fs<T>(path: &str, f: impl FnOnce(&mut fatw::Fs<DevBlk>, &str) -> Result<T, &'static str>) -> Result<T, &'static str> {
    let (slot, name, sub) = split(path).ok_or("No such file or directory")?;
    let (drive, lba) = V.lock(|v| v.get(slot).map(|m| (m.drive, m.lba))).ok_or("No such file or directory")?;
    let mut fs = fatw::Fs::open(DevBlk { drive, lba }).ok_or("Input/output error")?;
    let t = crate::rtc::now(); fs.set_time(t.y as u32, t.mo as u32, t.d as u32, t.h as u32, t.mi as u32, t.s as u32);
    let r = f(&mut fs, &sub);
    let r = r.and_then(|x| fs.sync().map(|_| x));
    if drive >= crate::uhci::DRIVE0 { let _ = crate::uhci::sync((drive - crate::uhci::DRIVE0) as usize); } else if drive >= crate::usb::DRIVE0 { let _ = crate::usb::sync((drive - crate::usb::DRIVE0) as usize); }
    // a arvore do volume muda: tira do VFS e deixa `ensure` ler de novo no proximo acesso
    vfs::unmount(&format!("/mnt/{}", name)); vfs::mount_ro(&format!("/mnt/{}", name), true, 0, Vec::new());
    V.lock(|v| if let Some(m) = v.get_mut(slot) { m.scanned = false });
    r
}
pub fn write(path: &str, data: &[u8], append: bool) -> Result<(), &'static str> {
    with_fs(path, |fs, p| { if append { let mut all = match fs.read_file(p) { Ok(v) => v, Err("No such file or directory") => Vec::new(), Err(e) => return Err(e) }; all.extend_from_slice(data); fs.write_file(p, &all) } else { fs.write_file(p, data) } })
}
pub fn mkdir(path: &str) -> Result<(), &'static str> { with_fs(path, |fs, p| fs.mkdir(p)) }
pub fn rename(from: &str, to: &str) -> Result<(), &'static str> {
    let (a, b) = (split(from).ok_or("No such file or directory")?, split(to).ok_or("Invalid argument")?);
    if a.0 != b.0 { return Err("Invalid cross-device link") }
    let t = b.2.clone(); with_fs(from, move |fs, p| fs.rename(p, &t))
}
fn rm_rec(fs: &mut fatw::Fs<DevBlk>, p: &str) -> Result<(), &'static str> {
    if fs.stat(p)?.0 { for it in fs.list(p)? { rm_rec(fs, &format!("{}/{}", p.trim_end_matches('/'), it.name))? } }
    fs.remove(p)
}
pub fn remove(path: &str, recursive: bool) -> Result<(), &'static str> {
    with_fs(path, |fs, p| { if recursive { rm_rec(fs, p) } else { fs.remove(p) } })
}
/// Ejecao segura de /mnt/<vol> (`rmdir /mnt/<vol>`): sync, desmonta todos os volumes do mesmo disco e, se for USB, manda parar o motor.
pub fn eject(name: &str) -> Result<(), &'static str> {
    let drive = V.lock(|v| v.iter().find(|m| m.name == name).map(|m| m.drive)).ok_or("No such file or directory")?;
    let names: Vec<String> = V.lock(|v| v.iter().filter(|m| m.drive == drive).map(|m| m.name.clone()).collect());
    if drive >= crate::uhci::DRIVE0 { crate::uhci::eject((drive - crate::uhci::DRIVE0) as usize).map_err(|_| "Input/output error")? }
    else if drive >= crate::usb::DRIVE0 { crate::usb::eject((drive - crate::usb::DRIVE0) as usize).map_err(|_| "Input/output error")? }
    for n in &names { vfs::unmount(&format!("/mnt/{}", n)) }
    V.lock(|v| v.retain(|m| m.drive != drive));
    crate::kprintln!("discos: drive {:#x} ejetado, pode remover", drive); Ok(())
}
