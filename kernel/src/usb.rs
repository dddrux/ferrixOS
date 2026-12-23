//! P19: pilha USB minima = controlador EHCI (USB 2.0 alta velocidade) + armazenamento em massa Bulk-Only/SCSI (pendrive), com hotplug por `poll`.
//! Tudo sincrono por polling (sem IRQ). Protocolo em `kcore::usbproto` (testado no PC); aqui so ha registradores/DMA. NAO testado em hardware.
//! Limites: so dispositivos de alta velocidade (portas low/full-speed sao entregues ao controlador companheiro UHCI/OHCI, ainda sem driver:
//! mouse/teclado USB e pendrives USB 1.1 ficam para o P19b); 1 transferencia por vez; blocos de 512 B; LUN 0.
use crate::{hal, pci, pit, sync::Kcell};
use alloc::{format, string::String, vec::Vec};
use core::ptr::{read_volatile as rv, write_volatile as wv};
use core::sync::atomic::{fence, AtomicBool, AtomicUsize, Ordering::SeqCst};
use kcore::usbproto as up;

const OP_CMD: usize = 0x00; const OP_STS: usize = 0x04; const OP_INTR: usize = 0x08; const OP_DS: usize = 0x10; const OP_ASYNC: usize = 0x18; const OP_CFG: usize = 0x40; const OP_PORT: usize = 0x44;
const HEAD: usize = 0; const DEVQ: usize = 64; const QTD0: usize = 128; const MAXQ: usize = 16;
const CTL: usize = 1024; // dados de controle dentro de `cmd`
const BOUNCE: usize = 64 * 1024; const MAX_SECT: usize = BOUNCE / 512;
pub const DRIVE0: u8 = 0xA0; const MAX_DEVS: usize = 8;

#[derive(Clone)]
struct Dev { port: usize, addr: u8, msc: up::Msc, tin: bool, tout: bool, blocks: u32, name: String, gone: bool, eject: bool, sig: u32 }
struct Hc { op: usize, blk: usize, cmd: usize, bounce: usize, devs: Vec<Dev>, ports: Vec<u8>, tag: u32 }
unsafe impl Send for Hc {}
static HC: Kcell<Option<Hc>> = Kcell::new(None);
static BOOT: AtomicUsize = AtomicUsize::new(0); // 0 = BIOS; n = dispositivo n-1 e o disco de boot
static FW_OK: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false); // impede reentrada (log gravado de dentro de IRQ)
/// Procura o pendrive cujo setor 0 e identico ao lido pela BIOS e passa a usa-lo como disco de boot.
pub fn adotar_boot(setor0: &[u8]) -> bool {
    let mut s = [0u8; 512];
    let mut it = (0..slots()).filter(|&i| read(i, 0, &mut s).is_ok() && s[..] == setor0[..]);
    match (it.next(), it.next()) { (Some(i), None) => { BOOT.store(i + 1, SeqCst); true } _ => false }
}
/// E/S do disco de boot pelo EHCI; `None` = continua pela BIOS.
pub fn boot_io(escreve: bool, lba: u64, buf: &mut [u8]) -> Option<Result<(), u8>> {
    let i = BOOT.load(SeqCst).checked_sub(1)?;
    Some(if escreve { write(i, lba, buf).and_then(|_| sync(i)) } else { read(i, lba, buf) })
}
// Separado do RTL8188EUS: firmware e sequências de energia incompatíveis.
static CU: Kcell<Option<(usize, String)>> = Kcell::new(None);
pub fn wifi_cu() -> Option<String> { CU.get().as_ref().map(|w| w.1.clone()) }
static WIFI: Kcell<Option<(usize, String)>> = Kcell::new(None); // (porta, descricao)
/// Adaptador Wi-Fi USB reconhecido (sem radio ainda).
pub fn wifi() -> Option<String> { WIFI.get().as_ref().map(|w| w.1.clone()) }
static WIFI_DEV: Kcell<Option<(u8, u32)>> = Kcell::new(None); // (endereco USB, corte)
struct Rtl<'a> { h: &'a mut Hc, addr: u8 }
impl kcore::rtl8188e::Chip for Rtl<'_> {
    fn r8(&mut self, a: u16) -> Result<u8, &'static str> {
        if self.h.control(self.addr, up::rtl_read(a, 1), true, 1)? != 1 { return Err("leitura incompleta") }
        Ok(unsafe { rv((self.h.cmd + CTL) as *const u8) })
    }
    fn write(&mut self, a: u16, d: &[u8]) -> Result<(), &'static str> {
        unsafe { core::ptr::copy_nonoverlapping(d.as_ptr(), (self.h.cmd + CTL) as *mut u8, d.len()) }
        self.h.control(self.addr, up::setup(0x40, 0x05, a, 0, d.len() as u16), false, d.len()).map(|_| ())
    }
    fn delay_us(&mut self, us: u64) { wait_us(us) }
}
/// Liga o adaptador e carrega o firmware (chamado pelo comando `wifi`, nunca no boot).
pub fn wifi_iniciar() -> Result<(), &'static str> {
    if FW_OK.load(SeqCst) { return Ok(()) }
    let (addr, corte) = (*WIFI_DEV.get()).ok_or("adaptador nao respondeu na deteccao")?;
    let nome = if corte >= 8 { "rtl8188eufw_i.bin" } else { "rtl8188eufw.bin" };
    let fw = crate::uland::arquivo(nome).ok_or("firmware ausente na imagem")?;
    let h = HC.get().as_mut().ok_or("USB desligado")?;
    if BUSY.swap(true, SeqCst) { return Err("USB ocupado, tente de novo") }
    let mut c = Rtl { h, addr };
    let r = kcore::rtl8188e::power_on(&mut c).and_then(|_| kcore::rtl8188e::load_firmware(&mut c, fw));
    BUSY.store(false, SeqCst);
    FW_OK.store(r.is_ok(), SeqCst);
    r
}
/// `false` = EHCI nao foi iniciado (boot por pendrive ou sem controlador).
pub fn ativo() -> bool { HC.get().is_some() }

