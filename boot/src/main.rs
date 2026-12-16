//! Setor de boot do Ferrix (BIOS, 512 bytes): mapa E820 -> 0x500, le o kernel por INT 13h estendido para 0x10000,
//! liga A20, entra em modo protegido de 32 bits e salta para o kernel (flat, linkado em 0x10000).
//! `mkimage` grava em 508 o numero de setores do kernel e a assinatura 0x55AA em 510.
#![no_std]
#![no_main]
use core::arch::global_asm;
use core::panic::PanicInfo;
#[panic_handler] fn panic(_: &PanicInfo) -> ! { loop {} }

global_asm!(r#"
.section .boot, "ax"
.code16
.global _boot
_boot:
    cli
    xorw %ax, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %ss
    movw $0x7C00, %sp
    movb %dl, boot_drive
    sti
    movw $3, %ax                    # modo texto 80x25
    int $0x10

    movw $0x504, %di                # E820: contagem (u16) em 0x500, entradas de 24 bytes a partir de 0x504 (max 64)
    xorl %ebx, %ebx
    xorw %bp, %bp
1:  movl $0xE820, %eax
    movl $0x534D4150, %edx
    movl $24, %ecx
    movl $1, 20(%di)
    int $0x15
    jc 3f
    cmpl $0x534D4150, %eax
    jne 3f
    jcxz 2f
    incw %bp
    addw $24, %di
    cmpw $64, %bp
    jae 3f
2:  testl %ebx, %ebx
    jnz 1b
3:  movw %bp, 0x500

    movw ksect, %cx                 # le o kernel: LBA 1.., 64 setores por chamada, para 0x1000:0000
4:  testw %cx, %cx
    jz 7f
    movw $64, %ax
    cmpw %ax, %cx
    jae 5f
    movw %cx, %ax
5:  movw %ax, dap_count
    pushw %ax
    pushw %cx
    movw $dap, %si
    movb boot_drive, %dl
    movb $0x42, %ah
    int $0x13
    popw %cx
    popw %ax
    jc 9f
    movzwl %ax, %edx
    addl %edx, dap_lba
    subw %ax, %cx
    shlw $5, %ax                    # setores * 512 / 16 paragrafos
    addw %ax, dap_seg
    jmp 4b

7:  cli
    inb $0x92, %al                  # A20 rapido
    orb $2, %al
    andb $0xFE, %al
    outb %al, $0x92
    lgdt gdt_desc
    movl %cr0, %eax
    orl $1, %eax
    movl %eax, %cr0
    ljmp $0x08, $pm32

9:  movw $0x0E45, %ax               # falha de disco: 'E' e para
    int $0x10
    cli
8:  hlt
    jmp 8b

.code32
pm32:
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %fs
    movw %ax, %gs
    movw %ax, %ss
    movl $0x90000, %esp
    movl $0x10000, %eax
    jmp *%eax

.code16
.align 8
gdt:
    .quad 0
    .quad 0x00CF9A000000FFFF        # codigo 32 bits, base 0, limite 4 GiB
    .quad 0x00CF92000000FFFF        # dados
gdt_desc:
    .word gdt_desc - gdt - 1
    .long gdt
dap:
    .byte 0x10, 0
dap_count: .word 0
    .word 0                         # offset
dap_seg:   .word 0x1000
dap_lba:   .long 1
    .long 0
.org 444
boot_drive: .byte 0                 # posicao fixa: o kernel le 0x7C00+444 (drive de boot); a tabela de particoes fica em 446..510

.org 508
ksect: .word 0                      # preenchido por mkimage
.word 0xAA55
"#, options(att_syntax));
