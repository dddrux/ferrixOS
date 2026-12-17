//! INT 13h do BIOS a partir do modo protegido: um "thunk" em assembly volta ao modo real, chama a BIOS e retorna.
//! E o unico jeito de falar com o pendrive sem driver USB (a BIOS ja o expoe como disco, que e como o boot le o kernel).
//! Memoria baixa usada (livre depois do boot; o E820 fica em 0x500 e o setor de boot em 0x7C00, intocado):
//!   0x8000..0x10000 buffer grande (64 setores, ver BIG) | 0x4000..0x6000 buffer de transferencia (16 setores) | 0x6000 codigo do thunk | 0x6800.. controle | pilha real ate 0x6F00.
use core::arch::global_asm;
use core::ptr::{copy_nonoverlapping, read_volatile, write_volatile};
use crate::{arch, pic};

const THUNK: usize = 0x6000;
const BOUNCE: usize = 0x4000;
pub const BOUNCE_SECTORS: usize = 16;
// Buffer grande (0x8000..0x10000, livre: o kernel comeca em 0x10000): ate 64 setores por INT 13h em vez de 16 = menos chamadas por MB.
// Se a BIOS recusar, `MAXSEC` cai para 32 e depois volta ao buffer pequeno (0x4000, 16 setores).
const BIG: usize = 0x8000;
static MAXSEC: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(64);
// Controle (os mesmos enderecos estao escritos a mao no assembly abaixo).
const DAP: usize = 0x6800;     // 16 bytes
const IDT_REAL: usize = 0x6824; // limite 0x3FF, base 0
const GDT_T: usize = 0x6840;   // 5 descritores
const GDT_T_DESC: usize = 0x6868;
const REGS: usize = 0x6880;    // eax ebx ecx edx esi edi (u32), es (u16) em +24, flags de saida em +28