fn now() -> u64 { pit::micros() }
fn wait_us(us: u64) { let t = now() + us; while now() < t { core::hint::spin_loop() } }
fn r32(a: usize) -> u32 { unsafe { rv(a as *const u32) } }
fn w32(a: usize, v: u32) { unsafe { wv(a as *mut u32, v) } }
fn ok_until(ms: u64, mut f: impl FnMut() -> bool) -> bool { let t = now() + ms * 1000; loop { if f() { return true } if now() > t { return false } core::hint::spin_loop() } }

pub fn init() {
    if HC.get().is_some() { return }
    let Some(d) = pci::all().into_iter().find(|d| d.class == 0x0C0320) else { crate::kprintln!("usb: sem controlador EHCI"); return };
    let (b, dv, f) = (d.bus, d.dev, d.func);
    pci::write32(b, dv, f, 4, pci::read32(b, dv, f, 4) | 6); // memoria + bus master
    let bar = pci::read32(b, dv, f, 0x10);
    if bar & 1 != 0 || bar & !0xF == 0 { crate::kprintln!("usb: BAR do EHCI invalido"); return }
    let base = (bar & !0xF) as usize;
    let caplen = (r32(base) & 0xFF) as usize; let hcs = r32(base + 4); let hcc = r32(base + 8);
    let op = base + caplen;
    // posse do controlador (BIOS -> SO)
    let mut e = ((hcc >> 8) & 0xFF) as u8;
    while e >= 0x40 {
        let v = pci::read32(b, dv, f, e);
        if v & 0xFF == 1 {
            pci::write32(b, dv, f, e, v | 1 << 24);
            ok_until(1000, || pci::read32(b, dv, f, e) & (1 << 16) == 0);
            pci::write32(b, dv, f, e + 4, 0); // sem SMI do BIOS
            break;
        }
        e = ((v >> 8) & 0xFF) as u8;
    }
    w32(op + OP_CMD, r32(op + OP_CMD) & !1);
    if !ok_until(50, || r32(op + OP_STS) & 0x1000 != 0) { crate::kprintln!("usb: EHCI nao parou"); return }
    w32(op + OP_CMD, 2);
    if !ok_until(100, || r32(op + OP_CMD) & 2 == 0) { crate::kprintln!("usb: reset do EHCI falhou"); return }
    let blk = hal::dma_alloc(4096, 4096) as usize; let cmd = hal::dma_alloc(4096, 4096) as usize; let bounce = hal::dma_alloc(BOUNCE, 4096) as usize;
    if blk == 0 || cmd == 0 || bounce == 0 { crate::kprintln!("usb: sem memoria DMA"); return }
    // QH "cabeca" da lista assincrona: aponta para si mesmo, bit H, sobreposicao parada (halted)
    let h = blk + HEAD;
    unsafe {
        let q = h as *mut u32; wv(q, h as u32 | 2); wv(q.add(1), 1 << 15); wv(q.add(2), 1 << 30); wv(q.add(4), 1); wv(q.add(5), 1); wv(q.add(6), 0x40);
    }
    w32(op + OP_INTR, 0); w32(op + OP_DS, 0); w32(op + OP_ASYNC, h as u32);
    w32(op + OP_CMD, 1 | 1 << 5 | 8 << 16); // RS + async enable + limiar de 8 microquadros
    w32(op + OP_CFG, 1); // todas as portas para o EHCI
    ok_until(50, || r32(op + OP_STS) & 0x8000 != 0);
    let nports = (hcs & 0xF) as usize;
    if hcs & 0x10 != 0 { for p in 0..nports { w32(op + OP_PORT + 4 * p, r32(op + OP_PORT + 4 * p) & !0x2A | 1 << 12) } }
    wait_us(100_000);
    crate::kprintln!("usb: EHCI {:04x}:{:04x}, {} portas", d.vendor, d.device, nports);
    *HC.get() = Some(Hc { op, blk, cmd, bounce, devs: Vec::new(), ports: alloc::vec![0; nports.min(16)], tag: 0x1000 });
    poll();
}

