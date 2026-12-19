//! P65b: UHCI (USB 1.1) — controladores companheiros do EHCI. Detecta, reseta e enumera dispositivos low/full-speed por transferencias de
//! controle e, se for pendrive (Bulk-Only/SCSI), expoe o disco como drive 0xC0+n para `discos`. Ainda SEM HID/OHCI. Ligado so com `usbnativo` (como o EHCI). Logica em `kcore::uhci` (testada no PC).
use crate::{arch::{inw, outb, outl, outw}, hal, pci, pit, sync::Kcell};
use alloc::{format, string::String, vec::Vec};
use core::ptr::{read_volatile as rv, write_volatile as wv};
use core::sync::atomic::{fence, AtomicBool, Ordering::SeqCst};
use kcore::{uhci as u, usbproto as up};

#[derive(Clone)] struct Dev { port: usize, addr: u8, ls: bool, max0: usize, msc: up::Msc, tin: bool, tout: bool, blocks: u32, name: String, gone: bool, eject: bool, sig: u32 }
struct Ctl { io: u16, qh: usize, buf: usize, bounce: usize, nports: usize, known: Vec<bool>, devs: Vec<Dev>, next: u8, tag: u32, name: String }
pub const DRIVE0: u8 = 0xC0; const MAX_DEVS: usize = 8; const BOUNCE: usize = 64 * 1024; const MAX_SECT: usize = BOUNCE / 512;
type R<T> = Result<T, &'static str>;
static CTL: Kcell<Vec<Ctl>> = Kcell::new(Vec::new());
static BUSY: AtomicBool = AtomicBool::new(false);
const TDS: usize = 0; const NTD: usize = 64; const SETUP: usize = 1024; const CBW: usize = 1088; const CSW: usize = 1152; const DATA: usize = 1280;

fn now() -> u64 { pit::micros() }
fn wait_us(us: u64) { let t = now() + us; while now() < t { core::hint::spin_loop() } }
fn until(ms: u64, mut f: impl FnMut() -> bool) -> bool { let t = now() + ms * 1000; loop { if f() { return true } if now() > t { return false } core::hint::spin_loop() } }
fn rw(io: u16, o: u16) -> u16 { unsafe { inw(io + o) } }
fn ww(io: u16, o: u16, v: u16) { unsafe { outw(io + o, v) } }

pub fn ativo() -> bool { !CTL.get().is_empty() }

pub fn init() {
    if ativo() { return }
    for d in pci::all().into_iter().filter(|d| d.class == 0x0C0300) {
        let (b, dv, f) = (d.bus, d.dev, d.func);
        let bar = pci::read32(b, dv, f, 0x20);
        if bar & 1 == 0 || bar & 0xFFFC == 0 { crate::kprintln!("uhci: BAR4 invalido"); continue }
        let io = (bar & 0xFFFC) as u16;
        pci::write32(b, dv, f, 4, pci::read32(b, dv, f, 4) | 5);                                   // I/O + bus master
        pci::write32(b, dv, f, u::LEGSUP, (pci::read32(b, dv, f, u::LEGSUP) & 0xFFFF_0000) | u::LEGSUP_RWC);   // sem SMI do BIOS
        ww(io, u::CMD, 0); until(20, || rw(io, u::STS) & 0x20 != 0);                               // para (HCH)
        ww(io, u::CMD, u::CMD_HCRESET);
        if !until(100, || rw(io, u::CMD) & u::CMD_HCRESET == 0) { crate::kprintln!("uhci: reset falhou"); continue }
        let fl = hal::dma_alloc(4096, 4096) as usize; let qh = hal::dma_alloc(64, 16) as usize; let buf = hal::dma_alloc(4096, 16) as usize; let bounce = hal::dma_alloc(BOUNCE, 4096) as usize;
        if fl == 0 || qh == 0 || buf == 0 || bounce == 0 { crate::kprintln!("uhci: sem memoria DMA"); continue }
        unsafe { wv(qh as *mut u32, u::LINK_T); wv((qh + 4) as *mut u32, u::LINK_T); for i in 0..1024 { wv((fl + 4 * i) as *mut u32, qh as u32 | u::LINK_Q) } }
        ww(io, u::INTR, 0); ww(io, u::FRNUM, 0);
        unsafe { outl(io + u::FRBASE, fl as u32); outb(io + u::SOFMOD, 0x40) }
        ww(io, u::STS, 0xFFFF); ww(io, u::CMD, u::CMD_RS | u::CMD_CF | u::CMD_MAXP);
        pci::write32(b, dv, f, u::LEGSUP, (pci::read32(b, dv, f, u::LEGSUP) & 0xFFFF_0000) | u::LEGSUP_PIRQ);
        let mut n = 0; while n < 8 { let v = rw(io, u::PORT1 + 2 * n as u16); if v == 0xFFFF || v & 0x80 == 0 { break } n += 1 }
        let name = format!("uhci {:04x}:{:04x}", d.vendor, d.device);
        crate::kprintln!("usb: {}, {} portas", name, n);
        CTL.get().push(Ctl { io, qh, buf, bounce, nports: n, known: alloc::vec![false; n], devs: Vec::new(), next: 1, tag: 0x2000, name });
    }
    poll();
}

