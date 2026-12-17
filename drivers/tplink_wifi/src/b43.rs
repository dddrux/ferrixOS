//! BCM4311 (nucleo 802.11 rev 13): liga o nucleo, carrega o microcodigo (etapa 1), aplica os initvals e identifica PHY e radio (etapa 2).
//! Sequencia e registradores conforme b43/ssb do Linux 6.6. Ainda NAO ha radio (init do PHY, canal, TX/RX).
//! A janela do BAR0 ja deve apontar para o nucleo 802.11.

pub trait Hw {
    fn r16(&mut self, off: usize) -> u16;
    fn r32(&mut self, off: usize) -> u32;
    fn w16(&mut self, off: usize, v: u16);
    fn w32(&mut self, off: usize, v: u32);
    fn cfg_r32(&mut self, off: u8) -> u32;
    fn cfg_w32(&mut self, off: u8, v: u32);
    fn delay_us(&mut self, us: u32);
}

const MACCTL: usize = 0x120; const IRQ_REASON: usize = 0x128;
const SHM_CTL: usize = 0x160; const SHM_DATA: usize = 0x164; const SHM_DATA_HI: usize = 0x166;
const IMSTATE: usize = 0xF90; const TMSLOW: usize = 0xF98; const TMSHIGH: usize = 0xF9C; const IDLOW: usize = 0xFF8;

const PSM_RUN: u32 = 0x2; const PSM_JMP0: u32 = 0x4; const SHM_EN: u32 = 0x100; const IHR_EN: u32 = 0x400;
const INFRA: u32 = 0x2_0000; const GMODE: u32 = 0x8000_0000;
const T_RESET: u32 = 1; const T_CLOCK: u32 = 0x1_0000; const T_FGC: u32 = 0x2_0000;
const PHYCLKEN: u32 = 0x4_0000; const PHYRESET: u32 = 0x8_0000; const T_GMODE: u32 = 0x2000_0000;
const CORE_FLAGS: u32 = T_GMODE | PHYCLKEN | PHYRESET;
const IM_ERR: u32 = 0x6_0000; const IM_BUSY: u32 = 0x180_0000; const IM_REJECT: u32 = 0x200_0000;
const SHM_UCODE: u32 = 0; const SHM_SHARED: u32 = 1; const SHM_SCRATCH: u32 = 2; const AUTOINC_W: u32 = 0x100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Erro { Firmware, SemNucleo, SemResposta(u32), Antigo(u16) }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versao { pub rev: u16, pub patch: u16, pub data: u16, pub hora: u16 }

const PHY_VER: usize = 0x3E0; const PHY0: usize = 0x3E6; const RADIO_CTL: usize = 0x3F6; const RADIO_HI: usize = 0x3F8; const RADIO_LO: usize = 0x3FA;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhyRadio { pub analog: u8, pub tipo: u8, pub phy_rev: u8, pub fabricante: u16, pub radio: u16, pub radio_rev: u8 }
pub struct Teste { pub ucode: Versao, pub etapa2: Option<PhyRadio>, pub sonda: Option<crate::phy_g::Sonda>, pub init: Option<Result<crate::ginit::G, u8>>, pub escuta: Option<crate::rx::Escuta> }

/// Percorre um arquivo de initvals ('i', versao 1, contagem BE): registros [offset|0x8000 = 32 bits][valor BE].
fn initvals(fw: &[u8], mut grava: impl FnMut(usize, u32, bool)) -> Result<(), Erro> {
    if fw.len() < 8 || fw[0] != b'i' || fw[1] != 1 { return Err(Erro::Firmware) }
    let mut p = &fw[8..];
    for _ in 0..u32::from_be_bytes([fw[4], fw[5], fw[6], fw[7]]) {
        let [a, b, resto @ ..] = p else { return Err(Erro::Firmware) };
        let off = u16::from_be_bytes([*a, *b]);
        let (larga, n) = (off & 0x8000 != 0, if off & 0x8000 != 0 { 4 } else { 2 });
        let off = (off & 0x7FFF) as usize;
        if resto.len() < n || off >= 0x1000 { return Err(Erro::Firmware) }
        grava(off, resto[..n].iter().fold(0, |v, &x| v << 8 | x as u32), larga);
        p = &resto[n..];
    }
    if p.is_empty() { Ok(()) } else { Err(Erro::Firmware) }
}

