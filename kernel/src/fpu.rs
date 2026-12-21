//! FPU/MMX/SSE por tarefa, de forma preguicosa: o userland pode usar SSE2 (j2me no C7-M) sem corromper o estado de outra tarefa.
//! A troca de tarefa so liga CR0.TS; o primeiro uso de FPU/SSE gera #NM (vetor 7) e `nm` salva o estado do dono anterior (fxsave) e carrega o da tarefa atual (fxrstor).
//! Sem FXSR+SSE na CPU nada muda (TS nunca e ligado). `/proc/fpu` diz "sse2" quando o userland pode usar SSE2.
use crate::arch;
use alloc::{boxed::Box, format, string::String, vec::Vec};
use core::arch::asm;
use core::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};

const NONE: u32 = u32::MAX;
static ON: AtomicU8 = AtomicU8::new(0);   // 0 nao iniciado, 1 ligado, 2 CPU sem FXSR/SSE
static SSE2: AtomicU8 = AtomicU8::new(0);
static OWNER: AtomicU32 = AtomicU32::new(NONE); // tid cujo estado esta nos registradores agora
struct Area { tid: u32, buf: Box<[u8; 528]> }   // 512 B do fxsave + folga para alinhar em 16
static mut AREAS: Vec<Area> = Vec::new();
fn areas() -> &'static mut Vec<Area> { unsafe { &mut *core::ptr::addr_of_mut!(AREAS) } }
fn alinhado(b: &mut [u8; 528]) -> *mut u8 { let p = b.as_mut_ptr(); unsafe { p.add((16 - (p as usize & 15)) & 15) } }

/// Chamar depois de `task::init()`. Liga CR4.OSFXSR/OSXMMEXCPT e deixa TS ligado (primeiro uso gera #NM).
pub fn init() {
    let r = unsafe { core::arch::x86::__cpuid(1) };
    if r.edx & (1 << 24) == 0 || r.edx & (1 << 25) == 0 { ON.store(2, Relaxed); return } // precisa de FXSR e SSE
    unsafe {
        let mut cr4: u32; asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack));
        cr4 |= (1 << 9) | (1 << 10); asm!("mov cr4, {}", in(reg) cr4, options(nostack));
    }
    arch::set_cr0((arch::cr0() & !(1 << 2)) | (1 << 1) | (1 << 3)); // EM=0, MP=1, TS=1
    SSE2.store((r.edx >> 26 & 1) as u8, Relaxed);
    ON.store(1, Relaxed);
}

/// Antes de trocar para a tarefa `tid` (IRQ desligada): se ela ja e a dona dos registradores, libera; senao liga TS.
pub fn switching_to(tid: u32) {
    if ON.load(Relaxed) != 1 { return }
    if OWNER.load(Relaxed) == tid { unsafe { asm!("clts", options(nomem, nostack)) } } else { arch::set_cr0(arch::cr0() | (1 << 3)) }
}

/// #NM: a tarefa atual usou FPU/SSE com TS ligado.
pub fn nm() {
    unsafe { asm!("clts", options(nomem, nostack)) }
    if ON.load(Relaxed) != 1 { return }
    let me = crate::task::cur().tid; let own = OWNER.load(Relaxed);
    if own == me { return }
    let a = areas();
    if own != NONE && crate::task::exists(own) {
        if let Some(x) = a.iter_mut().find(|x| x.tid == own) { let p = alinhado(&mut x.buf); unsafe { asm!("fxsave [{}]", in(reg) p, options(nostack)) } }
    }
    let i = match a.iter().position(|x| x.tid == me) {
        Some(i) => i,
        None => { // estado inicial: FCW 0x037F, MXCSR 0x1F80, resto zero (nao vaza registradores de outra tarefa)
            let mut b = Box::new([0u8; 528]); let p = alinhado(&mut b);
            unsafe { *(p as *mut u16) = 0x037F; *(p.add(24) as *mut u32) = 0x1F80 }
            a.push(Area { tid: me, buf: b }); a.len() - 1
        }
    };
    let p = alinhado(&mut a[i].buf); unsafe { asm!("fxrstor [{}]", in(reg) p, options(nostack)) }
    OWNER.store(me, Relaxed);
    if a.len() > 8 { a.retain(|x| x.tid == me || crate::task::exists(x.tid)) } // descarta estados de tarefas que ja sairam
}

pub fn proc() -> String { format!("{}\n", if ON.load(Relaxed) == 1 && SSE2.load(Relaxed) == 1 { "sse2" } else { "nenhum" }) }
