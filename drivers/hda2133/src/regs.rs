//! Registradores do controlador HD Audio (offsets da especificação Intel HDA 1.0).
pub const GCAP: usize = 0x00; pub const VMIN: usize = 0x02; pub const VMAJ: usize = 0x03;
pub const GCTL: usize = 0x08; pub const STATESTS: usize = 0x0E;
pub const INTCTL: usize = 0x20; pub const INTSTS: usize = 0x24;
pub const CORBLBASE: usize = 0x40; pub const CORBUBASE: usize = 0x44;
pub const CORBWP: usize = 0x48; pub const CORBRP: usize = 0x4A;
pub const CORBCTL: usize = 0x4C; pub const CORBSIZE: usize = 0x4E;
pub const RIRBLBASE: usize = 0x50; pub const RIRBUBASE: usize = 0x54;
pub const RIRBWP: usize = 0x58; pub const RINTCNT: usize = 0x5A;
pub const RIRBCTL: usize = 0x5C; pub const RIRBSTS: usize = 0x5D; pub const RIRBSIZE: usize = 0x5E;

pub const GCTL_CRST: u32 = 1;
/// Descritores de stream: início e tamanho de cada bloco.
pub const SD_BASE: usize = 0x80; pub const SD_STRIDE: usize = 0x20;
pub const SD_CTL: usize = 0x00; pub const SD_STS: usize = 0x03; pub const SD_LPIB: usize = 0x04;
pub const SD_CBL: usize = 0x08; pub const SD_LVI: usize = 0x0C; pub const SD_FMT: usize = 0x12;
pub const SD_BDLPL: usize = 0x18; pub const SD_BDLPU: usize = 0x1C;
/// Interface de comando imediato (fallback sem DMA).
pub const ICOI: usize = 0x60; pub const IRII: usize = 0x64; pub const IRS: usize = 0x68;
