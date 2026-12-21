//! MP2: asm x86 que estava em kernel/src/bios.rs.
use core::arch::global_asm;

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
