//! RTL8139 clássico, por portas de E/S. O timer do Ferrix faz polling.
//! Referência de registradores: RTL8139C e Linux 8139too.c. Sem modo C+.
use crate::{
    arch::{inb, inl, outb, outl, outw},
    hal,
    kapi::PciDev,
    kmod::{Kind, Module, PciMatch},
    kmodule, net, pci,
};
use alloc::{boxed::Box, format, string::String};
use core::{
    ptr,
    sync::atomic::{fence, Ordering},
};
const RX: usize = 8192;
const FRAME: usize = 1600;
const TX: usize = RX + 2048; // WRAP deixa o último quadro avançar além do anel
struct Card {
    base: u16,
    buf: *mut u8,
    rx: usize,
    tx: u16,
    mac: [u8; 6],
}
// A memória DMA pertence à placa durante a vida do kernel, serializada por NET.
unsafe impl Send for Card {}
impl net::Nic for Card {
    fn mac(&self) -> [u8; 6] {
        self.mac
    }
    fn link(&mut self) -> Option<bool> {
        Some(unsafe { inb(self.base + 0x58) } & 4 == 0)
    }
    fn send(&mut self, f: &[u8]) {
        if f.len() > 1514 {
            return;
        }
        let reg = self.base + 0x10 + self.tx * 4;
        unsafe {
            if inl(reg) & 0x2000 == 0 {
                return;
            }
            let p = self.buf.add(TX + self.tx as usize * FRAME);
            ptr::copy_nonoverlapping(f.as_ptr(), p, f.len());
            let n = f.len().max(60);
            ptr::write_bytes(p.add(f.len()), 0, n - f.len());
            fence(Ordering::Release);
            outl(reg, 0x80000 | n as u32);
        }
        self.tx = (self.tx + 1) & 3;
    }
    fn recv(&mut self, out: &mut [u8]) -> Option<usize> {
        let b = self.base;
        unsafe {
            if inb(b + 0x37) & 1 != 0 {
                return None;
            }
            let p = self.buf.add(self.rx);
            let header = ptr::read_volatile(p.cast::<u32>());
            fence(Ordering::Acquire);
            let n = (header >> 16) as usize;
            if n == 0xfff0 {
                return None;
            }
            if !(4..=1522).contains(&n) {
                // Perda de sincronia: descartar até a posição atual do produtor.
                self.rx = (crate::arch::inw(b + 0x3a) as usize) & (RX - 4);
            } else {
                self.rx = (self.rx + n + 7) & (RX - 4);
            }
            let ok = (18..=1522).contains(&n) && header & 0x3f == 1 && n - 4 <= out.len();
            if ok {
                ptr::copy_nonoverlapping(p.add(4), out.as_mut_ptr(), n - 4)
            }
            fence(Ordering::Release);
            outw(b + 0x38, (self.rx as u16).wrapping_sub(16));
            outw(b + 0x3e, 0x53);
            if ok {
                Some(n - 4)
            } else {
                None
            }
        }
    }
}
fn init(d: Option<PciDev>) -> Result<String, String> {
    let d = d.ok_or("sem dispositivo")?;
    let bar = pci::read32(d.bus, d.dev, d.func, 0x10);
    if bar & 0xff != 1 || !(0x101..=0xff01).contains(&bar) {
        return Err("BAR0 de E/S invalido".into());
    }
    let b = (bar & !3) as u16;
    let cmd = pci::read32(d.bus, d.dev, d.func, 4) & 0xffff;
    pci::write32(d.bus, d.dev, d.func, 4, cmd | 1);
    let mut mac = [0; 6];
    let buf = unsafe {
        outb(b + 0x52, 0);
        outb(b + 0x37, 0x10);
        for _ in 0..10000 {
            if inb(b + 0x37) & 0x10 == 0 {
                break;
            }
            crate::arch::io_wait()
        }
        if inb(b + 0x37) & 0x10 != 0 {
            return Err("timeout no reset RTL8139".into());
        }
        for (i, v) in mac.iter_mut().enumerate() {
            *v = inb(b + i as u16)
        }
        if mac == [0; 6] || mac[0] & 1 != 0 {
            return Err("MAC invalido".into());
        }
        let buf = hal::dma_alloc(TX + 4 * FRAME, 256);
        if buf.is_null() {
            return Err("sem memoria DMA".into());
        }
        outw(b + 0x3c, 0);
        outl(b + 0x30, buf as u32);
        for i in 0..4 {
            outl(b + 0x20 + i * 4, buf.add(TX + i as usize * FRAME) as u32)
        }
        pci::write32(d.bus, d.dev, d.func, 4, cmd | 5);
        outb(b + 0x37, 0x0c);
        outl(b + 0x40, 0x03000600);
        outl(b + 0x44, 0xe78a); // 8 KiB, WRAP, unicast local e broadcast
        buf
    };
    net::attach(Box::new(Card {
        base: b,
        buf,
        rx: 0,
        tx: 0,
        mac,
    }));
    Ok(format!("RTL8139 E/S {b:#x} MAC {mac:02x?}"))
}
kmodule!(
    RTL8139,
    Module {
        name: "rtl8139",
        kind: Kind::Misc,
        prio: 22,
        pci: &[PciMatch {
            vendor: 0x10ec,
            device: 0x8139,
            class: 0x0200
        }],
        init,
        test: None
    }
);
