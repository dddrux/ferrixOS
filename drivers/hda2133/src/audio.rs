//! Camada de conveniência: probe → controlador → codec → stream → tom, volume, fone, microfone e IRQ.
use crate::{codec::{Bus, Codec}, corb::Rings, hw::{Controller, Error}, pcm::{self, Format}, probe, regs::*, stream::{InputStream, OutputStream}, Hal};

pub struct Audio {
    pub ctl: Controller, pub rings: Rings, pub codec: Codec,
    pub stream: OutputStream, pub input: Option<InputStream>,
    pub fmt: Format, fmt_reg: u16, jack: Option<bool>,
    ring: crate::ring::Ring, tocando: bool,
}

/// O que um período concluído significa para o seu handler de interrupção (ver `Audio::irq_handle`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Irq { pub out_done: bool, pub in_done: bool }

impl Audio {
    /// Sobe tudo com o stream tag 1 (saída). Usa CORB/RIRB e, se falhar, cai no comando imediato.
    pub fn start<H: Hal>(h: &mut H, fmt: Format) -> Result<Audio, Error> {
        let f = fmt.encode().ok_or(Error::FormatoInvalido)?;
        let a = probe(&*h).ok_or(Error::Incompativel)?;
        let ctl = Controller::init(h, a)?;
        h.trace(format_args!("hda: pci {:02x}:{:02x}.{} gcap {:04x} vmaj {:02x} gctl {:08x}", a.bus, a.dev, a.func, ctl.read16(GCAP)?, ctl.read8(VMAJ)?, ctl.read32(GCTL)?));
        let codecs = ctl.reset(&*h)?;
        h.trace(format_args!("hda: statests {:04x}", codecs));
        let cad = (0..15u8).find(|i| codecs & (1 << i) != 0).ok_or(Error::SemAudio)?;
        let (rings, codec) = match Self::sobe(&ctl, h, cad, f, false) {
            Ok(x) => x,
            Err(Error::Timeout) => { // CORB/RIRB nao respondeu: tenta de novo pelo comando imediato (sem DMA)
                h.trace(format_args!("hda: timeout no CORB/RIRB, repetindo pelo comando imediato"));
                let _ = ctl.write8(CORBCTL, 0); let _ = ctl.write8(RIRBCTL, 0);
                Self::sobe(&ctl, h, cad, f, true)?
            }
            Err(e) => return Err(e),
        };
        h.trace(format_args!("hda: verbs por {}", if rings.is_immediate() { "comando imediato" } else { "CORB/RIRB" }));
        let stream = OutputStream::new(&ctl, h, 1, f)?;
        let mut au = Audio { ctl, rings, codec, stream, input: None, fmt, fmt_reg: f, jack: None, ring: Default::default(), tocando: false };
        au.poll_jack(&*h)?; // posiciona alto-falante/fone conforme o estado atual
        Ok(au)
    }

    /// CORB/RIRB (ou imediato, se `imediato`) + descoberta do codec + roteamento da saida.
    fn sobe<H: Hal>(ctl: &Controller, h: &mut H, cad: u8, f: u16, imediato: bool) -> Result<(Rings, Codec), Error> {
        let mut rings = if imediato { Rings::imediato() } else {
            match Rings::init(ctl, h) { Ok(r) => r, Err(e) => { h.trace(format_args!("hda: CORB/RIRB falhou ({}), usando comando imediato", e)); let _ = ctl.write8(CORBCTL, 0); let _ = ctl.write8(RIRBCTL, 0); Rings::imediato() } }
        };
        let codec = {
            let mut b = Bus { r: &mut rings, c: ctl, h: &*h, cad };
            if b.param(0, crate::codec::P_VENDOR)? == 0x11D4_194A { crate::adi::init(&mut b)?; }
            let k = Codec::discover(&mut b)?;
            k.enable_output(&mut b, 1, f)?;
            k
        };
        Ok((rings, codec))
    }

