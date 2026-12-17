//! CORB/RIRB (fila de comandos por DMA) e comando imediato (fallback). Só polling, sem interrupções.
use crate::{hw::{Controller, Error}, regs::*, Dma, Hal};

/// Verb de 32 bits: CAd[31:28] NID[27:20] verb+payload[19:0].
pub const fn verb(cad: u8, nid: u8, v: u32) -> u32 { ((cad as u32 & 0xF) << 28) | ((nid as u32) << 20) | (v & 0xF_FFFF) }
/// Verb de 12 bits + payload de 8 bits (GET_PARAM, SET_PIN_CTL...).
pub const fn v12(id: u32, payload: u8) -> u32 { ((id & 0xFFF) << 8) | payload as u32 }
/// Verb de 4 bits + payload de 16 bits (SET_AMP_GAIN, SET_STREAM_FORMAT).
pub const fn v4(id: u32, payload: u16) -> u32 { ((id & 0xF) << 16) | payload as u32 }

fn esperar<H: Hal>(h: &H, mut ok: impl FnMut() -> Result<bool, Error>) -> Result<(), Error> {
    for _ in 0..1000 { if ok()? { return Ok(()); } h.delay_us(10); }
    Err(Error::Timeout)
}
/// Bits 7:4 de CORBSIZE/RIRBSIZE (capacidades) → (código a gravar, nº de entradas).
fn pick(reg: u8) -> Option<(u8, u16)> {
    let cap = reg >> 4;
    if cap & 4 != 0 { Some((2, 256)) } else if cap & 2 != 0 { Some((1, 16)) } else if cap & 1 != 0 { Some((0, 2)) } else { None }
}

struct Fila { corb: Dma, rirb: Dma, cn: u16, rn: u16, wp: u16, rp: u16 }
enum Modo { Imediato, Corb(Fila) }
pub struct Rings { modo: Modo }

impl Rings {
    /// Modo sem DMA: um verb por vez pelos registradores ICOI/IRII/IRS. Bom para o primeiro bring-up.
    pub fn imediato() -> Rings { Rings { modo: Modo::Imediato } }

    /// Aloca CORB (1 KB) e RIRB (2 KB), programa os registradores e liga o DMA (sem interrupção).
    pub fn init<H: Hal>(c: &Controller, h: &mut H) -> Result<Rings, Error> {
        c.write8(CORBCTL, 0)?; c.write8(RIRBCTL, 0)?;
        if esperar(&*h, || Ok(c.read8(CORBCTL)? & 2 == 0 && c.read8(RIRBCTL)? & 2 == 0)).is_err() { h.trace(format_args!("hda: CORB/RIRB nao parou (seguindo)")); }
        let (cc, cn) = pick(c.read8(CORBSIZE)?).ok_or(Error::Incompativel)?;
        let (rc, rn) = pick(c.read8(RIRBSIZE)?).ok_or(Error::Incompativel)?;
        c.write8(CORBSIZE, (c.read8(CORBSIZE)? & !3) | cc)?;
        c.write8(RIRBSIZE, (c.read8(RIRBSIZE)? & !3) | rc)?;
        let corb = h.dma_alloc(1024, 128).ok_or(Error::DmaFalhou)?;
        let rirb = h.dma_alloc(2048, 128).ok_or(Error::DmaFalhou)?;
        c.write32(CORBLBASE, corb.phys as u32)?; c.write32(CORBUBASE, (corb.phys >> 32) as u32)?;
        c.write32(RIRBLBASE, rirb.phys as u32)?; c.write32(RIRBUBASE, (rirb.phys >> 32) as u32)?;
        // reset do ponteiro de leitura do CORB (liga o bit 15, espera, desliga, espera)
        // Como o Linux: se o bit 15 nao "gruda" o controlador zera sozinho (self-clear); so falha se nao voltar a 0.
        c.write16(CORBRP, 0x8000)?;
        let set = esperar(&*h, || Ok(c.read16(CORBRP)? & 0x8000 != 0)).is_ok();
        c.write16(CORBRP, 0)?;
        let clr = esperar(&*h, || Ok(c.read16(CORBRP)? & 0x8000 == 0)).is_ok();
        h.trace(format_args!("hda: corbrp reset set={} clr={} rp={:04x} corbsize {:02x} rirbsize {:02x}", set, clr, c.read16(CORBRP)?, c.read8(CORBSIZE)?, c.read8(RIRBSIZE)?));
        if !clr { return Err(Error::Timeout); }
        h.flush_cache(); // anéis zerados vão para a RAM antes do DMA
        c.write16(CORBWP, 0)?; c.write16(RIRBWP, 0x8000)?; c.write16(RINTCNT, 1)?;
        c.write8(RIRBSTS, 0x05)?;
        c.write8(CORBCTL, 2)?; c.write8(RIRBCTL, 3)?; // CORBRUN, RIRBDMAEN + RINTCTL (como o Linux; INTCTL global segue desligado)
        Ok(Rings { modo: Modo::Corb(Fila { corb, rirb, cn, rn, wp: 0, rp: 0 }) })
    }