type R<T> = Result<T, &'static str>;
impl Hc {
    fn qtd_p(&self, i: usize) -> usize { self.blk + QTD0 + i * 32 }
    unsafe fn put_qtd(&self, i: usize, next: u32, alt: u32, pid: u32, dt: bool, len: usize, buf: usize) {
        let p = self.qtd_p(i) as *mut u32; let _ = &p;
        wv(p, next); wv(p.add(1), alt);
        wv(p.add(2), (dt as u32) << 31 | (len as u32) << 16 | 3 << 10 | pid << 8 | 0x80);
        wv(p.add(3), buf as u32); for k in 1..5 { wv(p.add(3 + k), ((buf & !0xFFF) + k * 0x1000) as u32) }
    }
    fn doorbell(&self) { let o = self.op; w32(o + OP_CMD, r32(o + OP_CMD) | 1 << 6); ok_until(100, || r32(o + OP_STS) & 0x20 != 0); w32(o + OP_STS, 0x20) }
    /// Roda os `n` qTDs ja montados na QH do dispositivo (`addr`, endpoint `ep`).
    fn run(&mut self, addr: u8, ep: u8, maxp: u16, n: usize, ms: u64) -> R<()> {
        let (h, d) = (self.blk + HEAD, self.blk + DEVQ);
        unsafe {
            let q = d as *mut u32;
            wv(q, h as u32 | 2); wv(q.add(1), addr as u32 | (ep as u32) << 8 | 2 << 12 | 1 << 14 | (maxp as u32) << 16); wv(q.add(2), 1 << 30);
            wv(q.add(3), 0); wv(q.add(4), self.qtd_p(0) as u32); wv(q.add(5), 1); wv(q.add(6), 0); for k in 7..12 { wv(q.add(k), 0) }
            fence(SeqCst);
            wv(h as *mut u32, d as u32 | 2); // liga a QH na lista
            fence(SeqCst);
        }
        let last = self.qtd_p(n - 1) + 8;
        let done = ok_until(ms, || unsafe {
            let ov = rv((d + 24) as *const u32);
            rv(last as *const u32) & 0x80 == 0 || (ov & 0x80 == 0 && rv((d + 16) as *const u32) & 1 == 1) || ov & 0x40 != 0
        });
        unsafe { wv((self.blk + HEAD) as *mut u32, h as u32 | 2) } // desliga
        self.doorbell();
        if !done { return Err("USB: timeout") }
        for i in 0..n {
            let t = unsafe { rv((self.qtd_p(i) + 8) as *const u32) };
            if t & 0x40 != 0 { return Err("stall") }
            if t & 0x38 != 0 { return Err("USB: erro de transferencia") }
        }
        Ok(())
    }
    fn qrem(&self, i: usize) -> (bool, usize) { let t = unsafe { rv((self.qtd_p(i) + 8) as *const u32) }; (t & 0x80 == 0, (t >> 16 & 0x7FFF) as usize) }

