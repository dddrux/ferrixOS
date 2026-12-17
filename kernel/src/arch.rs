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