    /// `true` se os verbs vao pelos registradores (sem DMA).
    pub fn is_immediate(&self) -> bool { matches!(self.modo, Modo::Imediato) }

    /// Desliga o DMA do CORB/RIRB.
    pub fn stop(&mut self, c: &Controller) -> Result<(), Error> {
        if let Modo::Corb(_) = self.modo { c.write8(CORBCTL, 0)?; c.write8(RIRBCTL, 0)?; }
        Ok(())
    }

    /// Envia um verb e devolve a resposta (ignora respostas não solicitadas). `Timeout` se o codec não responder.
    pub fn send<H: Hal>(&mut self, c: &Controller, h: &H, verb: u32) -> Result<u32, Error> {
        match &mut self.modo { Modo::Imediato => imediato(c, h, verb), Modo::Corb(f) => via_corb(f, c, h, verb) }
    }
}

fn imediato<H: Hal>(c: &Controller, h: &H, verb: u32) -> Result<u32, Error> {
    esperar(h, || Ok(c.read16(IRS)? & 1 == 0))?;
    c.write16(IRS, 2)?;            // limpa IRV (write-1-to-clear)
    c.write32(ICOI, verb)?;
    c.write16(IRS, 1)?;            // ICB: dispara
    esperar(h, || Ok(c.read16(IRS)? & 3 == 2))?; // IRV=1 e ICB=0
    c.read32(IRII)
}

fn via_corb<H: Hal>(f: &mut Fila, c: &Controller, h: &H, verb: u32) -> Result<u32, Error> {
    let wp = (f.wp + 1) % f.cn;
    esperar(h, || Ok((c.read16(CORBRP)? & 0xFF) != wp))?; // fila cheia?
    let pe = unsafe { (f.corb.virt as *mut u32).add(wp as usize) };
    unsafe { core::ptr::write_volatile(pe, verb) };
    h.flush_range(pe as *const u8, 4); // VIA C7 nao da snoop: o verb tem que chegar na RAM antes do CORBWP
    c.write16(CORBWP, wp)?; f.wp = wp;
    for _ in 0..1000 {
        let wpr = (c.read16(RIRBWP)? & 0xFF) % f.rn; // modulo o anel: RIRBWP fora da faixa nao pode prender o laco
        let mut n = 0u16;
        while wpr != f.rp && n < f.rn {
            n += 1;
            f.rp = (f.rp + 1) % f.rn;
            let pr = unsafe { (f.rirb.virt as *const u64).add(f.rp as usize) };
            h.flush_range(pr as *const u8, 8); // descarta a linha de cache velha: o controlador escreveu na RAM
            let e = unsafe { core::ptr::read_volatile(pr) };
            if (e >> 32) & 0x10 == 0 { c.write8(RIRBSTS, 0x05)?; return Ok(e as u32); } // bit 4 = não solicitada
        }
        h.delay_us(10);
    }
    Err(Error::Timeout)
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::{codec::GET_PARAM, fake::Fake};
    fn q() -> u32 { verb(0, 0, v12(GET_PARAM, 0)) }
    fn roda(cap: u8, n: usize) {
        let mut f = Fake::new(cap); let c = f.controller();
        let mut r = Rings::init(&c, &mut f).unwrap();
        for _ in 0..n { assert_eq!(r.send(&c, &f, q()), Ok(0x11D4_194A)); } // dá a volta nos anéis
    }
    #[test] fn corb_256() { roda(0x40, 600); }
    #[test] fn corb_16() { roda(0x20, 100); }
    #[test] fn sem_capacidade() { let mut f = Fake::new(0); let c = f.controller(); assert_eq!(Rings::init(&c, &mut f).err(), Some(Error::Incompativel)); }
    #[test] fn imediato_ok() {
        let f = Fake::new(0x40); let c = f.controller(); let mut r = Rings::imediato();
        assert_eq!(r.send(&c, &f, q()), Ok(0x11D4_194A));
    }
    #[test] fn verbs() { assert_eq!(verb(1, 2, v12(0xF00, 4)), 0x102F_0004); assert_eq!(v4(2, 0x4011), 0x2_4011); }
}
