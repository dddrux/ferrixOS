//! Instrucoes x86 de baixo nivel: portas de E/S, interrupcoes, CPUID.
use core::arch::asm;
#[inline] pub unsafe fn outb(p: u16, v: u8) { asm!("out dx, al", in("dx") p, in("al") v, options(nomem, nostack, preserves_flags)) }
#[inline] pub unsafe fn inb(p: u16) -> u8 { let v: u8; asm!("in al, dx", in("dx") p, out("al") v, options(nomem, nostack, preserves_flags)); v }
#[inline] pub unsafe fn outw(p: u16, v: u16) { asm!("out dx, ax", in("dx") p, in("ax") v, options(nomem, nostack, preserves_flags)) }
#[inline] pub unsafe fn outl(p: u16, v: u32) { asm!("out dx, eax", in("dx") p, in("eax") v, options(nomem, nostack, preserves_flags)) }
#[allow(dead_code)]
#[inline] pub unsafe fn inw(p: u16) -> u16 { let v: u16; asm!("in ax, dx", in("dx") p, out("ax") v, options(nomem, nostack, preserves_flags)); v }
#[inline] pub unsafe fn inl(p: u16) -> u32 { let v: u32; asm!("in eax, dx", in("dx") p, out("eax") v, options(nomem, nostack, preserves_flags)); v }
#[inline] pub fn io_wait() { unsafe { outb(0x80, 0) } }
#[inline] pub fn cli() { unsafe { asm!("cli", options(nomem, nostack)) } }
#[inline] pub fn sti() { unsafe { asm!("sti", options(nomem, nostack)) } }
#[inline] pub fn wbinvd() { unsafe { asm!("wbinvd", options(nostack)) } }
/// Escreve de volta um trecho do cache; sem CLFLUSH cai no wbinvd.
pub fn flush_range(p: *const u8, len: usize) {
    if unsafe { core::arch::x86::__cpuid(1) }.edx & (1 << 19) == 0 { return wbinvd() }
    let mut a = p as usize & !63;
    while a < p as usize + len { unsafe { asm!("clflush [{}]", in(reg) a, options(nostack)) } a += 32; }
}
#[inline] pub fn hlt() { unsafe { asm!("hlt", options(nomem, nostack)) } }
#[inline] pub fn eflags() -> u32 { let f: u32; unsafe { asm!("pushfd", "pop {}", out(reg) f, options(nomem, preserves_flags)) }; f }
/// Desliga interrupcoes e devolve o estado anterior de IF.
#[inline] pub fn irq_save() -> bool { let on = eflags() & 0x200 != 0; cli(); on }
#[inline] pub fn irq_restore(was_on: bool) { if was_on { sti() } }
pub fn halt_forever() -> ! { loop { cli(); hlt() } }
pub fn cpuid(leaf: u32) -> (u32, u32, u32, u32) {
    let r = unsafe { core::arch::x86::__cpuid(leaf) };
    (r.eax, r.ebx, r.ecx, r.edx)
}
pub fn cr2() -> u32 { let v: u32; unsafe { asm!("mov {}, cr2", out(reg) v, options(nomem, nostack)) }; v }
pub fn reboot() -> ! {
    crate::power::acpi_reset();   // RESET_REG do ACPI (se a BIOS declara); senao cai no 8042
    unsafe { for _ in 0..100_000 { if inb(0x64) & 2 == 0 { break } } outb(0x64, 0xFE) }   // pulso de reset do controlador de teclado
    halt_forever()
}
/// Desliga: portas de ACPI do QEMU/Bochs/VirtualBox; em PC real so o que o chipset aceitar, senao fica parado.
pub fn poweroff() -> ! {
    crate::power::acpi_off();   // S5 por ACPI (hardware real); volta se a BIOS nao ajudar
    unsafe { outw(0x604, 0x2000); outw(0xB004, 0x2000); outw(0x4004, 0x3400) }
    halt_forever()
}
#[inline] pub fn invlpg(va: u32) { unsafe { asm!("invlpg [{}]", in(reg) va, options(nostack, preserves_flags)) } }
#[inline] pub fn cr3() -> u32 { let v: u32; unsafe { asm!("mov {}, cr3", out(reg) v, options(nomem, nostack)) }; v }
#[inline] pub fn set_cr3(v: u32) { unsafe { asm!("mov cr3, {}", in(reg) v, options(nostack)) } }
#[inline] pub fn cr0() -> u32 { let v: u32; unsafe { asm!("mov {}, cr0", out(reg) v, options(nomem, nostack)) }; v }
#[inline] pub fn set_cr0(v: u32) { unsafe { asm!("mov cr0, {}", in(reg) v, options(nostack)) } }

// MP2: rotinas em assembly do kernel (simbolos globais), cada uma no seu arquivo em arch/x86/
mod bios_thunk;
mod vmport;
mod entrada;
mod troca;
mod vetores;
mod f3d_copia;

