//! Saida do QEMU para os testes automaticos (isa-debug-exit em 0xF4). Sem a feature `qemu-exit` so para a CPU.
use crate::arch;
pub fn pass() -> ! { exit(0x10) }
pub fn fail() -> ! { exit(0x11) }
fn exit(code: u32) -> ! {
    #[cfg(feature = "qemu-exit")] unsafe { arch::outl(0xF4, code) }
    let _ = code;
    arch::halt_forever()
}
