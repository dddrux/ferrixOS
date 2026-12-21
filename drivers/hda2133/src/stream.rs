//! Streams de saída e de entrada: DMA cíclico com BDL, por polling (ou interrupção, via `ack`).
use crate::{hw::{Controller, Error}, regs::*, Dma, Hal};

/// Entrada da Buffer Descriptor List (16 bytes, alinhada em 128).
#[repr(C)] #[derive(Clone, Copy)]
pub struct BdlEntry { pub addr: u64, pub len: u32, pub ioc: u32 }

pub const PERIOD: usize = 4096;
pub const PERIODS: usize = 8;
pub const BUF_LEN: usize = PERIOD * PERIODS;

pub struct Stream { base: usize, pub tag: u8, input: bool, #[allow(dead_code)] bdl: Dma, buf: Dma } // bdl: precisa continuar viva enquanto o DMA lê
pub type OutputStream = Stream;
pub type InputStream = Stream;

impl Stream {
    /// Stream de SAÍDA: o primeiro depois dos de entrada (conforme GCAP). `tag` 1..15; `fmt` de `pcm::Format::encode`.
    pub fn new<H: Hal>(c: &Controller, h: &mut H, tag: u8, fmt: u16) -> Result<Stream, Error> { Self::criar(c, h, tag, fmt, false) }
    /// Stream de ENTRADA (captura): o primeiro descritor. Use uma `tag` diferente da de saída.
    pub fn new_input<H: Hal>(c: &Controller, h: &mut H, tag: u8, fmt: u16) -> Result<Stream, Error> { Self::criar(c, h, tag, fmt, true) }

    fn criar<H: Hal>(c: &Controller, h: &mut H, tag: u8, fmt: u16, input: bool) -> Result<Stream, Error> {
        if tag == 0 || tag > 15 { return Err(Error::Argumento); }
        let gcap = c.read16(GCAP)?;
        let (iss, oss) = (((gcap >> 8) & 0xF) as usize, ((gcap >> 12) & 0xF) as usize);
        let idx = if input { if iss == 0 { return Err(Error::Incompativel); } 0 } else { if oss == 0 { return Err(Error::Incompativel); } iss };
        let base = SD_BASE + idx * SD_STRIDE;
        let bdl = h.dma_alloc(PERIODS * 16, 128).ok_or(Error::DmaFalhou)?;
        let buf = h.dma_alloc(BUF_LEN, 128).ok_or(Error::DmaFalhou)?;
        for i in 0..PERIODS {
            let e = BdlEntry { addr: buf.phys + (i * PERIOD) as u64, len: PERIOD as u32, ioc: 1 };
            unsafe { (bdl.virt as *mut BdlEntry).add(i).write_volatile(e) };
        }
        h.flush_cache(); // o controlador le o BDL direto da RAM
        let s = Stream { base, tag, input, bdl, buf };
        c.write8(base + SD_CTL, 1)?; // SRST = 1
        s.espera(c, &*h, 1, true)?;
        c.write8(base + SD_CTL, 0)?; // SRST = 0
        s.espera(c, &*h, 1, false)?;
        let v = c.read32(base + SD_CTL)?; c.write32(base + SD_CTL, (v & 0x000F_FFFF) | ((tag as u32) << 20))?; // numero do stream (bits 23:20) por escrita de 32 bits, como o Linux
        c.write32(base + SD_CBL, BUF_LEN as u32)?;
        c.write16(base + SD_LVI, (PERIODS - 1) as u16)?;
        c.write16(base + SD_FMT, fmt)?;
        c.write32(base + SD_BDLPL, bdl.phys as u32)?;
        c.write32(base + SD_BDLPU, (bdl.phys >> 32) as u32)?;
        Ok(s)
    }

    fn espera<H: Hal>(&self, c: &Controller, h: &H, mask: u8, nivel: bool) -> Result<(), Error> {
        for _ in 0..1000 {
            if (c.read8(self.base + SD_CTL)? & mask != 0) == nivel { return Ok(()); }
            h.delay_us(10);
        }
        Err(Error::Timeout)
    }

