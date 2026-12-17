//! Descoberta do codec e roteamento: saída (DAC → pino), fone (detecção), entrada (mic → ADC), volume e GPIO.
use crate::{corb::{v12, v4, verb, Rings}, hw::{Controller, Error}, Hal};

// Verbs de 12 bits (payload de 8 bits)
pub const GET_PARAM: u32 = 0xF00; pub const GET_CONN_LIST: u32 = 0xF02; pub const GET_PIN_SENSE: u32 = 0xF09; pub const GET_CONFIG_DEFAULT: u32 = 0xF1C;
pub const SET_CONN_SEL: u32 = 0x701; pub const SET_POWER: u32 = 0x705; pub const SET_CHANNEL_STREAM: u32 = 0x706;
pub const SET_PIN_SENSE: u32 = 0x709; pub const SET_EAPD: u32 = 0x70C;
pub const SET_GPIO_DATA: u32 = 0x715; pub const SET_GPIO_MASK: u32 = 0x716; pub const SET_GPIO_DIR: u32 = 0x717;
pub const SET_PIN_CTL: u32 = 0x707;
// Leituras para diagnostico (dump)
pub const GET_CONN_SEL: u32 = 0xF01; pub const GET_POWER: u32 = 0xF05; pub const GET_PIN_CTL: u32 = 0xF07; pub const GET_EAPD: u32 = 0xF0C;
pub const GET_GPIO_DATA: u32 = 0xF15; pub const GET_GPIO_MASK: u32 = 0xF16; pub const GET_GPIO_DIR: u32 = 0xF17; pub const P_GPIO: u32 = 0x11;
// Verbs de 4 bits (payload de 16 bits)
pub const SET_STREAM_FORMAT: u32 = 0x2; pub const SET_AMP_GAIN: u32 = 0x3;
pub const SET_PROC_COEF: u32 = 0x4; pub const SET_COEF_INDEX: u32 = 0x5; pub const GET_PROC_COEF: u32 = 0xD;
// Parâmetros (GET_PARAM)
pub const P_VENDOR: u32 = 0x00; pub const P_SUBNODES: u32 = 0x04; pub const P_FGTYPE: u32 = 0x05; pub const P_WCAPS: u32 = 0x09;
pub const P_PINCAPS: u32 = 0x0C; pub const P_INAMP: u32 = 0x0D; pub const P_CONNLEN: u32 = 0x0E; pub const P_OUTAMP: u32 = 0x12;

pub const MAX_PATH: usize = 4;
type Path = [(u8, u8); MAX_PATH];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Widget { AudioOut, AudioIn, Mixer, Selector, Pin, Other }
impl Widget {
    pub fn from_caps(wcaps: u32) -> Widget {
        match (wcaps >> 20) & 0xF { 0 => Widget::AudioOut, 1 => Widget::AudioIn, 2 => Widget::Mixer, 3 => Widget::Selector, 4 => Widget::Pin, _ => Widget::Other }
    }
}

/// Canal de comunicação com um codec (endereço `cad`).
pub struct Bus<'a, H: Hal> { pub r: &'a mut Rings, pub c: &'a Controller, pub h: &'a H, pub cad: u8 }

impl<'a, H: Hal> Bus<'a, H> {
    pub fn cmd(&mut self, nid: u8, v: u32) -> Result<u32, Error> { self.r.send(self.c, self.h, verb(self.cad, nid, v)) }
    pub fn param(&mut self, nid: u8, p: u32) -> Result<u32, Error> { self.cmd(nid, v12(GET_PARAM, p as u8)) }

    /// Lista de conexões do widget (ranges expandidos, no máx. 8): (nids, quantidade).
    fn conns(&mut self, nid: u8) -> Result<([u8; 8], usize), Error> {
        let len = self.param(nid, P_CONNLEN)?;
        let (n, long) = ((len & 0x7F) as usize, len & 0x80 != 0);
        let (per, mask, rng) = if long { (2, 0x7FFF, 0x8000) } else { (4, 0x7F, 0x80) };
        let (mut out, mut cnt, mut prev, mut i) = ([0u8; 8], 0usize, 0u8, 0usize);
        while i < n {
            let r = self.cmd(nid, v12(GET_CONN_LIST, i as u8))?;
            for k in 0..per {
                if i + k >= n { break; }
                let e = if long { (r >> (16 * k)) & 0xFFFF } else { (r >> (8 * k)) & 0xFF };
                let id = (e & mask) as u8;
                if e & rng != 0 && cnt > 0 { for x in prev.saturating_add(1)..=id { if cnt < 8 { out[cnt] = x; cnt += 1; } } }
                else if cnt < 8 { out[cnt] = id; cnt += 1; }
                prev = id;
            }
            i += per;
        }
        Ok((out, cnt))
    }

