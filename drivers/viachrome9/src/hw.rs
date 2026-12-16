//! Ativação do dispositivo, BARs, modesetting VGA e interface de blitter.
use crate::{timing, Hal, PciAddr, Surface};
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// BAR ausente, de I/O, sem endereço atribuído ou com tamanho inválido.
    BarInvalida,
    /// BAR de 64 bits (não suportada; a HC3 usa 32 bits).
    Bar64Bits,
    /// `Hal::map_phys` devolveu ponteiro nulo.
    MapeamentoFalhou,
    /// Timing não representável em CRTC VGA padrão.
    Timing,
    /// Offset desalinhado ou fora da região mapeada.
    ForaDosLimites,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::BarInvalida => "BAR invalida", Error::Bar64Bits => "BAR de 64 bits nao suportada",
            Error::MapeamentoFalhou => "map_phys falhou", Error::Timing => "timing invalido",
            Error::ForaDosLimites => "acesso fora dos limites",
        })
    }
}

pub struct Gpu { pub pci: PciAddr, pub fb: *mut u8, pub fb_len: usize, pub mmio: *mut u8, pub mmio_len: usize }

const PCI_COMMAND: u8 = 0x04;
const CMD_DECODE: u32 = 0x7; // I/O | MEM | BUS MASTER

/// Lê base e tamanho de uma BAR de memória de 32 bits (decodificação já desligada).
fn read_bar<H: Hal>(h: &mut H, a: PciAddr, off: u8) -> Result<(u64, usize), Error> {
    let raw = h.pci_read32(a.bus, a.dev, a.func, off);
    if raw & 1 == 1 { return Err(Error::BarInvalida); }
    if (raw >> 1) & 3 == 2 { return Err(Error::Bar64Bits); }
    let base = raw & !0xF;
    h.pci_write32(a.bus, a.dev, a.func, off, 0xFFFF_FFFF);
    let m = h.pci_read32(a.bus, a.dev, a.func, off);
    h.pci_write32(a.bus, a.dev, a.func, off, raw); // restaura sempre
    let mask = m & !0xF;
    if base == 0 || mask == 0 { return Err(Error::BarInvalida); }
    Ok((base as u64, (!mask).wrapping_add(1) as usize))
}

impl Gpu {
    /// Equivale a `init_limited(h, a, usize::MAX)`.
    pub fn init<H: Hal>(h: &mut H, a: PciAddr) -> Result<Gpu, Error> { Self::init_limited(h, a, usize::MAX) }

    /// Mapeia BAR0 (framebuffer, no máx. `max_fb_map` bytes) e BAR1 (MMIO) e habilita
    /// memória + bus master. A decodificação é desligada durante o dimensionamento das
    /// BARs e o COMMAND original é restaurado em caso de erro.
    pub fn init_limited<H: Hal>(h: &mut H, a: PciAddr, max_fb_map: usize) -> Result<Gpu, Error> {
        let cmd = h.pci_read32(a.bus, a.dev, a.func, PCI_COMMAND) & 0xFFFF;
        h.pci_write32(a.bus, a.dev, a.func, PCI_COMMAND, cmd & !CMD_DECODE);
        let bars = read_bar(h, a, 0x10).and_then(|b0| read_bar(h, a, 0x14).map(|b1| (b0, b1)));
        let ((b0, s0), (b1, s1)) = match bars {
            Ok(v) => v,
            Err(e) => { h.pci_write32(a.bus, a.dev, a.func, PCI_COMMAND, cmd); return Err(e); }
        };
        let fb_len = s0.min(max_fb_map);
        let fb = h.map_phys(b0, fb_len);
        let mmio = h.map_phys(b1, s1);
        if fb.is_null() || mmio.is_null() {
            h.pci_write32(a.bus, a.dev, a.func, PCI_COMMAND, cmd);
            return Err(Error::MapeamentoFalhou);
        }
        h.pci_write32(a.bus, a.dev, a.func, PCI_COMMAND, cmd | CMD_DECODE);
        Ok(Gpu { pci: a, fb, fb_len, mmio, mmio_len: s1 })
    }