global_asm!(r#"
.section .rodata.fxthunk, "a"
.global fx_thunk_start
.global fx_thunk_end
fx_thunk_start:
.code32
    pushal
    pushfl
    cli
    movl %esp, 0x6810
    sgdt 0x6814
    sidt 0x681C
    movl %cr0, %eax
    movl %eax, 0x6834
    lgdt 0x6868
    ljmp $0x08, $(0x6000 + (p16 - fx_thunk_start))
.code16
p16:
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    movl %cr0, %eax
    andl $0x7FFFFFFE, %eax
    movl %eax, %cr0
    ljmp $0x0000, $(0x6000 + (r16 - fx_thunk_start))
r16:
    xorw %ax, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    movw $0x6F00, %sp
    lidt 0x6824
    movl 0x6880, %eax                # registradores de entrada (bloco REGS)
    movl 0x6884, %ebx
    movl 0x6888, %ecx
    movl 0x688C, %edx
    movl 0x6890, %esi
    movl 0x6894, %edi
    movw 0x6898, %es
    sti
.global fx_int_op
fx_int_op:
    int $0x13                        # o numero da interrupcao e trocado em tempo de execucao (int_call)
    cli
    pushfw
    pushl %eax
    xorw %ax, %ax
    movw %ax, %ds
    popl %eax
    popw 0x689C                      # flags de saida (CF = bit 0)
    movl %eax, 0x6880                # registradores de saida
    movl %ebx, 0x6884
    movl %ecx, 0x6888
    movl %edx, 0x688C
    movl %esi, 0x6890
    movl %edi, 0x6894
    lgdt 0x6868
    movl %cr0, %eax
    orl $1, %eax
    movl %eax, %cr0
    ljmpl $0x18, $(0x6000 + (b32 - fx_thunk_start))
.code32
b32:
    movw $0x20, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    movl 0x6834, %eax
    movl %eax, %cr0
    lgdt 0x6814
    lidt 0x681C
    ljmp $0x08, $(0x6000 + (k32 - fx_thunk_start))
k32:
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    movl 0x6810, %esp
    popfl
    popal
    ret
fx_thunk_end:
"#, options(att_syntax));

extern "C" { static fx_thunk_start: u8; static fx_thunk_end: u8; static fx_int_op: u8; }

fn w8(a: usize, v: u8) { unsafe { write_volatile(a as *mut u8, v) } }
fn w16(a: usize, v: u16) { unsafe { write_volatile(a as *mut u16, v) } }
fn w32(a: usize, v: u32) { unsafe { write_volatile(a as *mut u32, v) } }

/// Instala o thunk e as tabelas auxiliares na memoria baixa. Chame uma vez, depois de `mem::init`.
pub fn init() {
    unsafe {
        let (s, e) = (&fx_thunk_start as *const u8, &fx_thunk_end as *const u8);
        let n = e as usize - s as usize;
        assert!(n < 0x800, "thunk grande demais");
        copy_nonoverlapping(s, THUNK as *mut u8, n);
    }
    w16(IDT_REAL, 0x3FF); w32(IDT_REAL + 2, 0);
    // nulo, codigo 16 (0x08), dados 16 (0x10), codigo 32 plano (0x18), dados 32 plano (0x20)
    for (i, d) in [0u64, 0x00009B000000FFFF, 0x000093000000FFFF, 0x00CF9A000000FFFF, 0x00CF92000000FFFF].iter().enumerate() {
        w32(GDT_T + i * 8, *d as u32); w32(GDT_T + i * 8 + 4, (*d >> 32) as u32);
    }
    w16(GDT_T_DESC, 5 * 8 - 1); w32(GDT_T_DESC + 2, GDT_T as u32);
}

/// Registradores de uma chamada de BIOS em modo real (ES = segmento; ponteiros em memoria baixa, ex.: 0x4000).
#[derive(Clone, Copy, Default)]
pub struct Regs { pub eax: u32, pub ebx: u32, pub ecx: u32, pub edx: u32, pub esi: u32, pub edi: u32, pub es: u16, pub cf: bool }

/// Executa `INT n` da BIOS em modo real com `r` e devolve os registradores de saida em `r`.
pub fn int_call(n: u8, r: &mut Regs) {
    w32(REGS, r.eax); w32(REGS + 4, r.ebx); w32(REGS + 8, r.ecx); w32(REGS + 12, r.edx); w32(REGS + 16, r.esi); w32(REGS + 20, r.edi); w16(REGS + 24, r.es);
    let off = unsafe { &fx_int_op as *const u8 as usize - &fx_thunk_start as *const u8 as usize };
    w8(THUNK + off + 1, n);
    let was = arch::irq_save();
    let (mm, sm) = pic::masks();
    pic::remap(0x08, 0x70, 0xFE, 0xFF);                       // a BIOS espera os vetores originais; so o timer (IRQ0) fica ligado
    let f: extern "C" fn() = unsafe { core::mem::transmute(THUNK) };
    f();
    pic::remap(0x20, 0x28, mm, sm);
    arch::irq_restore(was);
    unsafe {
        let g = |o: usize| read_volatile((REGS + o) as *const u32);
        r.eax = g(0); r.ebx = g(4); r.ecx = g(8); r.edx = g(12); r.esi = g(16); r.edi = g(20);
        r.cf = read_volatile((REGS + 28) as *const u16) & 1 != 0;
    }
}
pub const LOW_BUF: usize = BOUNCE;   // memoria baixa livre para blocos da BIOS (VBE) quando nao ha E/S de disco

/// `true` se a BIOS garante que o disco de boot nao e USB (ver `kcore::edd`). Usa a memoria baixa: so no boot.
pub fn boot_fora_do_usb() -> bool {
    let p = LOW_BUF as *mut u8;
    unsafe { core::ptr::write_bytes(p, 0, 0x42); (p as *mut u16).write_volatile(0x42) }
    let mut r = Regs { eax: 0x4800, edx: boot_drive() as u32, esi: LOW_BUF as u32, ..Default::default() };
    int_call(0x13, &mut r);
    !r.cf && kcore::edd::fora_do_usb(unsafe { core::slice::from_raw_parts(p, 0x42) })
}

/// Uma chamada INT 13h estendida (AH = 0x42 leitura, 0x43 escrita) de ate `BOUNCE_SECTORS` setores. Erro = codigo AH da BIOS.
fn call(ah: u8, drive: u8, lba: u64, n: usize, buf: usize) -> Result<(), u8> {
    w8(DAP, 0x10); w8(DAP + 1, 0); w16(DAP + 2, n as u16); w16(DAP + 4, buf as u16); w16(DAP + 6, 0);
    w32(DAP + 8, lba as u32); w32(DAP + 12, (lba >> 32) as u32);
    let mut r = Regs { eax: (ah as u32) << 8, edx: drive as u32, esi: DAP as u32, ..Default::default() };
    int_call(0x13, &mut r);
    let st = (r.eax >> 8) as u8;
    if st != 0 || r.cf { Err(st) } else { Ok(()) }
}

fn xfer(write: bool, drive: u8, mut lba: u64, buf: &mut [u8]) -> Result<(), u8> {
    // `usbnativo`: a BIOS perdeu o pendrive de boot; o drive passa a ser atendido pelo EHCI
    if drive == boot_drive() { if let Some(r) = crate::usb::boot_io(write, lba, buf) { return r } }
    let mut off = 0usize;
    while off < buf.len() {
        let cap = MAXSEC.load(core::sync::atomic::Ordering::Relaxed);
        let (bo, mx) = if cap > BOUNCE_SECTORS { (BIG, cap) } else { (BOUNCE, BOUNCE_SECTORS) };
        let n = ((buf.len() - off) / 512).min(mx);
        let chunk = &mut buf[off..off + n * 512];
        let (mut ok, mut last) = (false, 0u8);
        for _ in 0..(if mx > BOUNCE_SECTORS { 1 } else { 3 }) {
            if write { unsafe { copy_nonoverlapping(chunk.as_ptr(), bo as *mut u8, chunk.len()) } }
            match call(if write { 0x43 } else { 0x42 }, drive, lba, n, bo) {
                Ok(()) => { if !write { unsafe { copy_nonoverlapping(bo as *const u8, chunk.as_mut_ptr(), chunk.len()) } } ok = true; break }
                Err(e) => last = e,
            }
        }
        if !ok {
            if mx > BOUNCE_SECTORS { MAXSEC.store(if mx > 32 { 32 } else { BOUNCE_SECTORS }, core::sync::atomic::Ordering::Relaxed); continue }
            return Err(last)
        }
        lba += n as u64; off += n * 512;
    }
    Ok(())
}
/// Le `buf.len() / 512` setores a partir de `lba`.
pub fn read(drive: u8, lba: u64, buf: &mut [u8]) -> Result<(), u8> { debug_assert!(buf.len() % 512 == 0); xfer(false, drive, lba, buf) }
/// Grava `buf.len() / 512` setores a partir de `lba` (o conteudo de `buf` nao e alterado de forma visivel).
pub fn write(drive: u8, lba: u64, buf: &[u8]) -> Result<(), u8> {
    debug_assert!(buf.len() % 512 == 0);
    let p = buf.as_ptr() as *mut u8;                           // xfer so le `chunk` quando write = true
    xfer(true, drive, lba, unsafe { core::slice::from_raw_parts_mut(p, buf.len()) })
}
/// Drive de boot e tabela de particoes, deixados pelo setor de boot em 0x7C00 (kernel nunca toca essa pagina).
pub fn boot_drive() -> u8 { unsafe { read_volatile((0x7C00 + 444) as *const u8) } }
pub fn boot_sector() -> &'static [u8] { unsafe { core::slice::from_raw_parts(0x7C00 as *const u8, 512) } }
