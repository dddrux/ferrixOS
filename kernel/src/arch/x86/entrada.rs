//! MP2: asm x86 que estava em kernel/src/main.rs.
use core::arch::global_asm;

global_asm!(r#"
.section .text._start, "ax"
.global _start
_start:
    cli
    cld
    movl $kstack_top, %esp
    xorl %ebp, %ebp
    movl $__bss_start, %edi
    movl $__bss_end, %ecx
    subl %edi, %ecx
    xorl %eax, %eax
    rep stosb
    call kmain
1:  cli
    hlt
    jmp 1b
.section .bss.kstack, "aw", @nobits
.align 16
kstack: .skip 65536
.global kstack_top
kstack_top:
"#, options(att_syntax));
