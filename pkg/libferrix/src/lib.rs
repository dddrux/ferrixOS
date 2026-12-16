//! Syscalls e vídeo do Ferrix para programas de userland (ABI Linux i386).
#![cfg_attr(not(test), no_std)]
pub mod modos;
#[cfg(target_arch = "x86")]
pub mod sys;
