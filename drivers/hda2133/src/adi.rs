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
    if ok {
        let _ = estado(b, "antes");          // estado deixado pelo BIOS/outro SO: compare boot frio x depois do Windows
        apply(b)?;
        let _ = acordar(b);
        let _ = estado(b, "depois");
    }
    Ok(ok)
}
/// Uma linha de log com o que o Windows costuma deixar para tras: GPIO do AFG (GPIO1 = mudo do amplificador), EAPD e controle dos pinos 0x16 (alto-falante), 0x11 (fone), 0x12 (saida de linha), energia.
pub fn estado<H: Hal>(b: &mut Bus<H>, quando: &str) -> Result<(), Error> {
    use crate::codec::{GET_EAPD, GET_GPIO_DATA, GET_GPIO_DIR, GET_GPIO_MASK, GET_PIN_CTL, GET_POWER};
    let (gd, gm, gr, pw) = (b.cmd(1, v12(GET_GPIO_DATA, 0))? & 0xFF, b.cmd(1, v12(GET_GPIO_MASK, 0))? & 0xFF, b.cmd(1, v12(GET_GPIO_DIR, 0))? & 0xFF, b.cmd(1, v12(GET_POWER, 0))? & 0xF);
    let (e16, e11, e12) = (b.cmd(0x16, v12(GET_EAPD, 0))? & 0xFF, b.cmd(0x11, v12(GET_EAPD, 0))? & 0xFF, b.cmd(0x12, v12(GET_EAPD, 0))? & 0xFF);
    let (c16, c11, c12) = (b.cmd(0x16, v12(GET_PIN_CTL, 0))? & 0xFF, b.cmd(0x11, v12(GET_PIN_CTL, 0))? & 0xFF, b.cmd(0x12, v12(GET_PIN_CTL, 0))? & 0xFF);
    b.h.trace(format_args!("hda: estado {}: gpio dado {:02x} mascara {:02x} dir {:02x} | eapd 16/11/12 = {:02x}/{:02x}/{:02x} | pinctl 16/11/12 = {:02x}/{:02x}/{:02x} | energia afg D{}", quando, gd, gm, gr, e16, e11, e12, c16, c11, c12, pw));
    Ok(())
}
/// "Acorda" o amplificador do alto-falante como o driver do Windows deixa: no AD1984A da HP o GPIO1 do AFG e o mudo do amplificador
/// (dado 1 = mudo, 0 = som; Linux `ad1884_fixup_hp_eapd`) e o EAPD do NID 0x16 e o unico controle das saidas (bug 66321).
/// Faz a borda mudo -> som e religa o EAPD, em vez de depender do nivel que o boot anterior deixou.
pub fn acordar<H: Hal>(b: &mut Bus<H>) -> Result<(), Error> {
    use crate::codec::{SET_EAPD, SET_GPIO_DATA, SET_GPIO_DIR, SET_GPIO_MASK};
    b.cmd(1, v12(SET_GPIO_MASK, 0x02))?; b.cmd(1, v12(SET_GPIO_DIR, 0x02))?;
    b.cmd(1, v12(SET_GPIO_DATA, 0x02))?; b.cmd(0x16, v12(SET_EAPD, 0))?;       // amplificador mudo/desligado
    b.h.delay_us(30_000);
    b.cmd(1, v12(SET_GPIO_DATA, 0x00))?; b.cmd(0x16, v12(SET_EAPD, 2))?;       // libera o mudo e liga o EAPD
    b.h.delay_us(20_000);
    Ok(())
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
