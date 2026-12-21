//! Base do emulador de Game Boy Advance (pacote Ferrix `gba`). Nucleo `no_std` + `alloc`, testavel no PC: `cargo test -q -p gba`.
//! Feito: cabecalho do cartucho, mapa de memoria, ARM7TDMI (ARM + Thumb), SWIs basicos, PPU modo 3, tempo de quadro.
//! Falta: resto da BIOS (HLE), PPU modos 0-5/sprites, DMA, timers, IRQ, som, salvamento. Frontend (binario em /usr/bin/gba) a parte.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::vec::Vec;
pub mod apu;
pub mod bios;
pub mod bus;
pub mod hw;
pub mod cart;
pub mod cpu;
pub mod ppu;
pub use cart::CartError;
pub use cpu::Trap;

pub const W: usize = 240;
pub const H: usize = 160;
pub const CYCLES_LINE: u32 = 1232;
pub const CYCLES_FRAME: u32 = CYCLES_LINE * 228;
/// Mascaras de `set_keys` (1 = pressionada).
pub mod key { pub const A: u16 = 1; pub const B: u16 = 2; pub const SELECT: u16 = 4; pub const START: u16 = 8; pub const RIGHT: u16 = 16; pub const LEFT: u16 = 32; pub const UP: u16 = 64; pub const DOWN: u16 = 128; pub const R: u16 = 256; pub const L: u16 = 512; }

pub struct Gba { pub cpu: cpu::Cpu, pub bus: bus::Bus, /// Quadro BGR555, `W*H`, linha a linha.
    pub fb: Vec<u16>, /// `false` pula o desenho do quadro (a emulacao continua).
    pub draw: bool }
impl Gba {
    /// Valida o cabecalho, copia a ROM e inicia a CPU em 0x08000000 (sem BIOS).
    pub fn new(rom: &[u8]) -> Result<Gba, CartError> {
        cart::parse(rom)?;
        Ok(Gba { cpu: cpu::Cpu::new(), bus: bus::Bus::new(rom), fb: alloc::vec![0; W * H], draw: true })
    }
    /// Carrega um save (`ROM.sav`): 512 ou 8192 bytes = EEPROM, 65536 = SRAM. Outros tamanhos sao ignorados.
    pub fn save_load(&mut self, d: &[u8]) {
        match d.len() {
            0x200 | 0x2000 => { self.bus.ee[..d.len()].copy_from_slice(d); self.bus.ee_size = d.len(); self.bus.ee_used = true }
            0x10000 => self.bus.sram.copy_from_slice(d),
            _ => {}
        }
    }
    /// Se o jogo gravou algo desde a ultima chamada, devolve o conteudo para gravar em `ROM.sav`.
    pub fn save_take(&mut self) -> Option<Vec<u8>> {
        if !self.bus.save_dirty { return None }
        self.bus.save_dirty = false;
        Some(if self.bus.ee_used { self.bus.ee[..self.bus.ee_size].to_vec() } else { self.bus.sram.clone() })
    }
    pub fn set_keys(&mut self, pressed: u16) { self.bus.set_io16(bus::KEYINPUT, !pressed & 0x03FF) }
    fn run(&mut self, cycles: u32) -> Result<(), Trap> {
        let mut left = cycles;
        while left > 0 {
            let chunk = left.min(64);
            for _ in 0..chunk {
                if self.bus.pending() { self.bus.halted = false; self.cpu.irq(&mut self.bus) }
                if self.bus.halted { break }
                self.cpu.step(&mut self.bus)?;
            }
            self.bus.tick(chunk);
            left -= chunk;
        }
        Ok(())
    }
    /// Executa ~1 quadro (280896 ciclos), atualiza VCOUNT/VBLANK e desenha. Para no primeiro `Trap`.
    pub fn run_frame(&mut self) -> Result<(), Trap> {
        for line in 0..228u16 {
            self.bus.set_io16(bus::VCOUNT, line);
            let mut ds = self.bus.io16(bus::DISPSTAT) & !7;
            if line >= 160 && line < 227 { ds |= 1 }
            if line == ds >> 8 { ds |= 4; if ds & 0x20 != 0 { self.bus.raise(4) } }
            self.bus.set_io16(bus::DISPSTAT, ds);
            if line == 160 { if ds & 8 != 0 { self.bus.raise(1) } self.bus.dma_trigger(1) }
            self.run(960)?;
            if self.draw && (line as usize) < H { ppu::line(&self.bus, &mut self.fb, line as usize) }
            let ds = self.bus.io16(bus::DISPSTAT) | 2;
            self.bus.set_io16(bus::DISPSTAT, ds);
            if ds & 0x10 != 0 { self.bus.raise(2) }
            if line < 160 { self.bus.dma_trigger(2) }
            self.run(CYCLES_LINE - 960)?;
        }
        Ok(())
    }
}
#[cfg(test)] mod t {
    use super::*;
    /// ROM de teste: cabecalho valido + `b .` (laco infinito) em 0x08000000.
    pub fn rom(code: &[u32]) -> Vec<u8> {
        let mut r = alloc::vec![0u8; 0xC0 + 64];
        for (i, w) in code.iter().enumerate() { r[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes()) }
        r[0xA0..0xAC].copy_from_slice(b"TESTROM\0\0\0\0\0"); r[0xAC..0xB0].copy_from_slice(b"ATST"); r[0xB0..0xB2].copy_from_slice(b"01");
        r[0xB2] = 0x96;
        r[0xBD] = r[0xA0..0xBD].iter().fold(0x19u8, |a, &b| a.wrapping_add(b)).wrapping_neg();
        r
    }
    #[test] fn quadro_roda_laco() {
        let mut g = Gba::new(&rom(&[0xEAFF_FFFE])).unwrap(); // b .
        g.set_keys(key::A | key::START);
        assert_eq!(g.bus.io16(bus::KEYINPUT), 0x03FF & !9);
        assert_eq!(g.run_frame(), Ok(()));
        assert_eq!(g.cpu.r[15], 0x0800_0000);
        assert_eq!(g.bus.io16(bus::VCOUNT), 227);
    }
    #[test] fn save_eeprom_ida_e_volta() {
        let mut g = Gba::new(&rom(&[0xEAFF_FFFE])).unwrap();
        assert_eq!(g.save_take(), None);
        g.bus.ee_in = alloc::vec![1, 0, 0, 0, 0, 0, 0, 1]; g.bus.ee_in.extend([0u8; 64]); g.bus.ee_in.push(0); g.bus.ee_done(73);
        let s = g.save_take().unwrap(); assert_eq!(s.len(), 512); assert_eq!((&s[0..8], &s[8..16]), (&[0xFFu8; 8][..], &[0u8; 8][..]));
        let mut h = Gba::new(&rom(&[0xEAFF_FFFE])).unwrap(); h.save_load(&s); assert_eq!(h.bus.ee[..512], s[..]); assert_eq!(h.save_take(), None);
    }
    #[test] fn save_sram() {
        let mut g = Gba::new(&rom(&[0xEAFF_FFFE])).unwrap(); g.bus.write8(0x0E00_0010, 0x42);
        let s = g.save_take().unwrap(); assert_eq!((s.len(), s[0x10]), (0x10000, 0x42));
    }
    #[test] fn rom_invalida_e_trap() {
        assert!(Gba::new(&[0; 16]).is_err());
        let mut g = Gba::new(&rom(&[0xEE00_0000])).unwrap(); // coprocessador: nao existe no GBA
        assert_eq!(g.run_frame(), Err(Trap::Unimpl { pc: 0x0800_0000, op: 0xEE00_0000 }));
    }
}