    /// Transferencia de controle; dados em `cmd+CTL`. Devolve bytes recebidos/enviados.
    fn control(&mut self, addr: u8, s: [u8; 8], din: bool, len: usize) -> R<usize> {
        let c = self.cmd;
        unsafe { core::ptr::copy_nonoverlapping(s.as_ptr(), c as *mut u8, 8) }
        let n = if len > 0 { 3 } else { 2 };
        unsafe {
            let p = |i: usize| self.qtd_p(i) as u32;
            self.put_qtd(0, p(1), 1, 2, false, 8, c);
            if len > 0 { self.put_qtd(1, p(2), p(2), din as u32, true, len, c + CTL) }
            self.put_qtd(n - 1, 1, 1, if din && len > 0 { 0 } else { 1 }, true, 0, c);
        }
        self.run(addr, 0, 64, n, 1000)?;
        if len == 0 { return Ok(0) }
        let (ex, rem) = self.qrem(1); Ok(if ex { len - rem } else { 0 })
    }
    /// Bulk em `buf` (alinhado a 4 KiB se > 16 KiB). Atualiza o toggle de dados.
    fn bulk(&mut self, addr: u8, ep: u8, din: bool, maxp: u16, tog: &mut bool, buf: usize, len: usize) -> R<usize> {
        let n = ((len + 16383) / 16384).max(1); if n > MAXQ { return Err("USB: transferencia grande") }
        let mut dt = *tog; let mut planned = Vec::new();
        unsafe {
            for i in 0..n {
                let l = (len - i * 16384).min(16384); let nx = if i + 1 < n { self.qtd_p(i + 1) as u32 } else { 1 };
                self.put_qtd(i, nx, 1, din as u32, dt, l, buf + i * 16384);
                planned.push(l); let pk = if l == 0 { 1 } else { (l + maxp as usize - 1) / maxp as usize }; if pk & 1 == 1 { dt = !dt }
            }
        }
        let r = self.run(addr, ep & 0x0F, maxp, n, 5000);
        let (mut got, mut tg) = (0usize, *tog);
        for i in 0..n { let (ex, rem) = self.qrem(i); if !ex { break } let x = planned[i] - rem.min(planned[i]); got += x; let pk = if x == 0 { (planned[i] == 0) as usize } else { (x + maxp as usize - 1) / maxp as usize }; if pk & 1 == 1 { tg = !tg } }
        *tog = tg; r.map(|_| got)
    }
    fn clear_halt(&mut self, d: &mut Dev, ep: u8) { let _ = self.control(d.addr, up::clear_halt(ep), false, 0); if ep & 0x80 != 0 { d.tin = false } else { d.tout = false } }
    fn recover(&mut self, d: &mut Dev) { let _ = self.control(d.addr, up::bot_reset(d.msc.iface), false, 0); let (i, o) = (d.msc.bulk_in, d.msc.bulk_out); self.clear_halt(d, i); self.clear_halt(d, o) }

