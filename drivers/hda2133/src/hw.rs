//! Ativação do controlador, acesso MMIO e reset.
use crate::{regs::*, Hal, PciAddr};
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error { BarInvalida, MapeamentoFalhou, DmaFalhou, Timeout, ForaDosLimites, FormatoInvalido, NaoImplementado, Incompativel, SemAudio, SemSaida, Argumento }
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::BarInvalida => "BAR invalida", Error::MapeamentoFalhou => "map_phys falhou",
            Error::DmaFalhou => "dma_alloc falhou", Error::Timeout => "timeout",
            Error::ForaDosLimites => "acesso fora dos limites", Error::FormatoInvalido => "formato invalido",
            Error::NaoImplementado => "nao implementado (esqueleto)",
            Error::Incompativel => "hardware incompativel", Error::SemAudio => "codec sem grupo de funcao de audio",
            Error::SemSaida => "nenhuma saida de audio roteavel", Error::Argumento => "argumento invalido",
        })
    }
}

const PCI_COMMAND: u8 = 0x04;
const CMD_MEM_BUSMASTER: u32 = 0x6;
const MMIO_LEN: usize = 0x4000; // espaço de registradores padrão do HDA

pub struct Controller { pub pci: PciAddr, pub mmio: *mut u8, pub mmio_len: usize }

impl Controller {
    /// Lê BAR0 (32 bits), mapeia o MMIO e liga memória + bus master. Ainda não faz reset.
    pub fn init<H: Hal>(h: &mut H, a: PciAddr) -> Result<Controller, Error> {
        let bar = h.pci_read32(a.bus, a.dev, a.func, 0x10);
        if bar & 1 == 1 || bar & !0xF == 0 { return Err(Error::BarInvalida); }
        let mmio = h.map_phys((bar & !0xF) as u64, MMIO_LEN);
        if mmio.is_null() { return Err(Error::MapeamentoFalhou); }
        let cmd = h.pci_read32(a.bus, a.dev, a.func, PCI_COMMAND) & 0xFFFF;
        h.pci_write32(a.bus, a.dev, a.func, PCI_COMMAND, cmd | CMD_MEM_BUSMASTER);
        Ok(Controller { pci: a, mmio, mmio_len: MMIO_LEN })
    }
    fn ok(&self, off: usize, n: usize) -> Result<(), Error> {
        if off.checked_add(n).map_or(true, |e| e > self.mmio_len) { Err(Error::ForaDosLimites) } else { Ok(()) }
    }
    pub fn read32(&self, off: usize) -> Result<u32, Error> { self.ok(off, 4)?; Ok(unsafe { core::ptr::read_volatile(self.mmio.add(off) as *const u32) }) }
    pub fn write32(&self, off: usize, v: u32) -> Result<(), Error> { self.ok(off, 4)?; unsafe { core::ptr::write_volatile(self.mmio.add(off) as *mut u32, v) }; Ok(()) }
    pub fn read16(&self, off: usize) -> Result<u16, Error> { self.ok(off, 2)?; Ok(unsafe { core::ptr::read_volatile(self.mmio.add(off) as *const u16) }) }
    pub fn write16(&self, off: usize, v: u16) -> Result<(), Error> { self.ok(off, 2)?; unsafe { core::ptr::write_volatile(self.mmio.add(off) as *mut u16, v) }; Ok(()) }
    pub fn write8(&self, off: usize, v: u8) -> Result<(), Error> { self.ok(off, 1)?; unsafe { core::ptr::write_volatile(self.mmio.add(off), v) }; Ok(()) }
    pub fn read8(&self, off: usize) -> Result<u8, Error> { self.ok(off, 1)?; Ok(unsafe { core::ptr::read_volatile(self.mmio.add(off)) }) }

    /// Liga a interrupção global + os streams em `mask` (bit n = descritor n; entradas primeiro). Sem handler no kernel, não use.
    pub fn irq_enable(&self, mask: u32) -> Result<(), Error> { self.write32(INTCTL, (1 << 31) | mask) }
    pub fn irq_disable(&self) -> Result<(), Error> { self.write32(INTCTL, 0) }
    pub fn irq_status(&self) -> Result<u32, Error> { self.read32(INTSTS) }

    /// Reset do link (CRST 0→1) e leitura de STATESTS (bitmask dos codecs presentes).
    pub fn reset<H: Hal>(&self, h: &H) -> Result<u16, Error> {
        self.write32(GCTL, self.read32(GCTL)? & !GCTL_CRST)?;
        self.espera(h, |v| v & GCTL_CRST == 0)?;
        h.delay_us(100);
        self.write32(GCTL, self.read32(GCTL)? | GCTL_CRST)?;
        self.espera(h, |v| v & GCTL_CRST != 0)?;
        h.delay_us(1000); // codecs precisam de >= 521 us para se anunciar
        self.read16(STATESTS)
    }
    fn espera<H: Hal>(&self, h: &H, ok: impl Fn(u32) -> bool) -> Result<(), Error> {
        for _ in 0..1000 { if ok(self.read32(GCTL)?) { return Ok(()); } h.delay_us(10); }
        Err(Error::Timeout)
    }
}