    fn check(&self, off: usize) -> Result<(), Error> {
        if off % 4 != 0 || off.checked_add(4).map_or(true, |e| e > self.mmio_len) { Err(Error::ForaDosLimites) } else { Ok(()) }
    }
    pub fn mmio_read32(&self, off: usize) -> Result<u32, Error> {
        self.check(off)?; Ok(unsafe { core::ptr::read_volatile(self.mmio.add(off) as *const u32) })
    }
    pub fn mmio_write32(&self, off: usize, v: u32) -> Result<(), Error> {
        self.check(off)?; unsafe { core::ptr::write_volatile(self.mmio.add(off) as *mut u32, v) }; Ok(())
    }

    /// Escreve o timing CRTC padrão (CR00-CR18 + MISC). NÃO programa PLL nem
    /// registradores estendidos VIA: use o modo que a BIOS/bootloader deixou ativo
    /// ou valide os extras antes (ver README). O timing é validado antes de qualquer escrita.
    pub fn set_crtc<H: Hal>(&self, h: &mut H, t: &timing::Timing) -> Result<(), Error> {
        let c = timing::encode(t).ok_or(Error::Timing)?;
        h.outb(0x3C2, c.misc);
        h.outb(0x3D4, 0x11); let v = h.inb(0x3D5); h.outb(0x3D5, v & 0x7F); // destrava CR00-07
        for (i, b) in c.cr.iter().enumerate() {
            if matches!(i, 0x08 | 0x0A..=0x0F | 0x13 | 0x14) { continue; }
            h.outb(0x3D4, i as u8); h.outb(0x3D5, *b);
        }
        Ok(())
    }

    /// Superfície sobre o framebuffer mapeado; `None` se as dimensões/pitch não cabem na região.
    pub fn surface(&self, w: usize, h: usize, pitch_bytes: usize) -> Option<Surface> {
        if w == 0 || h == 0 || pitch_bytes % 4 != 0 || pitch_bytes < w.checked_mul(4)? { return None; }
        if pitch_bytes.checked_mul(h)? > self.fb_len { return None; }
        Some(unsafe { Surface::new(self.fb as *mut u32, w, h, pitch_bytes / 4) })
    }
}

/// Interface de aceleração 2D. `Soft` funciona sempre; um backend de hardware
/// (engine 2D da Chrome9) implementa o mesmo trait quando os registradores forem validados.
pub trait Blitter {
    fn fill(&mut self, dst: &mut Surface, x: usize, y: usize, w: usize, h: usize, c: u32);
    fn copy(&mut self, dst: &mut Surface, src: &Surface, sx: usize, sy: usize, dx: usize, dy: usize, w: usize, h: usize);
    /// Copia com escala (vizinho mais proximo). Um backend de hardware pode sobrescrever (stretch blt).
    fn scale(&mut self, dst: &mut Surface, src: &Surface, s: (usize, usize, usize, usize), d: (usize, usize, usize, usize)) { dst.blit_scaled(src, s.0, s.1, s.2, s.3, d.0, d.1, d.2, d.3) }
}
pub struct Soft;
impl Blitter for Soft {
    fn fill(&mut self, d: &mut Surface, x: usize, y: usize, w: usize, h: usize, c: u32) { d.fill(x, y, w, h, c) }
    fn copy(&mut self, d: &mut Surface, s: &Surface, sx: usize, sy: usize, dx: usize, dy: usize, w: usize, h: usize) { d.blit(s, sx, sy, dx, dy, w, h) }
}

#[cfg(test)]
mod t {
    use super::*;
    const A: PciAddr = PciAddr { bus: 0, dev: 1, func: 0 };

