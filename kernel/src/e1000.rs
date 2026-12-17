//! Intel e1000 (8086:100e), a placa padrao do QEMU. Serve para testar a pilha de rede inteira sem o HP 2133.
use crate::{hal, kmodule, kapi::PciDev, kmod::{Kind, Module, PciMatch}, net};
use alloc::{boxed::Box, format, string::String};
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
const N: usize = 16;
#[repr(C)] #[derive(Clone, Copy)] struct Rx { addr: u64, len: u16, csum: u16, status: u8, err: u8, sp: u16 }
#[repr(C)] #[derive(Clone, Copy)] struct Tx { addr: u64, len: u16, cso: u8, cmd: u8, sta: u8, css: u8, sp: u16 }
#[repr(C, align(128))] struct Rings { rx: [Rx; N], tx: [Tx; N], rxb: [[u8; 2048]; N], txb: [[u8; 1600]; N] }
struct E1000 { m: *mut u8, r: *mut Rings, rx: usize, tx: usize, mac: [u8; 6] }
unsafe impl Send for E1000 {}
impl E1000 {
    fn rd(&self, o: usize) -> u32 { unsafe { read_volatile(self.m.add(o) as *const u32) } }
    fn wr(&self, o: usize, v: u32) { unsafe { write_volatile(self.m.add(o) as *mut u32, v) } }
}
impl net::Nic for E1000 {
    fn mac(&self) -> [u8; 6] { self.mac }
    fn link(&mut self) -> Option<bool> { Some(self.rd(8) & 2 != 0) }
    fn send(&mut self, f: &[u8]) {
        if f.len() > 1600 { return }
        let i = self.tx;
        unsafe {
            let d = addr_of_mut!((*self.r).tx[i]);
            if read_volatile(d).cmd != 0 && read_volatile(d).sta & 1 == 0 { return }     // anel cheio
            let b = addr_of_mut!((*self.r).txb[i]) as *mut u8;
            core::ptr::copy_nonoverlapping(f.as_ptr(), b, f.len());
            write_volatile(d, Tx { addr: b as usize as u64, len: f.len() as u16, cso: 0, cmd: 0x0B, sta: 0, css: 0, sp: 0 });
        }
        self.tx = (i + 1) % N; self.wr(0x3818, self.tx as u32);
    }
    fn recv(&mut self, out: &mut [u8]) -> Option<usize> {
        let i = self.rx;
        unsafe {
            let d = addr_of_mut!((*self.r).rx[i]); let mut v = read_volatile(d);
            if v.status & 1 == 0 { return None }
            let n = (v.len as usize).min(out.len()).min(2048);
            core::ptr::copy_nonoverlapping(addr_of_mut!((*self.r).rxb[i]) as *const u8, out.as_mut_ptr(), n);
            v.status = 0; write_volatile(d, v);
            self.rx = (i + 1) % N; self.wr(0x2818, i as u32);
            Some(n)
        }
    }
}
fn init(d: Option<PciDev>) -> Result<String, String> {
    let d = d.ok_or("sem dispositivo")?;
    let bar = crate::pci::read32(d.bus, d.dev, d.func, 0x10);
    if bar & 1 != 0 || bar & !0xF == 0 { return Err("e1000: BAR0 invalido".into()) }
    let cmd = crate::pci::read32(d.bus, d.dev, d.func, 4);
    crate::pci::write32(d.bus, d.dev, d.func, 4, (cmd & 0xFFFF) | 6);
    let r = hal::dma_alloc(core::mem::size_of::<Rings>(), 128) as *mut Rings;
    if r.is_null() { return Err("e1000: sem memoria".into()) }
    let mut e = E1000 { m: (bar & !0xF) as usize as *mut u8, r, rx: 0, tx: 0, mac: [0; 6] };
    e.wr(0xD8, !0);                                   // sem interrupcoes
    let (lo, hi) = (e.rd(0x5400).to_le_bytes(), e.rd(0x5404).to_le_bytes());
    e.mac = [lo[0], lo[1], lo[2], lo[3], hi[0], hi[1]];
    unsafe {
        for i in 0..N { (*r).rx[i].addr = addr_of_mut!((*r).rxb[i]) as usize as u64; }
        for (o, v) in [(0x2800, addr_of_mut!((*r).rx) as usize as u32), (0x2804, 0), (0x2808, (N * 16) as u32), (0x2810, 0), (0x2818, N as u32 - 1),
                       (0x3800, addr_of_mut!((*r).tx) as usize as u32), (0x3804, 0), (0x3808, (N * 16) as u32), (0x3810, 0), (0x3818, 0)] { e.wr(o, v) }
    }
    e.wr(0, e.rd(0) | 0x40); e.wr(0x100, 0x0400_8002); e.wr(0x400, 0x0A);
    let m = e.mac;
    net::attach(Box::new(e));
    Ok(format!("e1000 mac {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}", m[0], m[1], m[2], m[3], m[4], m[5]))
}
kmodule!(E1000_MOD, Module { name: "e1000", kind: Kind::Misc, prio: 21, pci: &[PciMatch { vendor: 0x8086, device: 0x100E, class: 0xFFFF }], init, test: None });
