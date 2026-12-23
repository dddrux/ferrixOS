//! PCI ivshmem-plain da VM dedicada. Somente uma requisicao em voo.
//! Nao mapeia memoria PCI no processo nem aceita offsets do usuario.
use super::{put, uread, EFAULT, EINVAL};
use core::sync::atomic::{fence, Ordering};
const MAGIC: u32 = 0x31575846;
const FRAME: usize = 640 * 352 * 4;
pub fn transfer(ticket: u32, buf: u32, n: u32) -> i32 {
    use crate::pci;
    let Some(dev) = pci::find(0x1af4, 0x1110, 0xffff) else {
        return -19;
    };
    let read = |off| pci::read32(dev.bus, dev.dev, dev.func, off);
    let bar = read(0x18);
    let base = bar & !15;
    if read(4) & 2 == 0
        || bar & 7 != 4
        || read(0x1c) != 0
        || !(0xc0000000..=0xff700000).contains(&base)
        || base & 0xfffff != 0
    {
        return -19;
    }
    let p = base as *mut u32;
    // BAR2 reservado pela VM (1 MiB). Publicacao e conclusao usam contador de 31 bits.
    unsafe {
        if p.read_volatile() != MAGIC {
            return -19;
        }
        let sent = p.add(1).read_volatile();
        let done = p.add(2).read_volatile();
        if ticket == 0 {
            if n == 0 || n > 520 {
                return EINVAL;
            }
            if sent != done {
                return -16;
            }
            let msg = match uread(buf, n) {
                Ok(v) => v,
                Err(e) => return e,
            };
            for (i, b) in msg.iter().enumerate() {
                (p.cast::<u8>()).add(64 + i).write_volatile(*b)
            }
            p.add(3).write_volatile(n);
            let next = (sent.wrapping_add(1) & 0x7fffffff).max(1);
            fence(Ordering::Release);
            p.add(1).write_volatile(next);
            return next as i32;
        }
        if ticket != sent || n != FRAME as u32 + 512 {
            return EINVAL;
        }
        if sent != done {
            return 0;
        }
        fence(Ordering::Acquire);
        let len = p.add(4).read_volatile();
        if len == 0 || len > 512 {
            return -5;
        }
        // Nenhum dado vindo do host e interpretado como endereco ou tamanho de copia.
        let mut tmp = [0u32; 256];
        for i in 0..(FRAME / 1024 + 1) {
            let (off, at, size) = if i == 0 {
                (1024, 0, 512)
            } else {
                (4096 + (i - 1) * 1024, 512 + (i - 1) * 1024, 1024)
            };
            for k in 0..size / 4 {
                tmp[k] = p.add(off / 4 + k).read_volatile()
            }
            let Some(dst) = buf.checked_add(at as u32) else {
                return EFAULT;
            };
            if put(dst, core::slice::from_raw_parts(tmp.as_ptr().cast(), size)) != 0 {
                return EFAULT;
            }
        }
        len as i32
    }
}