    /// PCI simulado: BAR0 = 16 MiB @E0000000, BAR1 = 64 KiB @F0000000.
    struct Fake { cmd: u32, bar: [u32; 2], mask: [u32; 2], sizing: [bool; 2], log: Vec<(u8, u32)>, fail_map: bool, maps: Vec<(u64, usize)> }
    impl Fake { fn new() -> Self { Fake { cmd: 0x0003, bar: [0xE000_0008, 0xF000_0000], mask: [0xFF00_0008, 0xFFFF_0000], sizing: [false; 2], log: vec![], fail_map: false, maps: vec![] } } }
    impl Hal for Fake {
        fn pci_read32(&self, _: u8, _: u8, _: u8, off: u8) -> u32 {
            match off { 0x04 => self.cmd, 0x10 | 0x14 => { let i = ((off - 0x10) / 4) as usize; if self.sizing[i] { self.mask[i] } else { self.bar[i] } } _ => 0 }
        }
        fn pci_write32(&mut self, _: u8, _: u8, _: u8, off: u8, v: u32) {
            self.log.push((off, v));
            match off { 0x04 => self.cmd = v, 0x10 | 0x14 => { let i = ((off - 0x10) / 4) as usize; if v == 0xFFFF_FFFF { self.sizing[i] = true } else { self.sizing[i] = false; self.bar[i] = v } } _ => {} }
        }
        fn map_phys(&mut self, p: u64, len: usize) -> *mut u8 {
            self.maps.push((p, len)); if self.fail_map { return core::ptr::null_mut(); }
            Vec::leak(vec![0u8; len.min(1 << 20)]).as_mut_ptr() // teste: no máx. 1 MiB reais
        }
        fn delay_us(&self, _: u32) {}
        fn outb(&mut self, _: u16, _: u8) {}
        fn inb(&self, _: u16) -> u8 { 0 }
    }

    #[test] fn init_ok_e_sequencia_segura() {
        let mut h = Fake::new();
        let g = Gpu::init_limited(&mut h, A, 1 << 20).unwrap();
        assert_eq!((g.fb_len, g.mmio_len), (1 << 20, 64 * 1024));
        assert_eq!(h.maps[0], (0xE000_0000, 1 << 20)); assert_eq!(h.maps[1], (0xF000_0000, 65536));
        assert_eq!(h.cmd & 7, 7);
        assert_eq!(h.log[0], (0x04, 0x0000)); // decodificação desligada antes de tocar nas BARs
        assert_eq!(h.bar, [0xE000_0008, 0xF000_0000]); // BARs restauradas
    }
    #[test] fn mmio_checado() {
        let mut h = Fake::new(); let g = Gpu::init_limited(&mut h, A, 4096).unwrap();
        g.mmio_write32(0x10, 0xDEAD_BEEF).unwrap(); assert_eq!(g.mmio_read32(0x10), Ok(0xDEAD_BEEF));
        assert_eq!(g.mmio_read32(0x11), Err(Error::ForaDosLimites));
        assert_eq!(g.mmio_write32(65536, 0), Err(Error::ForaDosLimites));
        assert_eq!(g.mmio_read32(usize::MAX - 1), Err(Error::ForaDosLimites));
    }
    #[test] fn surface_valida_limites() {
        let mut h = Fake::new(); let g = Gpu::init_limited(&mut h, A, 1280 * 4 * 100).unwrap();
        assert!(g.surface(1280, 100, 1280 * 4).is_some());
        assert!(g.surface(1280, 101, 1280 * 4).is_none()); // passa da região mapeada
        assert!(g.surface(1280, 100, 1000).is_none());     // pitch menor que a linha
        assert!(g.surface(0, 10, 4).is_none()); assert!(g.surface(10, 10, 41).is_none());
        assert!(g.surface(usize::MAX, 2, usize::MAX).is_none());
    }
    #[test] fn erros_restauram_command() {
        let mut h = Fake::new(); h.bar[0] = 0xE000_000C; // 64 bits
        assert_eq!(Gpu::init(&mut h, A).err(), Some(Error::Bar64Bits)); assert_eq!(h.cmd, 0x0003);
        let mut h = Fake::new(); h.bar[1] = 0x0000_F001; // I/O
        assert_eq!(Gpu::init(&mut h, A).err(), Some(Error::BarInvalida)); assert_eq!(h.cmd, 0x0003);
        let mut h = Fake::new(); h.bar[0] = 0; // sem endereço
        assert_eq!(Gpu::init(&mut h, A).err(), Some(Error::BarInvalida));
        let mut h = Fake::new(); h.fail_map = true;
        assert_eq!(Gpu::init(&mut h, A).err(), Some(Error::MapeamentoFalhou)); assert_eq!(h.cmd, 0x0003);
    }
}
