//! MP1: porta unica para o que depende do processador. O resto do kernel usa so `crate::arch::*`.
//! Nova arquitetura = novo arquivo em `arch/` com as mesmas funcoes (ver docs/PLANO-UNIVERSAL.md, parte MP).
#[cfg(target_arch = "x86")]
mod x86;
#[cfg(target_arch = "x86")]
pub use x86::*;
#[cfg(not(target_arch = "x86"))]
compile_error!("Ferrix: arquitetura ainda sem kernel/src/arch/<nome>.rs (ver docs/PLANO-UNIVERSAL.md, parte MP)");
