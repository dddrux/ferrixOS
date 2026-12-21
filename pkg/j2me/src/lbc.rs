//! Atalho nativo do Little Big City: `s.a([I[IIIIZZ)[I` (cinza / alfa dos sprites), antes em bytecode.
//! So substitui o metodo se o bytecode for exatamente o desta versao do jogo (tamanho + FNV-1a).
use crate::vm::{Nat, Obj, Th, Valor, Vm};

pub fn atalho(classe: &str, desc: &str, cod: &[u8]) -> Option<Nat> {
    let igual = classe == "s" && desc == "([I[IIIIZZ)[I" && cod.len() == 407
        && cod.iter().fold(0x811c_9dc5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193)) == HASH;
    if igual { Some(cinza) } else { None }
}
const HASH: u32 = 0x7fcdc7a0;

fn pixel(p: i32, sat: i32, alfa: i32, magenta: bool, mantem_alfa: bool) -> i32 {
    const ALTO: i32 = 0xFFFF_0000u32 as i32;
    let r = (p >> 16) & 255;
    let cinza = r << 16 | r << 8 | r;
    if alfa < 0 {
        if sat <= 0 { return (p & ALTO) | r << 8 | r }
        let mix = |c: i32| (r + (((c & 255) - r).wrapping_mul(sat) >> 8)) & 255;
        return (p & ALTO) | mix(p >> 8) << 8 | mix(p);
    }
    if mantem_alfa { let a = ((p as u32 >> 24) as i32).wrapping_mul(alfa) >> 8; return (a & 255) << 24 | cinza }
    if magenta && p & 0x00FF_00FF == 0x00FF_00FF { return 0 }
    alfa << 24 | cinza
}

/// args: origem, destino, n, saturacao, alfa, magenta, mantem_alfa. Retorna o destino (ou a origem se sat >= 255).
fn cinza(vm: &mut Vm, a: &[Valor]) -> Result<Option<Valor>, Th> {
    const FORA: Th = Th::Throw("java/lang/ArrayIndexOutOfBoundsException");
    let (org, dst, n, sat, alfa) = (a[0], a[1], a[2].i(), a[3].i(), a[4].i());
    let (magenta, mantem) = (a[5].i() != 0, a[6].i() != 0);
    if alfa < 0 && sat >= 255 { return Ok(Some(org)) }
    if alfa >= 0 { vm.estatico_bool("s", "L") }
    if n == 0 { return Ok(Some(dst)) }
    let n = usize::try_from(n).map_err(|_| FORA)?;
    let mut saida = match vm.obj_mut(dst.r())? { Obj::Is(v) => core::mem::take(v), _ => return Err(Th::Fatal("lbc: destino")) };
    let conv = |p: i32| pixel(p, sat, alfa, magenta, mantem);
    let ok = if org.r() == dst.r() {
        saida.get_mut(..n).map(|s| s.iter_mut().for_each(|p| *p = conv(*p))).is_some()
    } else {
        match vm.obj(org.r()) {
            Ok(Obj::Is(o)) => match (o.get(..n), saida.get_mut(..n)) { (Some(o), Some(s)) => { s.iter_mut().zip(o).for_each(|(s, &p)| *s = conv(p)); true } _ => false },
            _ => false,
        }
    };
    if let Obj::Is(v) = vm.obj_mut(dst.r())? { *v = saida }
    if ok { Ok(Some(dst)) } else { Err(FORA) }
}

#[cfg(test)]
mod testes {
    use super::pixel;
    #[test]
    fn mesma_conta_do_bytecode() {
        let p = 0x80C0_4020u32 as i32;
        assert_eq!(pixel(p, 0, -1, false, false) as u32, 0x80C0_C0C0);
        assert_eq!(pixel(p, 128, -1, false, false) as u32, 0x80C0_8070);
        assert_eq!(pixel(p, 0, 128, false, true) as u32, 0x40C0_C0C0);
        assert_eq!(pixel(p, 0, 255, false, false) as u32, 0xFFC0_C0C0);
        assert_eq!(pixel(0x00FF_00FF, 0, 255, true, false), 0);
    }
}
