//! Init do driver ADI (engenharia reversa do sp42834, variante "s_class_no_enhancedmastermute": HP 103C:3030/3056).
//! Cada palavra e (nid << 20) | verbo, como sai da tabela extraida.
use crate::{codec::Bus, corb::v12, hw::Error, Hal};
const GET_SUBSYSTEM: u32 = 0xF20;
pub const VERBS: [u32; 31] = [
    0x00154DFD, 0x00146100, 0x01570722, 0x01470722, 0x01170742, 0x01270742,
    0x00C3B027, 0x00D3B027, 0x00C3B027, 0x00D3B027, 0x0033B024, 0x0043B024,
    0x0133B080, 0x0113B000, 0x0163B000, 0x0213B080, 0x01437000, 0x01537000,
    0x00C70100, 0x00171602, 0x00171702, 0x00A37100, 0x02037317, 0x00370503,
    0x00D70503, 0x01471C20, 0x01571C2E, 0x01C71F41, 0x01171C1F, 0x01271F41,
    0x01671C10,
];
pub fn apply<H: Hal>(b: &mut Bus<H>) -> Result<(), Error> {
    for &w in VERBS.iter() { b.cmd(((w >> 20) & 0x7F) as u8, w & 0xF_FFFF)?; }
    Ok(())
}
/// So aplica nas maquinas cobertas por essa tabela; registra o ID no log.
pub fn init<H: Hal>(b: &mut Bus<H>) -> Result<bool, Error> {
    let id = b.cmd(1, v12(GET_SUBSYSTEM, 0))?;
    let ok = id == 0x103C_3030 || id == 0x103C_3056;
    b.h.trace(format_args!("hda: subsystem {:08x}, init ADI {}", id, if ok { "aplicado" } else { "nao aplicado" }));
    if ok { apply(b)?; }
    Ok(ok)
}
#[cfg(test)]
mod t {
    use super::*;
    use crate::{audio::Audio, corb::verb, fake::Fake, pcm::Format};
    #[test] fn verbos_no_fio() {
        let mut f = Fake::new(0x40);
        let mut a = Audio::start(&mut f, Format::CD).unwrap();
        f.log.borrow_mut().clear();
        apply(&mut Bus { r: &mut a.rings, c: &a.ctl, h: &f, cad: 0 }).unwrap();
        let l = f.log.borrow();
        assert_eq!(l.len(), VERBS.len());
        assert_eq!((l[0], l[1]), (verb(0, 1, 0x54DFD), verb(0, 1, 0x46100)));
    }
}
