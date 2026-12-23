//! Acesso somente de leitura ao PCI legado, funções 0..7, segmento zero.
use super::ports::{inl, outl};
#[cfg(target_arch = "x86")]
use core::arch::x86::__cpuid;
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::__cpuid;
use core::fmt::Write;

fn read(bus: u8, dev: u8, func: u8, off: u8) -> u32 {
    let addr =
        0x80000000 | (bus as u32) << 16 | (dev as u32) << 11 | (func as u32) << 8 | off as u32;
    unsafe {
        outl(0xcf8, addr);
        inl(0xcfc)
    }
}
pub fn devices(w: &mut impl Write, filter: &str) {
    let mut count = 0;
    for b in 0..=255 {
        for d in 0..32 {
            let id = read(b, d, 0, 0);
            if id as u16 == 0xffff {
                continue;
            }
            let n = if read(b, d, 0, 12) & 0x800000 != 0 {
                8
            } else {
                1
            };
            for f in 0..n {
                let id = if f == 0 { id } else { read(b, d, f, 0) };
                if id as u16 == 0xffff {
                    continue;
                }
                let class = read(b, d, f, 8) >> 8;
                let matched = match filter {
                    "lsusb" => class >> 8 == 0x0c03,
                    "lsblk" => class >> 16 == 1,
                    "lsnet" => class >> 16 == 2,
                    _ => true,
                };
                if matched {
                    let _ = writeln!(
                        w,
                        "{b:02x}:{d:02x}.{f} {:04x}:{:04x} {:06x} {:?}",
                        id as u16,
                        id >> 16,
                        class,
                        kcore::hwdb::generic_for(class)
                    );
                    count += 1;
                }
            }
        }
    }
    let _ = writeln!(w, "Controladores PCI: {count}");
}
pub fn cpu(w: &mut impl Write) {
    let cpu = __cpuid(0);
    let mut id = [0u8; 12];
    for (dst, src) in id.chunks_exact_mut(4).zip([cpu.ebx, cpu.edx, cpu.ecx]) {
        dst.copy_from_slice(&src.to_le_bytes())
    }
    let _ = writeln!(w, "CPU {}", core::str::from_utf8(&id).unwrap_or("?"));
    if cpu.eax >= 1 {
        let c = __cpuid(1);
        let _ = writeln!(
            w,
            "assinatura {:08x} SSE2={} SSE3={} APIC={}",
            c.eax,
            c.edx >> 26 & 1,
            c.ecx & 1,
            c.edx >> 9 & 1
        );
    }
}
