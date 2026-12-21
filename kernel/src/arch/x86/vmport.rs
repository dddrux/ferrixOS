//! MP2: asm x86 que estava em kernel/src/input.rs.
use core::arch::global_asm;

global_asm!(r#"
.text
.globl ferrix_vmport
ferrix_vmport:
    pushl %ebx
    pushl %esi
    movl 12(%esp), %esi
    movl 0(%esi), %eax
    movl 4(%esi), %ebx
    movl 8(%esi), %ecx
    movl 12(%esi), %edx
    inl (%dx), %eax
    movl %eax, 0(%esi)
    movl %ebx, 4(%esi)
    movl %ecx, 8(%esi)
    movl %edx, 12(%esi)
    popl %esi
    popl %ebx
    ret
"#, options(att_syntax));
