//! Modulo externo de exemplo (.ko). Copie esta pasta (e adicione em Cargo.toml/members) para criar outro: o Makefile compila e embute todos em modules/*/.
#![no_std]
#[macro_use] #[path = "../../sdk.rs"] mod sdk;
use sdk::*;
fn init() -> Result<(), &'static str> {
    match pci_find(0xFFFF, 0xFFFF, 0x0300) {
        Some(d) => log_hex("hello: VGA ", ((d.vendor as u32) << 16) | d.device as u32),
        None => log("hello: sem VGA no PCI"),
    }
    Ok(())
}
module!(init);