    /// Busca de `nid` até um DAC (descendo pelas conexões); grava os saltos (nó, entrada escolhida) em `path`.
    fn find_dac(&mut self, nid: u8, depth: u8, path: &mut Path, len: &mut usize) -> Result<Option<u8>, Error> {
        if depth == 0 || *len >= MAX_PATH { return Ok(None); }
        let (cs, n) = self.conns(nid)?;
        for i in 0..n {
            let t = cs[i];
            match Widget::from_caps(self.param(t, P_WCAPS)?) {
                Widget::AudioOut => { path[*len] = (nid, i as u8); *len += 1; return Ok(Some(t)); }
                Widget::Mixer | Widget::Selector => {
                    path[*len] = (nid, i as u8); *len += 1;
                    if let Some(d) = self.find_dac(t, depth - 1, path, len)? { return Ok(Some(d)); }
                    *len -= 1;
                }
                _ => {}
            }
        }
        Ok(None)
    }

    /// Igual a `find_dac`, mas procura o pino `alvo` (usado no caminho de entrada: ADC → … → pino).
    fn find_pin(&mut self, nid: u8, alvo: u8, depth: u8, path: &mut Path, len: &mut usize) -> Result<bool, Error> {
        if depth == 0 || *len >= MAX_PATH { return Ok(false); }
        let (cs, n) = self.conns(nid)?;
        for i in 0..n {
            let t = cs[i];
            if t == alvo { path[*len] = (nid, i as u8); *len += 1; return Ok(true); }
            if matches!(Widget::from_caps(self.param(t, P_WCAPS)?), Widget::Mixer | Widget::Selector) {
                path[*len] = (nid, i as u8); *len += 1;
                if self.find_pin(t, alvo, depth - 1, path, len)? { return Ok(true); }
                *len -= 1;
            }
        }
        Ok(false)
    }