    /// Um comando SCSI completo (CBW, dados no `bounce`, CSW). Devolve bytes de dados.
    fn scsi_d(&mut self, d: &mut Dev, cdb: &[u8], din: bool, len: usize) -> R<usize> {
        self.tag = self.tag.wrapping_add(1); let tag = self.tag;
        let cbw = up::cbw(tag, len as u32, din, 0, cdb);
        unsafe { core::ptr::copy_nonoverlapping(cbw.as_ptr(), (self.cmd + 64) as *mut u8, up::CBW_LEN) }
        let (a, m, bo, bi) = (d.addr, d.msc, d.msc.bulk_out, d.msc.bulk_in);
        let mut tout = d.tout; let r = self.bulk(a, bo, false, m.out_max, &mut tout, self.cmd + 64, up::CBW_LEN); d.tout = tout;
        if let Err(e) = r { self.recover(d); return Err(e) }
        let mut got = 0;
        if len > 0 {
            let r = if din { let mut t = d.tin; let r = self.bulk(a, bi, true, m.in_max, &mut t, self.bounce, len); d.tin = t; r } else { let mut t = d.tout; let r = self.bulk(a, bo, false, m.out_max, &mut t, self.bounce, len); d.tout = t; r };
            match r { Ok(n) => got = n, Err("stall") => { let e = if din { bi } else { bo }; self.clear_halt(d, e) } Err(e) => { self.recover(d); return Err(e) } }
        }
        let mut csw = Err("USB");
        for _ in 0..2 {
            let mut t = d.tin; let r = self.bulk(a, bi, true, m.in_max, &mut t, self.cmd + 128, up::CSW_LEN); d.tin = t;
            match r { Ok(_) => { csw = Ok(()); break } Err("stall") => self.clear_halt(d, bi), Err(e) => { csw = Err(e); break } }
        }
        if let Err(e) = csw { self.recover(d); return Err(e) }
        let mut b = [0u8; 13]; unsafe { core::ptr::copy_nonoverlapping((self.cmd + 128) as *const u8, b.as_mut_ptr(), 13) }
        match up::parse_csw(&b, tag) { Ok(c) if c.status == 0 => Ok(got), Ok(c) if c.status == 1 => Err("erro SCSI"), Ok(_) | Err(_) => { self.recover(d); Err("USB: fase invalida") } }
    }
    fn scsi(&mut self, i: usize, cdb: &[u8], din: bool, len: usize) -> R<usize> {
        let mut d = self.devs[i].clone(); let r = self.scsi_d(&mut d, cdb, din, len);
        self.devs[i].tin = d.tin; self.devs[i].tout = d.tout; r
    }