    /// Diagnostico de uma linha: o DMA anda (LPIB/STS) e o codec esta desmutado/roteado?
    pub fn diag<H: Hal>(&mut self, h: &H) -> Result<(), Error> {
        let (lp, st) = (self.stream.position(&self.ctl)?, self.stream.status(&self.ctl)?);
        h.delay_us(10_000);
        let (l2, (sc, sf)) = (self.stream.position(&self.ctl)?, self.stream.regs(&self.ctl)?);
        h.trace(format_args!("diag: lpib {} -> {} em 10 ms (esperado ~1764), sdctl {:08x} sdfmt {:04x}", lp, l2, sc, sf));
        let bf = self.stream.buffer();
        h.trace(format_args!("diag: lpib {} sts {:02x} buf {:02x}{:02x}{:02x}{:02x}", lp, st, bf[100], bf[101], bf[102], bf[103]));
        let (k, mut b) = self.bus(h); k.diag(&mut b)
    }

    /// DIAGNOSTICO: abre todos os caminhos de saida; `mask` escolhe os pinos (ver `Codec::abre_tudo`).
    pub fn abre_tudo<H: Hal>(&mut self, h: &H, mask: u8) -> Result<(), Error> { let fr = self.fmt_reg; let (k, mut b) = self.bus(h); k.abre_tudo(&mut b, 1, fr, mask) }

    /// DIAGNOSTICO: EAPD/BTL de um pino.
    pub fn set_eapd<H: Hal>(&mut self, h: &H, nid: u8, v: u8) -> Result<(), Error> { let (k, mut b) = self.bus(h); k.set_eapd(&mut b, nid, v) }

    /// Despeja o codec no log (ver `Codec::dump`).
    pub fn dump<H: Hal>(&mut self, h: &H) -> Result<(), Error> { let (k, mut b) = self.bus(h); k.dump(&mut b) }

