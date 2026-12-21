//! J2ME (CLDC 1.1 / MIDP 2.0) para o Ferrix. Patch 1: inflate, leitor de .jar (zip) e parser de .class. Patch 2: VM e java.lang. Patch 4: manifesto/JAD, MIDlet, Thread cooperativo. Patch 3: java.util (Vector/Stack/Hashtable/Random/Enumeration) e Integer.
//! `no_std` + `alloc`; `cargo test -p j2me` roda no host.
#![cfg_attr(not(test), no_std)]
extern crate alloc;

pub mod api;
pub mod simd;
pub mod class;
pub mod compat;
pub mod dados;
pub mod fonte;
pub mod grafico;
pub mod host;
pub mod video;
mod lbc;
pub mod inflate;
pub mod tab;
pub mod jogo;
pub mod lcdui;
pub mod manifest;
pub mod mat;
pub mod midia;
pub mod midlet;
pub mod nativos;
pub mod nokia;
pub mod png;
pub mod recursos;
pub mod som;
pub mod vm;
pub mod zip;
#[cfg(test)]
mod testes_col;
#[cfg(test)]
mod testes_dados;
#[cfg(test)]
mod testes_grafico;
#[cfg(test)]
mod testes_host;
#[cfg(test)]
mod testes_jogo;
#[cfg(test)]
mod testes_lcdui;
#[cfg(test)]
mod testes_midlet;
#[cfg(test)]
mod testes_recursos;
#[cfg(test)]
mod testes_vm;
#[cfg(test)]
mod testes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Erro { Truncado, Invalido, Metodo, Crc, Utf8, Grande, Versao, Magic, Indice }
#[cfg(test)]
mod testes_rodar;
