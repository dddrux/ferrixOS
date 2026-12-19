//! Syscalls e vídeo do Ferrix para programas de userland (ABI Linux i386).
#![cfg_attr(not(test), no_std)]
pub mod desktop;
pub mod imagem;
pub mod apps;
pub mod cor;
pub mod oxygen_ids;
pub mod icones;
pub mod janelas;
pub mod modos;
#[cfg(target_arch = "x86")]
pub mod sys;
#[cfg(target_arch = "x86")]
pub mod tela;
#[cfg(target_arch = "x86")]
pub mod app;