fn identifica<H: Hw>(h: &mut H, tabelas: [&[u8]; 2]) -> Result<PhyRadio, Erro> {
    for t in tabelas { initvals(t, |o, v, larga| if larga { h.w32(o, v) } else { h.w16(o, v as u16) })?; }
    h.w16(PHY0, 0); // liga o bloco analogico
    let p = h.r16(PHY_VER);
    h.w16(RADIO_CTL, 1); let _ = h.r16(RADIO_CTL); let lo = h.r16(RADIO_LO) as u32;
    h.w16(RADIO_CTL, 1); let _ = h.r16(RADIO_CTL); let id = lo | (h.r16(RADIO_HI) as u32) << 16;
    Ok(PhyRadio { analog: (p >> 12) as u8, tipo: (p >> 8) as u8 & 0xF, phy_rev: p as u8, fabricante: id as u16 & 0xFFF, radio: (id >> 12) as u16, radio_rev: (id >> 28) as u8 })
}

/// Confere o cabecalho b43 ('u', versao 1, tamanho BE) e devolve o corpo.
pub fn corpo_ucode(fw: &[u8]) -> Result<&[u8], Erro> {
    if fw.len() <= 8 || fw[0] != b'u' || fw[1] != 1 { return Err(Erro::Firmware) }
    let n = u32::from_be_bytes([fw[4], fw[5], fw[6], fw[7]]) as usize;
    if n != fw.len() - 8 || n % 4 != 0 { return Err(Erro::Firmware) }
    Ok(&fw[8..])
}

fn cristal<H: Hw>(h: &mut H) {
    const XTAL: u32 = 0x40; const PLL: u32 = 0x80;
    if h.cfg_r32(0xB0) & XTAL != 0 { return }
    let mut out = h.cfg_r32(0xB4) | XTAL | PLL;
    let oe = h.cfg_r32(0xB8) | XTAL | PLL;
    h.cfg_w32(0xB4, out); h.cfg_w32(0xB8, oe); h.delay_us(1000);
    out &= !PLL; h.cfg_w32(0xB4, out); h.delay_us(5000);
}

fn tms<H: Hw>(h: &mut H, v: u32) { h.w32(TMSLOW, v); let _ = h.r32(TMSLOW); h.delay_us(2); }

fn espera<H: Hw>(h: &mut H, reg: usize, mask: u32, ligado: bool) {
    for _ in 0..1000 { if (h.r32(reg) & mask != 0) == ligado { return } h.delay_us(10); }
}

fn desliga<H: Hw>(h: &mut H, flags: u32) {
    if h.r32(TMSLOW) & T_RESET != 0 { return }
    // bit REJECT depende da revisao do backplane
    let rej = match h.r32(IDLOW) >> 28 { 1 => 4, 0 | 4 | 5 | 6 | 7 => 2, _ => 6 };
    if h.r32(TMSLOW) & T_CLOCK != 0 {
        tms(h, rej | T_CLOCK);
        espera(h, TMSLOW, rej, true); espera(h, TMSHIGH, 4, false);
        let iniciador = h.r32(IDLOW) & 0x80 != 0;
        if iniciador { let v = h.r32(IMSTATE); h.w32(IMSTATE, v | IM_REJECT); espera(h, IMSTATE, IM_BUSY, false); }
        tms(h, T_FGC | T_CLOCK | rej | T_RESET | flags);
        if iniciador { let v = h.r32(IMSTATE); h.w32(IMSTATE, v & !IM_REJECT); }
    }
    tms(h, rej | T_RESET | flags);
}