/// Executa uma cadeia de TDs na fila (max `NTD`); Ok = todos concluidos sem erro (devolve os TDs lidos de volta).
fn xfer(c: &Ctl, tds: &[u::Td], ms: u64) -> Result<Vec<u::Td>, u32> {
    if tds.is_empty() || tds.len() > NTD { return Err(1) }
    let base = c.buf + TDS;
    unsafe { for (i, t) in tds.iter().enumerate() { for k in 0..4 { wv((base + 16 * i + 4 * k) as *mut u32, t[k]) } } }
    fence(SeqCst);
    unsafe { wv((c.qh + 4) as *mut u32, base as u32) }
    let rd = || -> Vec<u::Td> { (0..tds.len()).map(|i| { let mut t = [0u32; 4]; for k in 0..4 { t[k] = unsafe { rv((base + 16 * i + 4 * k) as *const u32) } } t }).collect() };
    let mut res = Err(0xFFFF);
    until(ms, || { let v = rd(); match u::status(&v) { Ok(true) => { res = Ok(v); true } Ok(false) => false, Err(e) => { res = Err(e); true } } });
    unsafe { wv((c.qh + 4) as *mut u32, u::LINK_T) }
    res
}
/// Transferencia de controle; devolve os bytes lidos (IN) ou vazio.
fn control(c: &Ctl, addr: u8, ls: bool, max0: usize, setup: [u8; 8], len: usize, input: bool) -> Result<Vec<u8>, u32> {
    if len > 256 { return Err(2) }
    unsafe { for i in 0..8 { wv((c.buf + SETUP + i) as *mut u8, setup[i]) } for i in 0..len { wv((c.buf + DATA + i) as *mut u8, 0) } }
    let tds = u::control((c.buf + TDS) as u32, (c.buf + SETUP) as u32, (c.buf + DATA) as u32, len, input, max0, addr, ls);
    xfer(c, &tds, 500)?;
    Ok((0..if input { len } else { 0 }).map(|i| unsafe { rv((c.buf + DATA + i) as *const u8) }).collect())
}
/// Bulk em pedacos de ate `NTD` pacotes; o toggle de dados fica em `d`. Devolve bytes transferidos.
fn bulk(c: &Ctl, d: &mut Dev, input: bool, phys: usize, len: usize) -> Result<usize, u32> {
    let ep = if input { d.msc.bulk_in } else { d.msc.bulk_out } & 15; let maxp = (if input { d.msc.in_max } else { d.msc.out_max } as usize).clamp(8, 64);
    let (mut off, mut tg) = (0usize, if input { d.tin } else { d.tout });
    loop {
        let k = (len - off).min(NTD * maxp);
        let (tds, ntg) = u::bulk((c.buf + TDS) as u32, (phys + off) as u32, k, input, maxp, d.addr, ep, tg);
        let r = xfer(c, &tds, 3000);
        if let Err(e) = r { if input { d.tin = tg } else { d.tout = tg } return Err(e) }
        tg = ntg; off += k; if off >= len { break }
    }
    if input { d.tin = tg } else { d.tout = tg }
    Ok(len)
}
fn ctl_ok(c: &Ctl, d: &Dev, s: [u8; 8]) { let _ = control(c, d.addr, d.ls, d.max0, s, 0, false); }
fn recover(c: &Ctl, d: &mut Dev) { ctl_ok(c, d, up::bot_reset(d.msc.iface)); ctl_ok(c, d, up::clear_halt(d.msc.bulk_in)); ctl_ok(c, d, up::clear_halt(d.msc.bulk_out)); d.tin = false; d.tout = false }
/// Um comando SCSI (CBW, dados em `bounce`, CSW). Devolve bytes de dados.
fn scsi_d(c: &mut Ctl, d: &mut Dev, cdb: &[u8], din: bool, len: usize) -> R<usize> {
    c.tag = c.tag.wrapping_add(1); let tag = c.tag;
    let cbw = up::cbw(tag, len as u32, din, 0, cdb);
    unsafe { core::ptr::copy_nonoverlapping(cbw.as_ptr(), (c.buf + CBW) as *mut u8, up::CBW_LEN) }
    if bulk(c, d, false, c.buf + CBW, up::CBW_LEN).is_err() { recover(c, d); return Err("USB: CBW") }
    if len > 0 && bulk(c, d, din, c.bounce, len).is_err() { recover(c, d); return Err("USB: dados") }
    if bulk(c, d, true, c.buf + CSW, up::CSW_LEN).is_err() { recover(c, d); return Err("USB: CSW") }
    let mut b = [0u8; 13]; unsafe { core::ptr::copy_nonoverlapping((c.buf + CSW) as *const u8, b.as_mut_ptr(), 13) }
    match up::parse_csw(&b, tag) { Ok(x) if x.status == 0 => Ok(len), Ok(x) if x.status == 1 => Err("erro SCSI"), _ => { recover(c, d); Err("USB: fase invalida") } }
}
fn scsi(c: &mut Ctl, i: usize, cdb: &[u8], din: bool, len: usize) -> R<usize> {
    let mut d = c.devs[i].clone(); let r = scsi_d(c, &mut d, cdb, din, len); c.devs[i].tin = d.tin; c.devs[i].tout = d.tout; r
}
fn bounce_read(c: &Ctl, n: usize) -> Vec<u8> { (0..n).map(|i| unsafe { rv((c.bounce + i) as *const u8) }).collect() }