    fn amp_caps(&mut self, nid: u8, afg: u8, wc: u32, id: u32) -> Result<u32, Error> {
        let own = self.param(nid, id)?; // o AD1984A responde por widget mesmo sem o bit 3 (override)
        if own != 0 || wc & 8 != 0 { Ok(own) } else { self.param(afg, id) }
    }
    /// Tira o mudo da saída (e da entrada `in_idx`, se houver) com ganho 0 dB.
    fn unmute(&mut self, nid: u8, afg: u8, wc: u32, in_idx: Option<u8>) -> Result<(), Error> {
        if wc & 4 != 0 {
            let caps = self.amp_caps(nid, afg, wc, P_OUTAMP)?;
            self.cmd(nid, v4(SET_AMP_GAIN, 0xB000 | (caps & 0x7F) as u16))?;
        }
        if let Some(i) = in_idx { if wc & 2 != 0 {
            let caps = self.amp_caps(nid, afg, wc, P_INAMP)?;
            self.cmd(nid, v4(SET_AMP_GAIN, 0x7000 | ((i as u16 & 0xF) << 8) | (caps & 0x7F) as u16))?;
        } }
        Ok(())
    }
    /// Energia D0, seleção de conexão e amps ao longo de um caminho.
    fn hops(&mut self, afg: u8, path: &[(u8, u8)]) -> Result<(), Error> {
        for &(nid, idx) in path {
            let wc = self.param(nid, P_WCAPS)?;
            self.cmd(nid, v12(SET_POWER, 0))?;
            if self.param(nid, P_CONNLEN)? & 0x7F > 1 && Widget::from_caps(wc) != Widget::Mixer { self.cmd(nid, v12(SET_CONN_SEL, idx))?; }
            self.unmute(nid, afg, wc, Some(idx))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Codec {
    pub cad: u8, pub vendor: u32, pub afg: u8,
    /// Saída principal (alto-falante > line out > fone) e o caminho até o DAC.
    pub dac: u8, pub pin: u8, pub pin_ctl: u8, pub eapd: bool, pub path: Path, pub path_len: usize,
    /// Pino de fone com detecção de presença no MESMO DAC (0 = sem chaveamento automático).
    pub hp_pin: u8, pub hp_trigger: bool, pub hp_path: Path, pub hp_len: usize,
    /// Entrada: ADC, pino de microfone (0 = sem entrada) e caminho ADC → pino.
    pub adc: u8, pub mic: u8, pub in_path: Path, pub in_len: usize,
    /// Outros pinos de saida com EAPD: ficam com EAPD DESLIGADO (no AD1984A o EAPD ligado em outro pino, ex.: 0x12, derrubou o som no kernel Linux 3.12; bug 66321).
    pub eapd_off: [u8; 8], pub n_eapd_off: usize,
}

impl Codec {
    /// Acha o AFG, a saída principal, o fone, o microfone e os caminhos.
    pub fn discover<H: Hal>(b: &mut Bus<H>) -> Result<Codec, Error> {
        let vendor = b.param(0, P_VENDOR)?;
        let sn = b.param(0, P_SUBNODES)?;
        let mut afg = 0u8;
        for nid in (sn >> 16) & 0xFF..((sn >> 16) & 0xFF) + (sn & 0xFF) {
            if b.param(nid as u8, P_FGTYPE)? & 0xFF == 1 { afg = nid as u8; break; }
        }
        if afg == 0 { return Err(Error::SemAudio); }
        let sn = b.param(afg, P_SUBNODES)?;
        let mut best: Option<(u8, u8, u8)> = None; // (ordem de preferência, nid, tipo do dispositivo)
        let (mut hp, mut mic, mut adcs, mut na) = (None::<(u8, bool)>, None::<u8>, [0u8; 4], 0usize);
        let (mut eapd_pins, mut n_eapd) = ([0u8; 8], 0usize);
        for nid in (sn >> 16) & 0xFF..((sn >> 16) & 0xFF) + (sn & 0xFF) {
            let nid = nid as u8;
            match Widget::from_caps(b.param(nid, P_WCAPS)?) {
                Widget::AudioIn => { if na < 4 { adcs[na] = nid; na += 1; } }
                Widget::Pin => {
                    let pc = b.param(nid, P_PINCAPS)?;
                    if pc & 0x30 == 0 { continue; }
                    if pc & 0x10 != 0 && pc & (1 << 16) != 0 && n_eapd < 8 { eapd_pins[n_eapd] = nid; n_eapd += 1; }
                    let mut cfg = b.cmd(nid, v12(GET_CONFIG_DEFAULT, 0))?;
                    // HP 2133 (AD1984A): o BIOS marca os pinos como "sem conexao"; FreeBSD/Linux forcam o mesmo. 0x16 = alto-falante fixo, 0x11 = fone.
                    if vendor == 0x11D4_194A && cfg >> 30 == 1 { if nid == 0x16 { cfg = 0x9017_0110 } else if nid == 0x11 { cfg = 0x0221_101F } }
                    if cfg >> 30 == 1 { continue; } // sem conexão física
                    let dev = ((cfg >> 20) & 0xF) as u8;
                    if pc & 0x10 != 0 {
                        let rank = match dev { 1 => Some(0), 0 => Some(1), 2 => Some(2), _ => None };
                        if let Some(r) = rank { if best.map_or(true, |x| r < x.0) { best = Some((r, nid, dev)); } }
                        if dev == 2 && pc & 4 != 0 && hp.is_none() { hp = Some((nid, pc & 2 != 0)); }
                    }
                    if dev == 0xA && pc & 0x20 != 0 && mic.is_none() { mic = Some(nid); }
                }
                _ => {}
            }
        }
        let (_, pin, dev) = best.ok_or(Error::SemSaida)?;
        let (mut path, mut len) = ([(0u8, 0u8); MAX_PATH], 0usize);
        let dac = b.find_dac(pin, 4, &mut path, &mut len)?.ok_or(Error::SemSaida)?;
        let eapd = b.param(pin, P_PINCAPS)? & (1 << 16) != 0;
        let (mut hp_pin, mut hp_trigger, mut hp_path, mut hp_len) = (0u8, false, [(0u8, 0u8); MAX_PATH], 0usize);
        if let Some((h, trig)) = hp { if h != pin && dev != 2 {
            let (mut p2, mut l2) = ([(0u8, 0u8); MAX_PATH], 0usize);
            if b.find_dac(h, 4, &mut p2, &mut l2)? == Some(dac) { hp_pin = h; hp_trigger = trig; hp_path = p2; hp_len = l2; }
        } }
        let (mut adc, mut micn, mut in_path, mut in_len) = (0u8, 0u8, [(0u8, 0u8); MAX_PATH], 0usize);
        if let Some(m) = mic { for &a in &adcs[..na] {
            let (mut p2, mut l2) = ([(0u8, 0u8); MAX_PATH], 0usize);
            if b.find_pin(a, m, 4, &mut p2, &mut l2)? { adc = a; micn = m; in_path = p2; in_len = l2; break; }
        } }
        let pin_ctl = if dev == 2 { 0xC0 } else { 0x40 }; // OUT_EN (+ HP_EN para fone)
        let (mut eapd_off, mut n_off) = ([0u8; 8], 0usize);
        for &e in &eapd_pins[..n_eapd] { if e != pin { eapd_off[n_off] = e; n_off += 1; } }
        Ok(Codec { cad: b.cad, vendor, afg, dac, pin, pin_ctl, eapd, path, path_len: len,
                   hp_pin, hp_trigger, hp_path, hp_len, adc, mic: micn, in_path, in_len, eapd_off, n_eapd_off: n_off })
    }

    /// Energia D0, tira o mudo, seleciona conexões, liga o pino/EAPD e amarra o DAC ao stream (`tag` 1..15) e ao formato.
    /// Se houver fone, prepara o caminho dele (o pino só liga em `jack_apply`).
    pub fn enable_output<H: Hal>(&self, b: &mut Bus<H>, stream_tag: u8, fmt: u16) -> Result<(), Error> {
        if stream_tag == 0 || stream_tag > 15 { return Err(Error::Argumento); }
        b.cmd(self.afg, v12(SET_POWER, 0))?;
        b.hops(self.afg, &self.path[..self.path_len])?;
        if self.hp_pin != 0 { b.hops(self.afg, &self.hp_path[..self.hp_len])?; }
        let wc = b.param(self.dac, P_WCAPS)?;
        b.cmd(self.dac, v12(SET_POWER, 0))?;
        b.unmute(self.dac, self.afg, wc, None)?;
        if self.vendor == 0x11D4_194A { b.cmd(self.dac, v4(SET_AMP_GAIN, 0xB027))?; } // 0 dB, sem mudo (como os verbs do Linux)
        b.cmd(self.dac, v12(SET_CHANNEL_STREAM, stream_tag << 4))?;
        b.cmd(self.dac, v4(SET_STREAM_FORMAT, fmt))?;
        b.cmd(self.pin, v12(SET_PIN_CTL, self.pin_ctl))?;
        for &e in &self.eapd_off[..self.n_eapd_off] { b.cmd(e, v12(SET_EAPD, 0))?; }
        if self.eapd { b.cmd(self.pin, v12(SET_EAPD, 2))?; }
        Ok(())
    }

    /// Liga o caminho de entrada (mic → ADC) no stream `stream_tag` (1..15, diferente do da saída) e formato `fmt`.
    pub fn enable_input<H: Hal>(&self, b: &mut Bus<H>, stream_tag: u8, fmt: u16) -> Result<(), Error> {
        if stream_tag == 0 || stream_tag > 15 { return Err(Error::Argumento); }
        if self.adc == 0 { return Err(Error::Incompativel); }
        b.cmd(self.afg, v12(SET_POWER, 0))?;
        b.hops(self.afg, &self.in_path[..self.in_len])?;
        b.cmd(self.adc, v12(SET_POWER, 0))?;
        b.cmd(self.adc, v12(SET_CHANNEL_STREAM, stream_tag << 4))?;
        b.cmd(self.adc, v4(SET_STREAM_FORMAT, fmt))?;
        let wc = b.param(self.mic, P_WCAPS)?;
        b.cmd(self.mic, v12(SET_POWER, 0))?;
        b.unmute(self.mic, self.afg, wc, Some(0))?;
        let vref80 = b.param(self.mic, P_PINCAPS)? & (1 << 12) != 0; // bias de microfone a 80%
        b.cmd(self.mic, v12(SET_PIN_CTL, if vref80 { 0x24 } else { 0x20 }))?;
        Ok(())
    }

    /// Volume 0..=100 (0 = mudo) no primeiro amp de saída com passos, do DAC em direção ao pino.
    pub fn set_volume<H: Hal>(&self, b: &mut Bus<H>, percent: u8) -> Result<(), Error> {
        let pct = percent.min(100) as u32;
        let mut nodes = [0u8; MAX_PATH + 1];
        nodes[0] = self.dac;
        for i in 0..self.path_len { nodes[1 + i] = self.path[self.path_len - 1 - i].0; }
        for &nid in &nodes[..self.path_len + 1] {
            let wc = b.param(nid, P_WCAPS)?;
            if wc & 4 == 0 { continue; }
            let steps = (b.amp_caps(nid, self.afg, wc, P_OUTAMP)? >> 8) & 0x7F;
            if steps == 0 { continue; }
            let gain = (pct * steps / 100) as u16;
            return b.cmd(nid, v4(SET_AMP_GAIN, 0xB000 | if pct == 0 { 0x80 } else { 0 } | gain)).map(|_| ());
        }
        Err(Error::Incompativel)
    }

    /// Fone plugado? `None` se esse codec não tem fone com detecção.
    pub fn jack_sense<H: Hal>(&self, b: &mut Bus<H>) -> Result<Option<bool>, Error> {
        if self.hp_pin == 0 { return Ok(None); }
        if self.hp_trigger { b.cmd(self.hp_pin, v12(SET_PIN_SENSE, 0))?; b.h.delay_us(1000); }
        Ok(Some(b.cmd(self.hp_pin, v12(GET_PIN_SENSE, 0))? >> 31 != 0))
    }
    /// Chaveia: fone plugado liga o fone e cala o alto-falante (pino + EAPD); desplugado faz o inverso.
    pub fn jack_apply<H: Hal>(&self, b: &mut Bus<H>, plugged: bool) -> Result<(), Error> {
        if self.hp_pin == 0 { return Ok(()); }
        b.cmd(self.pin, v12(SET_PIN_CTL, if plugged { 0 } else { self.pin_ctl }))?;
        if self.eapd { b.cmd(self.pin, v12(SET_EAPD, if plugged { 0 } else { 2 }))?; }
        b.cmd(self.hp_pin, v12(SET_PIN_CTL, if plugged { 0xC0 } else { 0 })).map(|_| ())
    }

    /// Despeja o codec no log (estilo `alsa-info`): por widget, caps, config do BIOS, controle do pino, EAPD, amps, conexoes, energia; mais GPIO do AFG.
    /// Serve para comparar com os dumps publicados do AD1984A (nids 0x11 fone, 0x12 saida de linha, 0x16 alto-falante no HP 2133).
    pub fn dump<H: Hal>(&self, b: &mut Bus<H>) -> Result<(), Error> {
        let t = |a: core::fmt::Arguments| b.h.trace(a);
        t(format_args!("codec {}: id {:08x} afg {:#04x} saida: pino {:#04x} dac {:#04x} pin_ctl {:#04x} eapd {} fone {:#04x}", self.cad, self.vendor, self.afg, self.pin, self.dac, self.pin_ctl, self.eapd as u8, self.hp_pin));
        let sn = b.param(self.afg, P_SUBNODES)?;
        let (g, gd, gm, gr) = (b.param(self.afg, P_GPIO)?, b.cmd(self.afg, v12(GET_GPIO_DATA, 0))?, b.cmd(self.afg, v12(GET_GPIO_MASK, 0))?, b.cmd(self.afg, v12(GET_GPIO_DIR, 0))?);
        b.h.trace(format_args!("  gpio caps {:08x} dado {:02x} mascara {:02x} direcao {:02x}", g, gd, gm, gr));
        for nid in (sn >> 16) & 0xFF..((sn >> 16) & 0xFF) + (sn & 0xFF) {
            let nid = nid as u8;
            let wc = b.param(nid, P_WCAPS)?;
            let pw = b.cmd(nid, v12(GET_POWER, 0))?;
            let (oa, ia) = (b.param(nid, P_OUTAMP)?, b.param(nid, P_INAMP)?);
            b.h.trace(format_args!("  nid {:02x} tipo {} wcaps {:08x} pot {:x} outamp {:08x} inamp {:08x}", nid, (wc >> 20) & 0xF, wc, pw & 0xF, oa, ia));
            if (wc >> 20) & 0xF == 0 {
                let (pcm, st) = (b.param(nid, 0x0A)?, b.param(nid, 0x0B)?);
                b.h.trace(format_args!("       dac: taxas/bits {:08x} formatos {:08x}", pcm, st));
            }
            if Widget::from_caps(wc) == Widget::Pin {
                let (pc, cfg, ctl, ea) = (b.param(nid, P_PINCAPS)?, b.cmd(nid, v12(GET_CONFIG_DEFAULT, 0))?, b.cmd(nid, v12(GET_PIN_CTL, 0))?, b.cmd(nid, v12(GET_EAPD, 0))?);
                b.h.trace(format_args!("       pino: caps {:08x} cfg {:08x} ctl {:02x} eapd {:02x}", pc, cfg, ctl & 0xFF, ea & 0xFF));
            }
            let (cs, n) = b.conns(nid)?;
            if n > 0 { b.h.trace(format_args!("       conexoes {:02x?} sel {:02x}", &cs[..n], b.cmd(nid, v12(GET_CONN_SEL, 0))? & 0xFF)); }
        }
        Ok(())
    }

    /// Uma linha de diagnostico: amps lidos de volta ao longo do caminho, stream/formato do DAC, pino, EAPD, GPIO.
    pub fn diag<H: Hal>(&self, b: &mut Bus<H>) -> Result<(), Error> {
        let ga = |b: &mut Bus<H>, nid: u8, p: u16| b.cmd(nid, v4(0xB, p)).map(|x| x & 0xFF);
        let dac = ga(b, self.dac, 0xA000)?;
        let pin = ga(b, self.pin, 0xA000)?;
        let (mut mi, mut mn) = (0xFFu32, 0u8);
        for &(nid, idx) in &self.path[..self.path_len] { let w = b.param(nid, P_WCAPS)?; if w & 2 != 0 { mi = ga(b, nid, 0x2000 | idx as u16)?; mn = nid; } }
        let (st, fm) = (b.cmd(self.dac, v12(0xF06, 0))? & 0xFF, b.cmd(self.dac, v4(0xA, 0))? & 0xFFFF);
        let (pc, ea, gd) = (b.cmd(self.pin, v12(GET_PIN_CTL, 0))? & 0xFF, b.cmd(self.pin, v12(GET_EAPD, 0))? & 0xFF, b.cmd(self.afg, v12(GET_GPIO_DATA, 0))? & 0xFF);
        let pw = b.cmd(self.dac, v12(GET_POWER, 0))? & 0xF;
        b.h.trace(format_args!("diag: dacamp {:02x} mixin[{:02x}] {:02x} pinamp {:02x} dac stream {:02x} fmt {:04x} pot {:x} pinctl {:02x} eapd {:02x} gpio {:02x}", dac, mn, mi, pin, st, fm, pw, pc, ea, gd));
        Ok(())
    }

    /// DIAGNOSTICO: liga todos os DACs e mixers. `mask`: pinos de saida ligados (bit0=0x11, bit1=0x12, bit2=0x13, bit3=0x16); 0xFF = todos.
    pub fn abre_tudo<H: Hal>(&self, b: &mut Bus<H>, tag: u8, fmt: u16, mask: u8) -> Result<(), Error> {
        let sn = b.param(self.afg, P_SUBNODES)?;
        for n in (sn >> 16) & 0xFF..((sn >> 16) & 0xFF) + (sn & 0xFF) {
            let nid = n as u8;
            let wc = b.param(nid, P_WCAPS)?;
            let ty = (wc >> 20) & 0xF;
            if ty == 1 || ty >= 5 { continue; }
            b.cmd(nid, v12(SET_POWER, 0))?;
            if ty == 0 {
                b.cmd(nid, v12(SET_CHANNEL_STREAM, tag << 4))?;
                b.cmd(nid, v4(SET_STREAM_FORMAT, fmt))?;
                b.unmute(nid, self.afg, wc, None)?;
                if self.vendor == 0x11D4_194A { b.cmd(nid, v4(SET_AMP_GAIN, 0xB027))?; }
            } else if ty == 2 || ty == 3 {
                let m = (b.param(nid, P_CONNLEN)? & 0x7F).min(8) as u8;
                for i in 0..m { b.unmute(nid, self.afg, wc, Some(i))?; }
            } else {
                let pc = b.param(nid, P_PINCAPS)?;
                if pc & 0x10 == 0 { continue; }
                let bit = match nid { 0x11 => 1, 0x12 => 2, 0x13 => 4, 0x16 => 8, _ => 0 };
                let on = mask == 0xFF || mask & bit != 0;
                b.unmute(nid, self.afg, wc, None)?;
                b.cmd(nid, v12(SET_PIN_CTL, if !on { 0 } else if pc & 8 != 0 { 0xC0 } else { 0x40 }))?;
                if pc & (1 << 16) != 0 { b.cmd(nid, v12(SET_EAPD, if on { 2 } else { 0 }))?; }
            }
        }
        Ok(())
    }

    /// DIAGNOSTICO: escreve o registrador EAPD/BTL de um pino (bit0 BTL, bit1 EAPD).
    pub fn set_eapd<H: Hal>(&self, b: &mut Bus<H>, nid: u8, v: u8) -> Result<(), Error> { b.cmd(nid, v12(SET_EAPD, v)).map(|_| ()) }

    /// DIAGNOSTICO: escreve um coeficiente do AFG (o driver ADI do 2133 faz idx 0x4DFD <- 0x6100 antes de tudo). Devolve a leitura de volta.
    pub fn set_coef<H: Hal>(&self, b: &mut Bus<H>, idx: u16, val: u16) -> Result<u32, Error> {
        b.cmd(self.afg, v4(SET_COEF_INDEX, idx))?;
        b.cmd(self.afg, v4(SET_PROC_COEF, val))?;
        b.cmd(self.afg, v4(SET_COEF_INDEX, idx))?;
        b.cmd(self.afg, v4(GET_PROC_COEF, 0))
    }

    /// DIAGNOSTICO: escolhe a entrada `i` de um seletor/mixer e liga o widget (D0).
    pub fn set_sel<H: Hal>(&self, b: &mut Bus<H>, nid: u8, i: u8) -> Result<(), Error> {
        b.cmd(nid, v12(SET_POWER, 0))?;
        b.cmd(nid, v12(SET_CONN_SEL, i)).map(|_| ())
    }

    /// GPIOs do AFG como saída (alguns laptops ligam o amplificador do alto-falante por aqui): `mask` = bits usados, `data` = nível.
    pub fn set_gpio<H: Hal>(&self, b: &mut Bus<H>, mask: u8, data: u8) -> Result<(), Error> {
        b.cmd(self.afg, v12(SET_GPIO_MASK, mask))?;
        b.cmd(self.afg, v12(SET_GPIO_DIR, mask))?;
        b.cmd(self.afg, v12(SET_GPIO_DATA, data & mask)).map(|_| ())
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn coef_e_seletor() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        k.set_coef(&mut b, 0x4DFD, 0x6100).unwrap(); k.set_sel(&mut b, 0x0F, 1).unwrap();
        tem(&f, &[verb(0, k.afg, v4(SET_COEF_INDEX, 0x4DFD)), verb(0, k.afg, v4(SET_PROC_COEF, 0x6100)), verb(0, k.afg, v4(GET_PROC_COEF, 0)), verb(0, 0x0F, v12(SET_CONN_SEL, 1))]);
    }
    use crate::fake::Fake;
    fn sobe() -> (Fake, Controller, Rings) {
        let mut f = Fake::new(0x40); let c = f.controller(); let r = Rings::init(&c, &mut f).unwrap(); (f, c, r)
    }
    fn tem(f: &Fake, vs: &[u32]) { let l = f.log.borrow(); for v in vs { assert!(l.contains(v), "faltou verb {:08x}", v); } }
    #[test] fn descobre() {
        let (f, c, mut r) = sobe();
        let k = Codec::discover(&mut Bus { r: &mut r, c: &c, h: &f, cad: 0 }).unwrap();
        assert_eq!((k.vendor, k.afg, k.dac, k.pin, k.pin_ctl, k.path_len, k.eapd), (0x11D4_194A, 1, 2, 3, 0x40, 1, true));
        assert_eq!(k.path[0], (3, 0));
        assert_eq!((k.hp_pin, k.hp_len, k.adc, k.mic, k.in_len), (4, 1, 5, 6, 1));
    }
    #[test] fn habilita_saida() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        f.log.borrow_mut().clear();
        k.enable_output(&mut b, 1, 0x4011).unwrap();
        tem(&f, &[verb(0, 2, v12(SET_CHANNEL_STREAM, 0x10)), verb(0, 2, v4(SET_STREAM_FORMAT, 0x4011)),
                  verb(0, 2, v4(SET_AMP_GAIN, 0xB01F)), verb(0, 3, v12(SET_PIN_CTL, 0x40)), verb(0, 3, v12(SET_EAPD, 2)),
                  verb(0, 4, v12(SET_POWER, 0))]); // caminho do fone também fica pronto
    }
    #[test] fn habilita_entrada() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        f.log.borrow_mut().clear();
        k.enable_input(&mut b, 2, 0x4011).unwrap();
        tem(&f, &[verb(0, 5, v12(SET_CHANNEL_STREAM, 0x20)), verb(0, 5, v4(SET_STREAM_FORMAT, 0x4011)),
                  verb(0, 5, v4(SET_AMP_GAIN, 0x701F)), verb(0, 6, v12(SET_PIN_CTL, 0x24))]);
    }
    #[test] fn volume() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        k.set_volume(&mut b, 50).unwrap(); k.set_volume(&mut b, 0).unwrap(); k.set_volume(&mut b, 200).unwrap();
        tem(&f, &[verb(0, 2, v4(SET_AMP_GAIN, 0xB00F)), verb(0, 2, v4(SET_AMP_GAIN, 0xB080)), verb(0, 2, v4(SET_AMP_GAIN, 0xB01F))]);
    }
    #[test] fn fone() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        assert_eq!(k.jack_sense(&mut b), Ok(Some(false)));
        f.hp.set(true);
        assert_eq!(k.jack_sense(&mut b), Ok(Some(true)));
        k.jack_apply(&mut b, true).unwrap();
        tem(&f, &[verb(0, 3, v12(SET_PIN_CTL, 0)), verb(0, 3, v12(SET_EAPD, 0)), verb(0, 4, v12(SET_PIN_CTL, 0xC0))]);
    }
    #[test] fn dump_roda_e_desliga_eapd_dos_outros() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        k.dump(&mut b).unwrap();
        for &e in &k.eapd_off[..k.n_eapd_off] { assert_ne!(e, k.pin); }
    }
    #[test] fn diag_roda_e_dac_ad1984a_a_0db() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        k.enable_output(&mut b, 1, 0x4011).unwrap();
        k.diag(&mut b).unwrap();
        tem(&f, &[verb(0, k.dac, v4(SET_AMP_GAIN, 0xB027))]);
    }
    #[test] fn abre_tudo_roda() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        k.abre_tudo(&mut b, 1, 0x4011, 0xFF).unwrap();
        k.abre_tudo(&mut b, 1, 0x4011, 8).unwrap();
        tem(&f, &[verb(0, k.dac, v12(SET_CHANNEL_STREAM, 0x10))]);
    }
    #[test] fn tag_invalida() {
        let (f, c, mut r) = sobe();
        let mut b = Bus { r: &mut r, c: &c, h: &f, cad: 0 };
        let k = Codec::discover(&mut b).unwrap();
        assert_eq!(k.enable_output(&mut b, 0, 0x4011), Err(Error::Argumento));
        assert_eq!(k.enable_input(&mut b, 16, 0x4011), Err(Error::Argumento));
    }
}