    fn port(&self, p: usize) -> usize { self.op + OP_PORT + 4 * p }
    fn reset_port(&mut self, p: usize) -> bool {
        let a = self.port(p);
        w32(a, (r32(a) & !(0x2A | 4)) | 0x100); wait_us(60_000);
        w32(a, r32(a) & !(0x2A | 0x100)); ok_until(30, || r32(a) & 0x100 == 0); wait_us(10_000);
        if r32(a) & 4 != 0 { return true }
        w32(a, (r32(a) & !0x2A) | 1 << 13); false // nao e alta velocidade: entrega ao companheiro
    }
    /// Configura o RTL8188EUS e le a revisao do chip (prova que os registradores respondem).
    fn rtl8188eu(&mut self, p: usize, addr: u8, vid: u16, pid: u16, config: u8) {
        let lido = self.control(addr, up::set_config(config), false, 0).and_then(|_| { wait_us(5_000); self.control(addr, up::rtl_read(up::RTL_SYS_CFG, 4), true, 4) });
        let chip = match lido {
            Ok(4) => { let v = unsafe { rv((self.cmd + CTL) as *const u32) }; format!("chip corte {} (SYS_CFG {:08x})", up::rtl_cut(v), v) }
            Ok(_) => String::from("registrador incompleto"),
            Err(e) => format!("sem resposta: {}", e),
        };
        let addr_corte = if let Ok(4) = lido { Some((addr, unsafe { rv((self.cmd + CTL) as *const u32) } >> 12 & 15)) } else { None };
        *WIFI_DEV.get() = addr_corte;
        let s = format!("RTL8188EUS {:04x}:{:04x} na porta {}, {}", vid, pid, p, chip);
        crate::kprintln!("wifi: {}; radio ainda sem driver", s);
        *WIFI.get() = Some((p, s));
    }
    fn enumerate(&mut self, p: usize) -> Option<Dev> {
        if !self.reset_port(p) { crate::kprintln!("usb: porta {}: dispositivo lento/full-speed (sem driver UHCI/OHCI), ignorado", p); return None }
        let slot = self.devs.iter().position(|d| d.gone).unwrap_or(self.devs.len());
        let c = self.cmd;
        self.control(0, up::get_descriptor(up::DT_DEVICE, 0, 18), true, 18).ok()?;
        let mut dd = [0u8; 18]; unsafe { core::ptr::copy_nonoverlapping((c + CTL) as *const u8, dd.as_mut_ptr(), 18) }
        let dev = up::parse_device(&dd)?;
        // Uma porta raiz EHCI por dispositivo, inclusive os que não ocupam slot de disco.
        let addr = up::root_address(p)?;
        self.control(0, up::set_address(addr), false, 0).ok()?; wait_us(10_000);
        let n = self.control(addr, up::get_descriptor(up::DT_CONFIG, 0, 9), true, 9).ok()?; if n < 9 { return None }
        let total = unsafe { u16::from_le_bytes([*((c + CTL + 2) as *const u8), *((c + CTL + 3) as *const u8)]) as usize }.clamp(9, 1000);
        let n = self.control(addr, up::get_descriptor(up::DT_CONFIG, 0, total as u16), true, total).ok()?;
        let mut cfg = alloc::vec![0u8; n]; unsafe { core::ptr::copy_nonoverlapping((c + CTL) as *const u8, cfg.as_mut_ptr(), n) }
        if let Some(pipes) = up::rtl8821cu(dev.vid, dev.pid, &cfg) {
            let read = self.control(addr, up::set_config(cfg[5]), false, 0).and_then(|_| {
                wait_us(5_000);
                self.control(addr, up::rtl_read(up::RTL_SYS_CFG, 4), true, 4)
            });
            let mut info = format!("RTL8821CU 0bda:c811 porta {} RX {:02x} TX {:02x?}", p, pipes.rx, &pipes.tx[..pipes.count]);
            if let Ok(4) = read {
                let reg = unsafe { rv((c + CTL) as *const u32) };
                info += &format!(" SYS_CFG {:08x}", reg);
            } else { info += " SYS_CFG indisponivel"; }
            crate::kprintln!("wifi: {}", info);
            *CU.get() = Some((p, info));
            return None
        }
        if up::is_rtl8188eu(dev.vid, dev.pid) && cfg.len() > 5 { self.rtl8188eu(p, addr, dev.vid, dev.pid, cfg[5]); return None }
        if slot >= MAX_DEVS { return None }
        let Some(msc) = up::find_msc(&cfg) else { crate::kprintln!("usb: {:04x}:{:04x} nao e pendrive (so armazenamento em massa e suportado)", dev.vid, dev.pid); return None };
        self.control(addr, up::set_config(msc.config), false, 0).ok()?; wait_us(5_000);
        let mut d = Dev { port: p, addr, msc, tin: false, tout: false, blocks: 0, name: format!("{:04x}:{:04x}", dev.vid, dev.pid), gone: false, eject: false, sig: 0 };
        if self.devs.len() <= slot { self.devs.push(d.clone()) } else { self.devs[slot] = d.clone() }
        if let Ok(n) = self.scsi(slot, &up::inquiry(), true, 36) { let mut b = alloc::vec![0u8; n]; unsafe { core::ptr::copy_nonoverlapping(self.bounce as *const u8, b.as_mut_ptr(), n) } if let Some((_, _, s)) = up::parse_inquiry(&b) { if !s.is_empty() { d.name = s } } }
        let mut ready = false;
        for _ in 0..25 { if self.scsi(slot, &up::test_unit_ready(), true, 0).is_ok() { ready = true; break } let _ = self.scsi(slot, &up::request_sense(), true, 18); wait_us(200_000) }
        let cap = if ready { self.scsi(slot, &up::read_capacity10(), true, 8).ok().and_then(|_| { let mut b = [0u8; 8]; unsafe { core::ptr::copy_nonoverlapping(self.bounce as *const u8, b.as_mut_ptr(), 8) } up::parse_capacity(&b) }) } else { None };
        let Some((last, bs)) = cap else { crate::kprintln!("usb: {} sem midia/capacidade", d.name); self.devs[slot].gone = true; return None };
        if bs != 512 { crate::kprintln!("usb: {} com setor de {} B (so 512 B)", d.name, bs); self.devs[slot].gone = true; return None }
        d.blocks = last.wrapping_add(1);
        if self.devs.len() <= slot { self.devs.push(d.clone()) } else { self.devs[slot] = d.clone() }
        if self.scsi(slot, &up::read10(0, 1), true, 512).is_ok() { let mut s = [0u8; 4]; unsafe { core::ptr::copy_nonoverlapping((self.bounce + 440) as *const u8, s.as_mut_ptr(), 4) } self.devs[slot].sig = u32::from_le_bytes(s) }
        crate::kprintln!("usb: pendrive '{}' ({} MiB) na porta {} -> drive {:#x}", d.name, d.blocks as u64 / 2048, p, DRIVE0 as usize + slot);
        Some(self.devs[slot].clone())
    }
}

