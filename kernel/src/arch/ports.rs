use core::arch::asm;
#[inline] pub unsafe fn outb(p: u16, v: u8) { asm!("out dx, al", in("dx") p, in("al") v, options(nomem, nostack, preserves_flags)) }
#[inline] pub unsafe fn inb(p: u16) -> u8 { let v: u8; asm!("in al, dx", in("dx") p, out("al") v, options(nomem, nostack, preserves_flags)); v }
#[inline] pub unsafe fn outl(p: u16, v: u32) { asm!("out dx, eax", in("dx") p, in("eax") v, options(nomem, nostack, preserves_flags)) }
#[inline] pub unsafe fn inl(p: u16) -> u32 { let v: u32; asm!("in eax, dx", in("dx") p, out("eax") v, options(nomem, nostack, preserves_flags)); v }