fn liga<H: Hw>(h: &mut H) {
    desliga(h, CORE_FLAGS);
    tms(h, T_RESET | T_CLOCK | T_FGC | CORE_FLAGS);
    if h.r32(TMSHIGH) & 1 != 0 { h.w32(TMSHIGH, 0); }
    let im = h.r32(IMSTATE); if im & IM_ERR != 0 { h.w32(IMSTATE, im & !IM_ERR); }
    tms(h, T_CLOCK | T_FGC | CORE_FLAGS);
    tms(h, T_CLOCK | CORE_FLAGS);
    h.delay_us(2000);
    // tira o PHY do reset
    let v = (h.r32(TMSLOW) & !(PHYRESET | PHYCLKEN)) | T_FGC; tms(h, v); h.delay_us(1000);
    let v = (h.r32(TMSLOW) & !T_FGC) | PHYCLKEN; tms(h, v); h.delay_us(1000);
}

fn shm<H: Hw>(h: &mut H, rota: u32, palavra: u32) { h.w32(SHM_CTL, rota << 16 | palavra); }
/// Leitura/escrita de 16 bits na memoria compartilhada (`off` em bytes, par).
fn shm_off<H: Hw>(h: &mut H, off: u32) -> usize { shm(h, SHM_SHARED, off >> 2); if off & 3 == 0 { SHM_DATA } else { SHM_DATA_HI } }
pub(crate) fn shm_r16<H: Hw>(h: &mut H, off: u32) -> u16 { let r = shm_off(h, off); h.r16(r) }
pub(crate) fn shm_w16<H: Hw>(h: &mut H, off: u32, v: u16) { let r = shm_off(h, off); h.w16(r, v) }

fn microcodigo<H: Hw>(h: &mut H, corpo: &[u8]) -> Result<Versao, Erro> {
    h.w32(MACCTL, IHR_EN | SHM_EN | GMODE | INFRA);
    h.w32(MACCTL, IHR_EN | SHM_EN | GMODE | INFRA | PSM_JMP0);
    for i in 0..64 { shm(h, SHM_SCRATCH, i); h.w16(SHM_DATA, 0); }
    for off in (0..4096).step_by(2) { let r = shm_off(h, off); h.w16(r, 0); }
    shm(h, SHM_UCODE | AUTOINC_W, 0);
    for w in corpo.chunks_exact(4) { h.w32(SHM_DATA, u32::from_be_bytes([w[0], w[1], w[2], w[3]])); h.delay_us(10); }
    h.w32(IRQ_REASON, !0);
    let c = h.r32(MACCTL); h.w32(MACCTL, (c & !PSM_JMP0) | PSM_RUN);
    let mut irq = 0;
    for _ in 0..20 { irq = h.r32(IRQ_REASON); if irq == 1 { break } h.delay_us(50_000); }
    if irq != 1 { return Err(Erro::SemResposta(irq)) }
    let v = Versao { rev: shm_r16(h, 0), patch: shm_r16(h, 2), data: shm_r16(h, 4), hora: shm_r16(h, 6) };
    if v.rev <= 0x128 { return Err(Erro::Antigo(v.rev)) }
    Ok(v)
}

/// Etapa 1 e, se `tabelas` (initvals, bsinitvals) vier, a 2. O nucleo volta desligado ao final, com ou sem sucesso.
pub fn testar<H: Hw>(h: &mut H, fw: &[u8], tabelas: Option<[&[u8]; 2]>, bfl: u32) -> Result<Teste, Erro> {
    let corpo = corpo_ucode(fw)?;
    for t in tabelas.iter().flatten() { initvals(t, |_, _, _| {})?; } // valida antes de tocar no chip
    cristal(h);
    if h.r32(TMSLOW) == !0 { return Err(Erro::SemNucleo) }
    liga(h);
    let c = h.r32(MACCTL); h.w32(MACCTL, c | GMODE | IHR_EN);
    let r = microcodigo(h, corpo).and_then(|ucode| { let etapa2 = match tabelas { Some(t) => Some(identifica(h, t)?), None => None }; let init = etapa2.map(|p| { let mut g = crate::ginit::G::novo(p.phy_rev, p.analog, p.radio_rev, bfl); crate::ginit::iniciar(h, &mut g).map(|_| g) }); let sonda = etapa2.map(|_| crate::phy_g::sonda(h)); let escuta = match init { Some(Ok(g)) => Some(crate::rx::escutar(h, &g)), _ => None }; Ok(Teste { ucode, etapa2, sonda, init, escuta }) });
    let c = h.r32(MACCTL); h.w32(MACCTL, c & !PSM_RUN);
    desliga(h, 0);
    r
}