/// Examina as portas: conecta/desconecta. Devolve `true` se algo mudou (o chamador refaz a busca de volumes).
pub fn poll() -> bool {
    let Some(h) = HC.get().as_mut() else { return false };
    let mut ch = false;
    if BUSY.swap(true, SeqCst) { return false }
    for p in 0..h.ports.len() {
        let a = h.port(p); let sc = r32(a);
        if sc & 2 != 0 { w32(a, (sc & !0x2A) | 2) } // limpa CSC
        let con = r32(a) & 1 != 0;
        if !con && h.ports[p] != 0 {
            if CU.get().as_ref().is_some_and(|w| w.0 == p) { *CU.get() = None; }
            if WIFI.get().as_ref().map_or(false, |w| w.0 == p) { *WIFI.get() = None; *WIFI_DEV.get() = None; FW_OK.store(false, SeqCst); }
            if h.ports[p] >= 2 { let i = h.ports[p] as usize - 2; if let Some(d) = h.devs.get_mut(i) { d.gone = true; crate::kprintln!("usb: '{}' removido", d.name) } }
            h.ports[p] = 0; ch = true;
        } else if con && h.ports[p] == 0 {
            wait_us(100_000); // contato estavel antes do reset (debounce do USB 2.0)
            h.ports[p] = 1;
            for _ in 0..3 {
                if h.enumerate(p).is_some() { h.ports[p] = h.devs.iter().position(|d| d.port == p && !d.gone).unwrap_or(0) as u8 + 2; break }
                // reconhecido (Wi-Fi), lento (foi para o companheiro) ou desconectado: nao repete
                if CU.get().as_ref().is_some_and(|w| w.0 == p) || WIFI.get().as_ref().map_or(false, |w| w.0 == p) || r32(a) & (1 << 13) != 0 || r32(a) & 1 == 0 { break }
                wait_us(200_000);
            }
            ch = true;
        }
    }
    BUSY.store(false, SeqCst);
    ch
}

