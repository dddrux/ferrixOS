//! MP2: asm x86 que estava em kernel/src/idt.rs.
use core::arch::global_asm;

global_asm!(".text", options(att_syntax));
global_asm!(include_str!("../../stubs.S"), options(att_syntax));
global_asm!(".text\n.global isr128\nisr128:\n pushl $0\n pushl $128\n jmp isr_common", options(att_syntax));
