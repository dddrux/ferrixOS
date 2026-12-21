//! IDT, stubs de interrupcao (stubs.S) e despacho: excecoes 0..31 e IRQs 32..47.
use crate::{arch, kprintln};
use core::arch::{asm, global_asm};
use core::ptr::addr_of;
use core::sync::atomic::{AtomicU32, Ordering};

global_asm!(include_str!("stubs.S"), options(att_syntax));
global_asm!(".global isr128\nisr128:\n pushl $0\n pushl $128\n jmp isr_common", options(att_syntax));
extern "C" { static isr_table: [u32; 48]; fn isr128(); }

/// Layout empilhado pelos stubs (do endereco mais baixo para o mais alto). `esp`/`ss` so existem se veio de ring 3.
#[repr(C)] #[derive(Debug, Clone, Copy)]
pub struct TrapFrame { pub gs: u32, pub fs: u32, pub es: u32, pub ds: u32, pub edi: u32, pub esi: u32, pub ebp: u32, pub esp_k: u32,
    pub ebx: u32, pub edx: u32, pub ecx: u32, pub eax: u32, pub vector: u32, pub err: u32, pub eip: u32, pub cs: u32, pub eflags: u32 }

#[repr(C, packed)] #[derive(Clone, Copy)] struct Gate { lo: u16, sel: u16, zero: u8, flags: u8, hi: u16 }
static mut IDT: [Gate; 256] = [Gate { lo: 0, sel: 0, zero: 0, flags: 0, hi: 0 }; 256];
#[repr(C, packed)] struct Ptr { limit: u16, base: u32 }

pub static BREAKPOINTS: AtomicU32 = AtomicU32::new(0);
const ZERO: AtomicU32 = AtomicU32::new(0);
static IRQ_HANDLERS: [AtomicU32; 16] = [ZERO; 16];

fn set_gate(v: usize, handler: u32, flags: u8) {
    unsafe { IDT[v] = Gate { lo: handler as u16, sel: 0x08, zero: 0, flags, hi: (handler >> 16) as u16 } }
}
pub fn init() {
    unsafe {
        for v in 0..48 { set_gate(v, isr_table[v], 0x8E) }
        set_gate(0x80, isr128 as *const () as u32, 0xEE);                  // int 0x80: DPL 3
        let p = Ptr { limit: (256 * 8 - 1) as u16, base: addr_of!(IDT) as u32 };
        asm!("lidt [{}]", in(reg) addr_of!(p), options(nostack));
    }
}
/// Registra a funcao chamada a cada IRQ `irq` (0..15). O EOI e enviado pelo despacho.
pub fn set_irq_handler(irq: usize, f: fn()) { IRQ_HANDLERS[irq].store(f as usize as u32, Ordering::SeqCst) }

const NAMES: [&str; 20] = ["divisao por zero", "debug", "NMI", "breakpoint", "overflow", "bound", "opcode invalido", "FPU indisponivel",
    "double fault", "coprocessador", "TSS invalido", "segmento ausente", "falha de pilha", "protecao geral (#GP)", "page fault (#PF)", "reservado",
    "erro de FPU", "alinhamento", "machine check", "SIMD"];

fn dump(f: &TrapFrame, v: u32) -> ! {
    kprintln!("\n*** EXCECAO {}: {} ***", v, NAMES.get(v as usize).copied().unwrap_or("?"));
    kprintln!("eip={:08x} cs={:04x} eflags={:08x} err={:08x}", f.eip, f.cs, f.eflags, f.err);
    kprintln!("eax={:08x} ebx={:08x} ecx={:08x} edx={:08x}", f.eax, f.ebx, f.ecx, f.edx);
    kprintln!("esi={:08x} edi={:08x} ebp={:08x}", f.esi, f.edi, f.ebp);
    if v == 14 { kprintln!("cr2={:08x}", arch::cr2()) }
    // Falha no kernel: grava no log do pendrive antes de parar (a guarda evita laco se a gravacao tambem falhar).
    static IN_DUMP: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    if !IN_DUMP.swap(true, core::sync::atomic::Ordering::SeqCst) {
        crate::klog::event("kernel-falha", format_args!("excecao {} eip={:08x} err={:08x} cr2={:08x} tarefa={}", v, f.eip, f.err, arch::cr2(), crate::task::cur().name));
        crate::klog::flush_quiet();
        kprintln!("Log gravado no FERRIX.LOG. Reinicie o computador.");
    }
    crate::testexit::fail()
}

#[no_mangle] pub extern "C" fn isr_dispatch(f: *mut TrapFrame) {
    let f = unsafe { &mut *f };
    let user = f.cs & 3 == 3;
    match f.vector {
        3 => { BREAKPOINTS.fetch_add(1, Ordering::SeqCst); }
        14 => {
            let va = arch::cr2();
            if user { if !crate::paging::user_fault(va, f.err & 2 != 0) { crate::task::fatal(11, f, "page fault") } }
            else if !crate::paging::kernel_fault(va) { dump(f, 14) }
        }
        7 => crate::fpu::nm(),
        0x80 => crate::syscall::dispatch(f),
        v @ 0..=31 => { if user { crate::task::fatal(match v { 0 | 16 | 19 => 8, 6 => 4, 3 => 5, _ => 11 }, f, NAMES.get(v as usize).copied().unwrap_or("?")) } else { dump(f, v) } }
        v => {
            let irq = (v - 32) as usize;
            let h = IRQ_HANDLERS[irq].load(Ordering::SeqCst);
            if h != 0 { let func: fn() = unsafe { core::mem::transmute(h as usize) }; func(); }
            crate::pic::eoi(irq as u8);
            if irq == 0 && user { crate::task::tick() }
        }
    }
}