    fn bus<'a, H: Hal>(&'a mut self, h: &'a H) -> (Codec, Bus<'a, H>) {
        let cad = self.codec.cad;
        (self.codec, Bus { r: &mut self.rings, c: &self.ctl, h, cad })
    }

    /// Toca um seno de `freq` Hz (arredondada para caber ciclos inteiros no buffer) com amplitude `amp` (0..=32767), em laço.
    pub fn tone<H: Hal>(&mut self, h: &H, freq: u32, amp: i32) -> Result<(), Error> {
        self.stream.stop(&self.ctl, h)?;
        let frames = self.stream.buffer_mut().len() / (self.fmt.channels as usize * 2).max(1);
        let n = pcm::cycles_for(freq, self.fmt.rate, frames);
        if !pcm::fill_sine(self.stream.buffer_mut(), &self.fmt, n, amp) { return Err(Error::FormatoInvalido); }
        h.flush_cache(); // amostras do cache para a RAM antes do DMA ler
        self.stream.start(&self.ctl)
    }
    pub fn stop<H: Hal>(&mut self, h: &H) -> Result<(), Error> { self.stream.stop(&self.ctl, h) }

    /// PCM 16 bits estereo no formato do stream; nao bloqueia, devolve os bytes aceitos.
    pub fn write_pcm<H: Hal>(&mut self, h: &H, data: &[u8]) -> Result<usize, Error> {
        let pos = self.stream.position(&self.ctl)? as usize;
        let buf = self.stream.buffer_mut();
        let n = self.ring.push(buf, pos, data);
        h.flush_range(buf.as_ptr(), buf.len());
        if !self.tocando { self.stream.start(&self.ctl)?; self.tocando = true; }
        Ok(n)
    }
    /// Para o DMA (o `Ring` se realinha pelo LPIB na proxima escrita).
    /// Chamado pelo tick do relogio.
    pub fn service<H: Hal>(&mut self, h: &H) {
        if !self.tocando { return }
        let Ok(pos) = self.stream.position(&self.ctl) else { return };
        let buf = self.stream.buffer_mut(); self.ring.service(buf, pos as usize);
        h.flush_range(buf.as_ptr(), buf.len());
    }
    pub fn pausa<H: Hal>(&mut self, h: &H) -> Result<(), Error> {
        self.stream.stop(&self.ctl, h)?;
        self.ring = Default::default(); self.tocando = false;
        Ok(())
    }

    /// Volume 0..=100 (0 = mudo).
    pub fn set_volume<H: Hal>(&mut self, h: &H, percent: u8) -> Result<(), Error> { let (k, mut b) = self.bus(h); k.set_volume(&mut b, percent) }

    /// Consulta o fone e, se mudou desde a última vez, chaveia alto-falante/fone. Chame de vez em quando (ex.: a cada ~100 ms).
    /// Devolve `true` se há fone plugado (`false` também quando o codec não tem detecção).
    pub fn poll_jack<H: Hal>(&mut self, h: &H) -> Result<bool, Error> {
        let (k, mut b) = self.bus(h);
        let Some(p) = k.jack_sense(&mut b)? else { return Ok(false) };
        if self.jack != Some(p) { let (k, mut b) = self.bus(h); k.jack_apply(&mut b, p)?; self.jack = Some(p); }
        Ok(p)
    }

    /// Liga a captura do microfone (stream tag 2) e começa a gravar no buffer cíclico (`input_buffer`).
    pub fn start_input<H: Hal>(&mut self, h: &mut H) -> Result<(), Error> {
        if self.input.is_some() { return Ok(()); }
        let fr = self.fmt_reg;
        { let (k, mut b) = self.bus(&*h); k.enable_input(&mut b, 2, fr)?; }
        let mut s = InputStream::new_input(&self.ctl, h, 2, fr)?;
        s.start(&self.ctl)?;
        self.input = Some(s);
        Ok(())
    }
    pub fn stop_input<H: Hal>(&mut self, h: &H) -> Result<(), Error> {
        if let Some(s) = self.input.as_mut() { s.stop(&self.ctl, h)?; }
        self.input = None; Ok(())
    }
    /// Amostras capturadas (buffer cíclico; use `input_position` para saber até onde o DMA já escreveu).
    pub fn input_buffer(&self) -> Option<&[u8]> { self.input.as_ref().map(|s| s.buffer()) }
    pub fn input_position(&self) -> Result<Option<u32>, Error> { match &self.input { Some(s) => s.position(&self.ctl).map(Some), None => Ok(None) } }

    /// Habilita as interrupções dos streams ativos. O kernel precisa registrar um handler que chame `irq_handle`.
    pub fn irq_enable(&self) -> Result<(), Error> {
        let mut m = 1u32 << self.stream.index();
        if let Some(s) = &self.input { m |= 1 << s.index(); }
        self.ctl.irq_enable(m)
    }
    pub fn irq_disable(&self) -> Result<(), Error> { self.ctl.irq_disable() }
    /// Chame do handler de IRQ: limpa os status e diz qual stream terminou um período (hora de reabastecer/ler).
    pub fn irq_handle(&mut self) -> Result<Irq, Error> {
        let st = self.ctl.irq_status()?;
        let mut r = Irq::default();
        if st & (1 << self.stream.index()) != 0 { r.out_done = self.stream.ack(&self.ctl)?; }
        if let Some(s) = &self.input { if st & (1 << s.index()) != 0 { r.in_done = s.ack(&self.ctl)?; } }
        Ok(r)
    }

    /// GPIOs do codec (amplificador do alto-falante em alguns laptops). Ver `Codec::set_gpio`.
    pub fn set_coef<H: Hal>(&mut self, h: &H, idx: u16, val: u16) -> Result<u32, Error> { let (k, mut b) = self.bus(h); k.set_coef(&mut b, idx, val) }
    pub fn set_sel<H: Hal>(&mut self, h: &H, nid: u8, i: u8) -> Result<(), Error> { let (k, mut b) = self.bus(h); k.set_sel(&mut b, nid, i) }
    pub fn set_gpio<H: Hal>(&mut self, h: &H, mask: u8, data: u8) -> Result<(), Error> { let (k, mut b) = self.bus(h); k.set_gpio(&mut b, mask, data) }
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::{codec::*, corb::{v12, v4, verb}, fake::Fake};
    fn tem(f: &Fake, vs: &[u32]) { let l = f.log.borrow(); for v in vs { assert!(l.contains(v), "faltou verb {:08x}", v); } }
    #[test] fn beep_de_ponta_a_ponta() {
        let mut f = Fake::new(0x40);
        let mut a = Audio::start(&mut f, Format::CD).unwrap();
        assert_eq!((a.codec.dac, a.codec.pin), (2, 3));
        a.tone(&f, 440, 8000).unwrap();
        let b = SD_BASE + 4 * SD_STRIDE;
        assert_eq!(a.ctl.read8(b + SD_CTL).unwrap() & 2, 2);
        assert!(a.stream.buffer_mut().iter().any(|&x| x != 0));
        a.stop(&f).unwrap();
        assert_eq!(a.ctl.read8(b + SD_CTL).unwrap() & 2, 0);
    }
    #[test] fn cai_no_imediato() {
        let mut f = Fake::new(0); // sem CORB/RIRB: Rings::init falha
        let a = Audio::start(&mut f, Format::CD).unwrap();
        assert_eq!(a.codec.vendor, 0x11D4_194A);
    }
    #[test] fn gpio_e_volume() {
        let mut f = Fake::new(0x40);
        let mut a = Audio::start(&mut f, Format::CD).unwrap();
        f.log.borrow_mut().clear();
        a.set_gpio(&f, 0x01, 0x01).unwrap(); a.set_volume(&f, 50).unwrap();
        tem(&f, &[verb(0, 1, v12(SET_GPIO_MASK, 1)), verb(0, 1, v12(SET_GPIO_DIR, 1)), verb(0, 1, v12(SET_GPIO_DATA, 1)), verb(0, 2, v4(SET_AMP_GAIN, 0xB00F))]);
    }
    #[test] fn fone_chaveia_so_na_mudanca() {
        let mut f = Fake::new(0x40);
        let mut a = Audio::start(&mut f, Format::CD).unwrap(); // sem fone: alto-falante ligado
        f.log.borrow_mut().clear();
        assert!(!a.poll_jack(&f).unwrap());
        assert!(!f.log.borrow().iter().any(|&v| v == verb(0, 4, v12(SET_PIN_CTL, 0xC0)))); // sem mudança, nada de SET
        f.hp.set(true); f.log.borrow_mut().clear();
        assert!(a.poll_jack(&f).unwrap());
        tem(&f, &[verb(0, 3, v12(SET_PIN_CTL, 0)), verb(0, 4, v12(SET_PIN_CTL, 0xC0))]);
        f.hp.set(false); f.log.borrow_mut().clear();
        assert!(!a.poll_jack(&f).unwrap());
        tem(&f, &[verb(0, 3, v12(SET_PIN_CTL, 0x40)), verb(0, 4, v12(SET_PIN_CTL, 0))]);
    }
    #[test] fn microfone_e_irq() {
        let mut f = Fake::new(0x40);
        let mut a = Audio::start(&mut f, Format::CD).unwrap();
        a.start_input(&mut f).unwrap();
        assert_eq!(a.input_buffer().map(|b| b.len()), Some(crate::stream::BUF_LEN));
        assert_eq!(a.ctl.read8(SD_BASE + SD_CTL).unwrap() & 2, 2); // captura rodando (descritor 0)
        a.irq_enable().unwrap();
        assert_eq!(a.ctl.read32(INTCTL).unwrap(), 0x8000_0011); // GIE + saída (bit 4) + entrada (bit 0)
        a.ctl.write32(INTSTS, 1 << 4).unwrap(); a.ctl.write8(SD_BASE + 4 * SD_STRIDE + SD_STS, 4).unwrap();
        assert_eq!(a.irq_handle(), Ok(Irq { out_done: true, in_done: false }));
        a.stop_input(&f).unwrap();
        assert_eq!(a.input_buffer(), None);
    }
    #[test] fn formato_ruim() { let mut f = Fake::new(0x40); assert_eq!(Audio::start(&mut f, Format { rate: 1, bits: 16, channels: 2 }).err(), Some(Error::FormatoInvalido)); }
}
