//! GDT propria (ring 0/3 planos) + TSS. Seletores: 0x08 codigo K, 0x10 dados K, 0x18 codigo U, 0x20 dados U, 0x28 TSS.
use core::arch::asm;
use core::mem::size_of;
use core::ptr::addr_of;

#[repr(C, packed)] struct Ptr { limit: u16, base: u32 }
#[repr(C)] struct Tss { prev: u32, esp0: u32, ss0: u32, rest: [u32; 22], iomap: u16, _pad: u16 }
static mut TSS: Tss = Tss { prev: 0, esp0: 0, ss0: 0x10, rest: [0; 22], iomap: size_of::<Tss>() as u16, _pad: 0 };
static mut GDT: [u64; 9] = [0; 9];

const fn seg(access: u64, flags: u64) -> u64 { 0xFFFF | (access << 40) | (0xF << 48) | (flags << 52) }

extern "C" { static kstack_top: u8; }

pub fn init() {
    unsafe {
        let tss = addr_of!(TSS) as u64;
        let lim = (size_of::<Tss>() - 1) as u64;
        GDT[1] = seg(0x9A, 0xC); GDT[2] = seg(0x92, 0xC); GDT[3] = seg(0xFA, 0xC); GDT[4] = seg(0xF2, 0xC);
        GDT[5] = (lim & 0xFFFF) | ((tss & 0xFFFFFF) << 16) | (0x89u64 << 40) | (((lim >> 16) & 0xF) << 48) | ((tss >> 24) << 56);
        TSS.esp0 = addr_of!(kstack_top) as u32;
        let p = Ptr { limit: (size_of::<[u64; 9]>() - 1) as u16, base: addr_of!(GDT) as u32 };
        asm!(
            "lgdt ({p})", "ljmp $0x08, $2f", "2:",
            "movw $0x10, %ax", "movw %ax, %ds", "movw %ax, %es", "movw %ax, %fs", "movw %ax, %gs", "movw %ax, %ss",
            "movw $0x28, %ax", "ltr %ax",
            p = in(reg) addr_of!(p), out("ax") _, options(att_syntax, nostack)
        );
    }
}
#[allow(dead_code)]
/// Pilha usada quando um processo de usuario (ring 3) entra no kernel.
pub fn set_kernel_stack(esp0: u32) { unsafe { TSS.esp0 = esp0 } }

/// Instala o descritor TLS (selector 0x33 = indice 6, ring 3) do processo que vai rodar; 0 = nenhum.
pub fn set_tls(d: u64) { unsafe { GDT[6] = d } }
/// Segmento de dados ring 3 para `set_thread_area`/`CLONE_SETTLS`.
pub fn make_tls(base: u32, limit: u32, pages: bool) -> u64 {
    let f: u64 = if pages { 0xC } else { 0x4 };
    (limit as u64 & 0xFFFF) | ((base as u64 & 0xFF_FFFF) << 16) | (0xF3u64 << 40) | (((limit as u64 >> 16) & 0xF) << 48) | (f << 52) | ((base as u64 >> 24) << 56)
}
