//! knet: pilha de rede pura (sem hardware, sem alloc) do Ferrix: Ethernet, ARP, IPv4, ICMP, UDP, DHCP, DNS (A) e TCP (1 conexao cliente).
//! Independe do tipo de interface: o driver (cabo ou Wi-Fi) entrega quadros Ethernet II em `rx` e recebe os de saida pelo callback `tx`.
//! Compila em no_std para o kernel e com std nos testes (`cargo test -p knet`).
#![cfg_attr(not(test), no_std)]
pub mod stack;
pub use stack::*;

/// Soma de verificacao da Internet (RFC 1071) sobre varios pedacos.
pub fn csum(parts: &[&[u8]]) -> u16 {
    let (mut s, mut odd): (u32, Option<u8>) = (0, None);
    for p in parts { for &b in *p { match odd.take() { Some(h) => s += ((h as u32) << 8) | b as u32, None => odd = Some(b) } } }
    if let Some(h) = odd { s += (h as u32) << 8 }
    while s >> 16 != 0 { s = (s & 0xFFFF) + (s >> 16) }
    !(s as u16)
}
pub(crate) fn be16(b: &[u8], o: usize) -> u16 { ((b[o] as u16) << 8) | b[o + 1] as u16 }
pub(crate) fn be32(b: &[u8], o: usize) -> u32 { ((be16(b, o) as u32) << 16) | be16(b, o + 2) as u32 }
pub(crate) fn put16(b: &mut [u8], o: usize, v: u16) { b[o] = (v >> 8) as u8; b[o + 1] = v as u8 }
pub(crate) fn put32(b: &mut [u8], o: usize, v: u32) { put16(b, o, (v >> 16) as u16); put16(b, o + 2, v as u16) }
