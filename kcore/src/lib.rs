//! kcore: logica pura do kernel Ferrix (sem hardware). Compila em `no_std` para o kernel e com `std` nos testes do PC.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
pub mod f3d;
pub mod clock;
pub mod datapack;
pub mod e820;
pub mod fat;
pub mod fatfs; pub mod fatw; pub mod usbproto;
pub mod frame;
pub mod heap;
pub mod image;
pub mod home;
pub mod homefs;
pub mod path;
pub mod ring;
pub mod sha256;
pub mod scancode;
pub mod elf;
pub mod evdev;
pub mod ext2;
pub mod fbdev;
pub mod tar;
pub mod pkgmgr;
pub mod sudoers;
pub mod acpi;
pub mod thermal;
pub mod desktop;