    pub fn is_input(&self) -> bool { self.input }
    /// Número do descritor (bit correspondente em INTCTL/INTSTS).
    pub fn index(&self) -> u32 { ((self.base - SD_BASE) / SD_STRIDE) as u32 }
    /// O buffer cíclico inteiro. Saída: escreva as amostras aqui. Entrada: o DMA escreve aqui.
    pub fn buffer_mut(&mut self) -> &mut [u8] { unsafe { core::slice::from_raw_parts_mut(self.buf.virt, BUF_LEN) } }
    pub fn buffer(&self) -> &[u8] { unsafe { core::slice::from_raw_parts(self.buf.virt, BUF_LEN) } }
    /// SDnCTL (32 bits) e SDnFMT, para diagnostico.
    pub fn regs(&self, c: &Controller) -> Result<(u32, u16), Error> { Ok((c.read32(self.base + SD_CTL)?, c.read16(self.base + SD_FMT)?)) }
    /// SDnSTS (bit 2 = BCIS: um buffer completo foi consumido).
    pub fn status(&self, c: &Controller) -> Result<u8, Error> { c.read8(self.base + SD_STS) }
    /// Posição atual do DMA (LPIB), em bytes.
    pub fn position(&self, c: &Controller) -> Result<u32, Error> { c.read32(self.base + SD_LPIB) }

    /// Liga o DMA (RUN); o buffer roda em laço até `stop`.
    pub fn start(&mut self, c: &Controller) -> Result<(), Error> {
        c.write8(self.base + SD_STS, 0x1C)?;
        c.write8(self.base + SD_CTL, 0x06) // RUN + IOCE (só gera IRQ se INTCTL permitir)
    }
    pub fn stop<H: Hal>(&mut self, c: &Controller, h: &H) -> Result<(), Error> {
        c.write8(self.base + SD_CTL, 0)?;
        self.espera(c, h, 2, false)?;
        c.write8(self.base + SD_STS, 0x1C)
    }
    /// Para o handler de interrupção: limpa o status do stream e diz se um período terminou (BCIS).
    pub fn ack(&self, c: &Controller) -> Result<bool, Error> {
        let s = c.read8(self.base + SD_STS)?;
        if s & 0x1C != 0 { c.write8(self.base + SD_STS, 0x1C)?; }
        Ok(s & 4 != 0)
    }
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::fake::Fake;
    #[test] fn programa_registradores() {
        let mut f = Fake::new(0x40); let c = f.controller();
        let mut s = OutputStream::new(&c, &mut f, 1, 0x4011).unwrap();
        let b = SD_BASE + 4 * SD_STRIDE; // GCAP simulado: 4 streams de entrada
        assert_eq!(c.read32(b + SD_CBL).unwrap(), BUF_LEN as u32);
        assert_eq!(c.read16(b + SD_LVI).unwrap(), PERIODS as u16 - 1);
        assert_eq!(c.read16(b + SD_FMT).unwrap(), 0x4011);
        assert_eq!(c.read8(b + 2).unwrap(), 0x10);
        assert_eq!(c.read32(b + SD_BDLPL).unwrap(), s.bdl.phys as u32);
        let e = unsafe { (s.bdl.virt as *const BdlEntry).add(1).read() };
        assert_eq!((e.addr, e.len), (s.buf.phys + PERIOD as u64, PERIOD as u32));
        s.start(&c).unwrap(); assert_eq!(c.read8(b + SD_CTL).unwrap() & 2, 2);
        s.stop(&c, &f).unwrap(); assert_eq!(c.read8(b + SD_CTL).unwrap() & 2, 0);
        assert_eq!((s.buffer_mut().len(), s.index(), s.is_input()), (BUF_LEN, 4, false));
    }
    #[test] fn entrada() {
        let mut f = Fake::new(0x40); let c = f.controller();
        let s = InputStream::new_input(&c, &mut f, 2, 0x4011).unwrap();
        assert_eq!((c.read8(SD_BASE + 2).unwrap(), s.index(), s.is_input()), (0x20, 0, true));
        assert_eq!(c.read32(SD_BASE + SD_CBL).unwrap(), BUF_LEN as u32);
    }
    #[test] fn ack_limpa() {
        let mut f = Fake::new(0x40); let c = f.controller();
        let s = OutputStream::new(&c, &mut f, 1, 0x4011).unwrap();
        assert!(!s.ack(&c).unwrap());
        c.write8(SD_BASE + 4 * SD_STRIDE + SD_STS, 4).unwrap();
        assert!(s.ack(&c).unwrap());
    }
    #[test] fn tag_invalida() { let mut f = Fake::new(0x40); let c = f.controller(); assert_eq!(OutputStream::new(&c, &mut f, 16, 0).err(), Some(Error::Argumento)); }
}