pub fn cr4() -> u32 { let v: u32; unsafe { asm!("mov {}, cr4", out(reg) v, options(nomem, nostack)) }; v }
pub fn set_cr4(v: u32) { unsafe { asm!("mov cr4, {}", in(reg) v, options(nostack)) } }
pub fn clts() { unsafe { asm!("clts", options(nomem, nostack)) } }
pub fn fninit() { unsafe { asm!("fninit", options(nomem, nostack)) } }
pub fn int3() { unsafe { asm!("int3") } }
/// `p`: 512 bytes alinhados em 16.
pub unsafe fn fxsave(p: *mut u8) { asm!("fxsave [{}]", in(reg) p, options(nostack)) }
pub unsafe fn fxrstor(p: *const u8) { asm!("fxrstor [{}]", in(reg) p, options(nostack)) }
pub fn rdtsc() -> u64 { let (lo, hi): (u32, u32); unsafe { asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack)) }; (hi as u64) << 32 | lo as u64 }
pub unsafe fn rdmsr(msr: u32) -> u64 { let (lo, hi): (u32, u32); asm!("rdmsr", in("ecx") msr, out("eax") lo, out("edx") hi, options(nomem, nostack)); (hi as u64) << 32 | lo as u64 }
pub unsafe fn wrmsr(msr: u32, v: u64) { asm!("wrmsr", in("ecx") msr, in("eax") v as u32, in("edx") (v >> 32) as u32, options(nostack)) }
/// Escreve `n` palavras de 32 bits com o valor `v`.
pub unsafe fn enche32(p: *mut u32, v: u32, n: usize) { asm!("rep stosd", inout("ecx") n => _, inout("edi") p => _, in("eax") v, options(nostack, preserves_flags)) }
/// `p` aponta para o descritor {limite: u16, base: u32}. Recarrega segmentos e o TSS (seletor 0x28).
pub unsafe fn carrega_gdt(p: *const u8) {
    asm!("lgdt ({p})", "ljmp $0x08, $2f", "2:",
        "movw $0x10, %ax", "movw %ax, %ds", "movw %ax, %es", "movw %ax, %fs", "movw %ax, %gs", "movw %ax, %ss",
        "movw $0x28, %ax", "ltr %ax", p = in(reg) p, out("ax") _, options(att_syntax, nostack))
}
pub unsafe fn carrega_idt(p: *const u8) { asm!("lidt [{}]", in(reg) p, options(nostack)) }

// MP2b: o que o codigo comum pedia direto as portas. Outra arquitetura fornece as mesmas funcoes.
/// Bipe do alto-falante interno (PIT canal 2). `hz` = 0 desliga.
pub fn bipe(hz: u32) {
    unsafe {
        if hz == 0 { let v = inb(0x61); outb(0x61, v & !3); return }
        let d = (1_193_182 / hz).min(0xFFFF);
        outb(0x43, 0xB6); outb(0x42, d as u8); outb(0x42, (d >> 8) as u8);
        let v = inb(0x61); outb(0x61, v | 3);
    }
}
pub fn em_vblank() -> bool { unsafe { inb(0x3DA) & 8 != 0 } }
/// Registradores DISPI (Bochs/QEMU).
pub fn dispi_escreve(i: u16, v: u16) { unsafe { outw(0x1CE, i); outw(0x1CF, v) } }
pub fn dispi_le(i: u16) -> u16 { unsafe { outw(0x1CE, i); inw(0x1CF) } }
pub fn vga_cursor_pos(pos: u16) { unsafe { outb(0x3D4, 0x0F); outb(0x3D5, pos as u8); outb(0x3D4, 0x0E); outb(0x3D5, (pos >> 8) as u8) } }
pub fn vga_cursor_visivel(on: bool) { unsafe { outb(0x3D4, 0x0A); let v = inb(0x3D5); outb(0x3D5, if on { v & !0x20 } else { v | 0x20 }) } }
/// Dispositivo isa-debug-exit do QEMU.
#[allow(dead_code)]
pub fn sai_do_qemu(codigo: u32) { unsafe { outl(0xF4, codigo) } }
/// Le a fonte da VGA (plano 2) em modo texto; `font` = 256 glifos.
pub fn vga_le_fonte(font: &mut [u8]) {
    let alt = font.len() / 256;
    unsafe {
        let rd = |p: u16, i: u8| { outb(p, i); inb(p + 1) };
        let (s2, s4, g4, g5, g6) = (rd(0x3C4, 2), rd(0x3C4, 4), rd(0x3CE, 4), rd(0x3CE, 5), rd(0x3CE, 6));
        outb(0x3C4, 2); outb(0x3C5, 0x04); outb(0x3C4, 4); outb(0x3C5, 0x07);
        outb(0x3CE, 4); outb(0x3CF, 0x02); outb(0x3CE, 5); outb(0x3CF, 0x00); outb(0x3CE, 6); outb(0x3CF, 0x04);
        for c in 0..256usize { for y in 0..alt { font[c * alt + y] = core::ptr::read_volatile((0xA0000 + c * 32 + y) as *const u8) } }
        outb(0x3C4, 2); outb(0x3C5, s2); outb(0x3C4, 4); outb(0x3C5, s4);
        outb(0x3CE, 4); outb(0x3CF, g4); outb(0x3CE, 5); outb(0x3CF, g5); outb(0x3CE, 6); outb(0x3CF, g6);
    }
}

/// MP3a: le o que o setor de boot BIOS deixou na memoria (E820 em 0x500, drive em 0x7C00+444).
pub fn boot_info() -> kcore::bootinfo::BootInfo {
    let mut b = kcore::bootinfo::BootInfo::new(disco_boot());
    unsafe {
        let n = (0x500 as *const u16).read_volatile() as usize;
        for i in 0..n.min(kcore::bootinfo::MAX_MEMORIA) { b.adiciona(core::ptr::read_unaligned((0x504 + i * 24) as *const kcore::e820::E820Entry)) }
    }
    b
}
pub fn disco_boot() -> u8 { unsafe { ((0x7C00 + 444) as *const u8).read_volatile() } }
