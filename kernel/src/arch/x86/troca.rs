//! MP2: asm x86 que estava em kernel/src/task.rs.
use core::arch::global_asm;

global_asm!(r#"
.text
.global switch_to
switch_to:
    movl 4(%esp), %eax
    movl 8(%esp), %edx
    pushl %ebp
    pushl %ebx
    pushl %esi
    pushl %edi
    movl %esp, (%eax)
    movl %edx, %esp
    popl %edi
    popl %esi
    popl %ebx
    popl %ebp
    ret
.global ret_from_fork
ret_from_fork:
    addl $4, %esp
    popl %gs
    popl %fs
    popl %es
    popl %ds
    popal
    addl $8, %esp
    iret
"#, options(att_syntax));
