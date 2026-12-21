//! MP2: asm x86 que estava em kernel/src/f3dbench.rs.
use core::arch::global_asm;

macro_rules! copia {
    ($nome:literal, $store:literal, $fim:literal) => {
        global_asm!(".text", concat!(".globl ", $nome), concat!($nome, ":"),
            "pushl %ebp", "pushl %ebx", "pushl %esi", "pushl %edi",
            "pushfl", "cli", "subl $108, %esp", "fnsave (%esp)",
            // argumentos a partir de 108 + 4 + 16 + 4 = 132
            "movl 132(%esp), %edi", "movl 140(%esp), %esi", "movl 152(%esp), %edx", "cld",
            "2:", "testl %edx, %edx", "jz 6f",
            "pushl %edi", "pushl %esi", "movl 156(%esp), %ecx", "movl %ecx, %ebx", "shrl $1, %ecx", "jz 4f",
            "3:", "movq (%esi), %mm0", $store, "addl $8, %esi", "addl $8, %edi", "decl %ecx", "jnz 3b",
            "4:", "testl $1, %ebx", "jz 5f", "movsl",
            "5:", "popl %esi", "popl %edi", "addl 136(%esp), %edi", "addl 144(%esp), %esi", "decl %edx", "jmp 2b",
            "6:", $fim, "emms", "frstor (%esp)", "addl $108, %esp", "popfl",
            "popl %edi", "popl %esi", "popl %ebx", "popl %ebp", "ret",
            options(att_syntax));
    };
}
copia!("f3d_copia_mmx", "movq %mm0, (%edi)", "");
copia!("f3d_copia_sse", "movntq %mm0, (%edi)", "sfence");