/// Indice do dispositivo adotado como disco de boot.
pub fn boot_idx() -> Option<usize> { BOOT.load(SeqCst).checked_sub(1) }
/// Estado das portas, para foto da tela quando o boot nativo falha.
pub fn diagnostico() {
    let Some(h) = HC.get().as_ref() else { return };
    for p in 0..h.ports.len() { crate::kprintln!("usb: porta {} PORTSC {:08x} estado {}", p, r32(h.port(p)), h.ports[p]) }
    crate::kprintln!("usb: {} disco(s) enumerado(s), STS {:08x}", h.devs.len(), r32(h.op + OP_STS));
}
pub fn slots() -> usize { HC.get().as_ref().map_or(0, |h| h.devs.len()) }
/// (presente, setores, assinatura MBR) do dispositivo `i`.
pub fn info(i: usize) -> Option<(u32, u32)> { HC.get().as_ref().and_then(|h| h.devs.get(i)).filter(|d| !d.gone && !d.eject).map(|d| (d.blocks, d.sig)) }

fn travado<T>(f: impl FnOnce() -> Result<T, u8>) -> Result<T, u8> {
    if BUSY.swap(true, SeqCst) { return Err(0xAA) }
    let r = f(); BUSY.store(false, SeqCst); r
}
pub fn read(i: usize, lba: u64, out: &mut [u8]) -> Result<(), u8> { travado(|| read_cru(i, lba, out)) }
pub fn write(i: usize, lba: u64, data: &[u8]) -> Result<(), u8> { travado(|| write_cru(i, lba, data)) }
fn read_cru(i: usize, lba: u64, out: &mut [u8]) -> Result<(), u8> {
    let h = HC.get().as_mut().ok_or(1u8)?; let d = h.devs.get(i).filter(|d| !d.gone).ok_or(1u8)?;
    let (n, blocks) = ((out.len() / 512) as u64, d.blocks as u64); if lba + n > blocks { return Err(2) }
    for (l, k) in up::chunks(lba as u32, n as u32, MAX_SECT as u32) {
        let len = k as usize * 512; let off = (l as u64 - lba) as usize * 512;
        let mut ok = false;
        for _ in 0..3 { if h.scsi(i, &up::read10(l, k), true, len).map_or(false, |g| g == len) { ok = true; break } }
        if !ok { return Err(3) }
        unsafe { core::ptr::copy_nonoverlapping(h.bounce as *const u8, out[off..off + len].as_mut_ptr(), len) }
    }
    Ok(())
}
fn write_cru(i: usize, lba: u64, data: &[u8]) -> Result<(), u8> {
    let h = HC.get().as_mut().ok_or(1u8)?; let d = h.devs.get(i).filter(|d| !d.gone).ok_or(1u8)?;
    let (n, blocks) = ((data.len() / 512) as u64, d.blocks as u64); if lba + n > blocks { return Err(2) }
    for (l, k) in up::chunks(lba as u32, n as u32, MAX_SECT as u32) {
        let len = k as usize * 512; let off = (l as u64 - lba) as usize * 512;
        unsafe { core::ptr::copy_nonoverlapping(data[off..off + len].as_ptr(), h.bounce as *mut u8, len) }
        let mut ok = false;
        for _ in 0..3 { if h.scsi(i, &up::write10(l, k), false, len).is_ok() { ok = true; break } }
        if !ok { return Err(3) }
    }
    Ok(())
}
/// SYNCHRONIZE CACHE: chamado depois de cada operacao de escrita.
pub fn sync(i: usize) -> Result<(), u8> { travado(|| { let h = HC.get().as_mut().ok_or(1u8)?; let _ = h.scsi(i, &up::sync_cache10(), true, 0); Ok(()) }) }
/// Ejecao segura: sync + START STOP UNIT; o dispositivo deixa de aparecer ate ser desplugado e plugado de novo.
pub fn eject(i: usize) -> Result<(), u8> {
    if BOOT.load(SeqCst) == i + 1 { return Err(1) } // nunca ejeta o disco de boot
    travado(|| { let h = HC.get().as_mut().ok_or(1u8)?; if i >= h.devs.len() { return Err(1) }
    let _ = h.scsi(i, &up::sync_cache10(), true, 0); let _ = h.scsi(i, &up::eject(), true, 0); h.devs[i].eject = true; Ok(()) })
}