fn enumerate(c: &mut Ctl, p: usize) -> bool {
    let (io, reg) = (c.io, u::PORT1 + 2 * p as u16);
    ww(io, reg, u::PORT_PR | u::PORT_RSVD1); wait_us(50_000); ww(io, reg, u::PORT_RSVD1); wait_us(10_000);   // reset de porta
    ww(io, reg, u::PORT_PE | u::PORT_RSVD1 | u::PORT_CSC | u::PORT_PEC);
    if !until(100, || u::port(rw(io, reg)).enabled) { return false }
    let ls = u::port(rw(io, reg)).low_speed;
    let slot = c.devs.iter().position(|d| d.gone).unwrap_or(c.devs.len()); if slot >= MAX_DEVS { return false }
    let r = (|| -> Result<(u16, u16, u8, usize, u8, Vec<u8>), u32> {
        let d0 = control(c, 0, ls, 8, up::get_descriptor(up::DT_DEVICE, 0, 8), 8, true)?;
        let max0 = (d0.get(7).copied().unwrap_or(8) as usize).clamp(8, 64);
        let addr = c.next; c.next = if c.next >= 127 { 1 } else { c.next + 1 };
        control(c, 0, ls, max0, up::set_address(addr), 0, false)?; wait_us(10_000);
        let d = control(c, addr, ls, max0, up::get_descriptor(up::DT_DEVICE, 0, 18), 18, true)?;
        let dd = up::parse_device(&d).ok_or(3u32)?;
        let h = control(c, addr, ls, max0, up::get_descriptor(up::DT_CONFIG, 0, 9), 9, true)?;
        let total = if h.len() >= 4 { (u16::from_le_bytes([h[2], h[3]]) as usize).clamp(9, 256) } else { 9 };
        let cfg = control(c, addr, ls, max0, up::get_descriptor(up::DT_CONFIG, 0, total as u16), total, true)?;
        Ok((dd.vid, dd.pid, dd.class, max0, addr, cfg))
    })();
    let (vid, pid, class, max0, addr, cfg) = match r { Ok(x) => x, Err(e) => { crate::kprintln!("usb: {} porta {}: falha na enumeracao ({:#x})", c.name, p + 1, e); return false } };
    let speed = if ls { "LS" } else { "FS" };
    let Some(msc) = up::find_msc(&cfg) else { crate::kprintln!("usb: {} porta {} {} {:04x}:{:04x} classe {:02x}: nao e pendrive (HID/outros: P65d)", c.name, p + 1, speed, vid, pid, class); return false };
    if control(c, addr, ls, max0, up::set_config(msc.config), 0, false).is_err() { return false }
    wait_us(5_000);
    let mut d = Dev { port: p, addr, ls, max0, msc, tin: false, tout: false, blocks: 0, name: format!("{:04x}:{:04x}", vid, pid), gone: false, eject: false, sig: 0 };
    if c.devs.len() <= slot { c.devs.push(d.clone()) } else { c.devs[slot] = d.clone() }
    let mut ready = false;
    for _ in 0..25 { if scsi(c, slot, &up::test_unit_ready(), true, 0).is_ok() { ready = true; break } let _ = scsi(c, slot, &up::request_sense(), true, 18); wait_us(200_000) }
    let cap = if ready { scsi(c, slot, &up::read_capacity10(), true, 8).ok().and_then(|_| up::parse_capacity(&bounce_read(c, 8))) } else { None };
    let Some((last, bs)) = cap else { crate::kprintln!("usb: {} sem midia/capacidade", d.name); c.devs[slot].gone = true; return false };
    if bs != 512 { crate::kprintln!("usb: {} com setor de {} B (so 512 B)", d.name, bs); c.devs[slot].gone = true; return false }
    d.blocks = last.wrapping_add(1); c.devs[slot].blocks = d.blocks;
    if scsi(c, slot, &up::read10(0, 1), true, 512).is_ok() { let b = bounce_read(c, 444); c.devs[slot].sig = u32::from_le_bytes([b[440], b[441], b[442], b[443]]) }
    crate::kprintln!("usb: pendrive '{}' ({} MiB) via {} porta {} {} -> drive {:#x}", d.name, d.blocks as u64 / 2048, c.name, p + 1, speed, DRIVE0 as usize + slot);
    true
}