#[cfg(test)] mod tests {
    use super::*;
    struct Fake { macctl: u32, tms: u32, shm: u32, up: Vec<u32>, iv: Vec<(usize, u32)>, irq: u32, mudo: bool }
    impl Hw for Fake {
        fn r16(&mut self, o: usize) -> u16 { match (self.shm, o) { (0x1_0000, SHM_DATA) => 410, (0x1_0000, SHM_DATA_HI) => 2160, (_, PHY_VER) => 0x4208, (_, RADIO_LO) => 0x017F, (_, RADIO_HI) => 0x8205, _ => 0 } }
        fn r32(&mut self, o: usize) -> u32 { match o { MACCTL => self.macctl, IRQ_REASON => self.irq, TMSLOW => self.tms, _ => 0 } }
        fn w16(&mut self, o: usize, v: u16) { if o == 0x20 { self.iv.push((o, v as u32)) } }
        fn w32(&mut self, o: usize, v: u32) {
            match o {
                MACCTL => { if v & PSM_RUN != 0 && !self.mudo && !self.up.is_empty() { self.irq = 1 } self.macctl = v }
                IRQ_REASON => self.irq &= !v, TMSLOW => self.tms = v, SHM_CTL => self.shm = v,
                SHM_DATA if self.shm == 0x100_0000 => self.up.push(v), 0x40 => self.iv.push((o, v)), _ => {}
            }
        }
        fn cfg_r32(&mut self, _: u8) -> u32 { 0 }
        fn cfg_w32(&mut self, _: u8, _: u32) {}
        fn delay_us(&mut self, _: u32) {}
    }
    fn fake(mudo: bool) -> Fake { Fake { macctl: 0, tms: T_RESET, shm: 0, up: vec![], iv: vec![], irq: 0, mudo } }
    const FW: [u8; 16] = [b'u', 1, 0, 0, 0, 0, 0, 8, 1, 2, 3, 4, 5, 6, 7, 8];
    const IV: [u8; 18] = [b'i', 1, 0, 0, 0, 0, 0, 2, 0, 0x20, 0x12, 0x34, 0x80, 0x40, 0xAA, 0xBB, 0xCC, 0xDD];
    #[test] fn carrega_le_versao_e_desliga() {
        let mut f = fake(false); let v = testar(&mut f, &FW, Some([&IV, &IV]), 0).unwrap();
        assert_eq!((v.ucode.rev, v.ucode.patch), (410, 2160)); let p = v.etapa2.unwrap(); assert_eq!((p.tipo, p.phy_rev, p.fabricante, p.radio, p.radio_rev), (2, 8, 0x17F, 0x2050, 8)); assert_eq!(f.iv, [(0x20, 0x1234), (0x40, 0xAABB_CCDD), (0x20, 0x1234), (0x40, 0xAABB_CCDD)]); assert_eq!(f.up, [0x0102_0304, 0x0506_0708]);
        assert!(f.tms & T_RESET != 0 && f.macctl & PSM_RUN == 0);
    }
    #[test] fn sem_resposta() { assert_eq!(testar(&mut fake(true), &FW, None, 0).err(), Some(Erro::SemResposta(0))); }
    #[test] fn rejeita_arquivo_cortado() { assert_eq!(corpo_ucode(&FW[..12]), Err(Erro::Firmware)); }
}