/// Sondagem de hotplug (chamada do laco ocioso). true = algo mudou.
pub fn poll() -> bool {
    if BUSY.swap(true, SeqCst) { return false }
    let mut ch = false;
    for c in CTL.get().iter_mut() {
        for p in 0..c.nports {
            let (io, reg) = (c.io, u::PORT1 + 2 * p as u16); let sc = rw(io, reg);
            if sc & u::PORT_CSC != 0 { ww(io, reg, u::port_ack(sc)) }
            let con = u::port(rw(io, reg)).connected;
            if !con && c.known[p] {
                c.known[p] = false; ch = true; crate::kprintln!("usb: {} porta {} removido", c.name, p + 1);
                for d in c.devs.iter_mut().filter(|d| d.port == p) { d.gone = true }
            } else if con && !c.known[p] { wait_us(100_000); c.known[p] = true; enumerate(c, p); ch = true }
        }
    }
    BUSY.store(false, SeqCst);
    ch
}

// ---- discos (mesma forma de `usb.rs`; drives 0xC0+slot) ----
fn trava<T>(f: impl FnOnce(&mut Ctl, usize) -> Result<T, u8>, drive_slot: usize) -> Result<T, u8> {
    if BUSY.swap(true, SeqCst) { return Err(0xAA) }
    let r = (|| { let (ci, si) = (drive_slot / MAX_DEVS, drive_slot % MAX_DEVS); let c = CTL.get().get_mut(ci).ok_or(1u8)?; if c.devs.get(si).map_or(true, |d| d.gone) { return Err(1) } f(c, si) })();
    BUSY.store(false, SeqCst); r
}
/// Slots globais = controlador*8 + indice (a camada `discos` so enxerga `0..slots()`).
pub fn slots() -> usize { CTL.get().len() * MAX_DEVS }
pub fn info(i: usize) -> Option<(u32, u32)> { CTL.get().get(i / MAX_DEVS).and_then(|c| c.devs.get(i % MAX_DEVS)).filter(|d| !d.gone && !d.eject).map(|d| (d.blocks, d.sig)) }
pub fn read(i: usize, lba: u64, out: &mut [u8]) -> Result<(), u8> { trava(|c, s| {
    let (n, blocks) = ((out.len() / 512) as u64, c.devs[s].blocks as u64); if lba + n > blocks { return Err(2) }
    for (l, k) in up::chunks(lba as u32, n as u32, MAX_SECT as u32) {
        let len = k as usize * 512; let off = (l as u64 - lba) as usize * 512;
        let mut ok = false; for _ in 0..3 { if scsi(c, s, &up::read10(l, k), true, len).is_ok() { ok = true; break } }
        if !ok { return Err(3) }
        unsafe { core::ptr::copy_nonoverlapping(c.bounce as *const u8, out[off..off + len].as_mut_ptr(), len) }
    } Ok(()) }, i) }
pub fn write(i: usize, lba: u64, data: &[u8]) -> Result<(), u8> { trava(|c, s| {
    let (n, blocks) = ((data.len() / 512) as u64, c.devs[s].blocks as u64); if lba + n > blocks { return Err(2) }
    for (l, k) in up::chunks(lba as u32, n as u32, MAX_SECT as u32) {
        let len = k as usize * 512; let off = (l as u64 - lba) as usize * 512;
        unsafe { core::ptr::copy_nonoverlapping(data[off..off + len].as_ptr(), c.bounce as *mut u8, len) }
        let mut ok = false; for _ in 0..3 { if scsi(c, s, &up::write10(l, k), false, len).is_ok() { ok = true; break } }
        if !ok { return Err(3) }
    } Ok(()) }, i) }
pub fn sync(i: usize) -> Result<(), u8> { trava(|c, s| { let _ = scsi(c, s, &up::sync_cache10(), true, 0); Ok(()) }, i) }
pub fn eject(i: usize) -> Result<(), u8> { trava(|c, s| { let _ = scsi(c, s, &up::sync_cache10(), true, 0); let _ = scsi(c, s, &up::eject(), true, 0); c.devs[s].eject = true; Ok(()) }, i) }
