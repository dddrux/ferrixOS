//! Atalho nativo do Little Big City: `s.a([I[IIIIZZ)[I` (cinza / alfa dos sprites), antes em bytecode.
//! So substitui o metodo se o bytecode for exatamente o desta versao do jogo (tamanho + FNV-1a). Tambem `m`: decodificador de sprites e giro/espelho.
use crate::vm::{Nat, Obj, Th, Valor, Vm};
use alloc::vec::Vec;

pub fn atalho(classe: &str, desc: &str, cod: &[u8]) -> Option<Nat> {
    let (hash, f): (u32, Nat) = match (classe, desc, cod.len()) {
        ("s", "([I[IIIIZZ)[I", 407) => (0x7fcdc7a0, cinza),
        ("m", "([IIII[I)[I", 438) => (0xc01e4816, girar),
        ("m", "(I[BIII)Z", 1084) => (0xca6db90c, decodificar),
        _ => return None,
    };
    let h = cod.iter().fold(0x811c_9dc5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    if h == hash { Some(f) } else { None }
}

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

const FORA: Th = Th::Throw("java/lang/ArrayIndexOutOfBoundsException");

/// `m.b` (ou `m.g`): buffer estatico de 10000 pixels, criado no primeiro uso.
fn buffer(vm: &mut Vm, nome: &str) -> Result<Valor, Th> {
    let atual = *vm.estatico_mut("m", nome, "[I").ok_or(Th::Fatal("lbc: estatico"))?;
    if atual.r() != 0 { return Ok(atual) }
    let v = Valor::R(vm.alloc(Obj::Is(alloc::vec![0; 10000])));
    *vm.estatico_mut("m", nome, "[I").ok_or(Th::Fatal("lbc: estatico"))? = v;
    Ok(v)
}
fn ints(vm: &mut Vm, r: Valor) -> Result<&mut Vec<i32>, Th> { match vm.obj_mut(r.r())? { Obj::Is(v) => Ok(v), _ => Err(Th::Fatal("lbc: int[]")) } }

/// args: origem, w, h, transformacao (1..7).
fn girar(vm: &mut Vm, a: &[Valor]) -> Result<Option<Valor>, Th> {
    let (org, w, h, t) = (a[0], a[1].i() as isize, a[2].i() as isize, a[3].i() & 7);
    if t == 0 { return Ok(Some(org)) }
    let b = *vm.estatico_mut("m", "b", "[I").ok_or(Th::Fatal("lbc: estatico"))?;
    let dst = buffer(vm, if org.r() != b.r() || org.r() == 0 { "b" } else { "g" })?;
    let n = w.checked_mul(h).ok_or(FORA)?;
    if w <= 0 || h <= 0 { return Ok(Some(dst)) }
    let mut saida = core::mem::take(ints(vm, dst)?);
    let ok = (|| {
        let o = match vm.obj(org.r()) { Ok(Obj::Is(o)) => o, _ => return false };
        let n = n as usize;
        let (Some(o), Some(s)) = (o.get(..n), saida.get_mut(..n)) else { return false };
        // destino de tras para a frente, em linhas de `w`: (inicio na origem da 1a linha, passo por linha, passo por coluna)
        let (ini, linha, col) = match t {
            1 => (w * (h - 1), -w, 1),
            2 => { for (d, l) in s.chunks_exact_mut(w as usize).rev().zip(o.chunks_exact(w as usize)) { d.copy_from_slice(l) } return true }
            3 => { s.iter_mut().zip(o.iter().rev()).for_each(|(d, &p)| *d = p); return true }
            4 => (h - 1, -1, h),
            5 => (0, 1, h),
            6 => (n as isize - 1, -1, -h),
            _ => (n as isize - h, 1, -h),
        };
        let mut base = ini;
        for l in s.chunks_exact_mut(w as usize).rev() {
            let mut p = base;
            for d in l.iter_mut().rev() { let Some(&v) = o.get(p as usize) else { return false }; *d = v; p += col; }
            base += linha;
        }
        true
    })();
    *ints(vm, dst)? = saida;
    if ok { Ok(Some(dst)) } else { Err(FORA) }
}

/// Formatos de sprite (campo `b:S` do jogo). `None` = leu ou escreveu fora de um vetor.
fn expandir(fmt: i16, d: &[i8], mut off: usize, n: i32, pal: &[i32], mascara: i32, desloc: i32, out: &mut [i32]) -> Option<()> {
    let mut pos = 0usize;
    let n_px = usize::try_from(n).unwrap_or(0);
    macro_rules! u8_ { () => {{ let v = *d.get(off)? as u8 as usize; off += 1; v }} }
    macro_rules! cor { ($i:expr) => { *pal.get($i)? } }
    macro_rules! poe { ($v:expr) => {{ let v = $v; *out.get_mut(pos)? = v; pos += 1; }} }
    match fmt {
        25840 => while pos < n_px {
            let c = u8_!() as i32; let px = cor!((c & mascara) as usize);
            let r = (c >> (desloc & 31)) as usize + 1; out.get_mut(pos..pos + r)?.fill(px); pos += r;
        },
        10225 => while pos < n_px {
            let c = u8_!();
            if c > 127 { let px = cor!(u8_!()); let r = c - 128; out.get_mut(pos..pos + r)?.fill(px); pos += r } else { poe!(cor!(c)) }
        },
        // 22258: repeticao (>= 0) ou literais (negativo); o laco original roda ao menos uma vez
        22258 => while pos < n_px {
            let c = *d.get(off)?; off += 1;
            if c < 0 { for _ in 0..(c as i32 + 128).max(1) { poe!(cor!(u8_!())) } }
            else { let px = cor!(u8_!()); for _ in 0..(c as i32).max(1) { poe!(px) } }
        },
        5632 => for _ in 0..(n.wrapping_add(if n & 1 == 0 { 0 } else { 2 }) >> 1).max(0) {
            let c = u8_!(); poe!(cor!(c >> 4)); poe!(cor!(c & 15));
        },
        1024 => for _ in 0..(n.wrapping_add(if n & 3 == 0 { 0 } else { 4 }) >> 2).max(0) {
            let c = u8_!(); for s in [6, 4, 2, 0] { poe!(cor!((c >> s) & 3)) }
        },
        512 => for _ in 0..(n.wrapping_add(if n & 7 == 0 { 0 } else { 8 }) >> 3).max(0) {
            let c = u8_!(); for s in [7, 6, 5, 4, 3, 2, 1, 0] { poe!(cor!((c >> s) & 1)) }
        },
        22018 => for _ in 0..n_px { poe!(cor!(u8_!())) },
        -23198 => for _ in 0..n_px { let al = u8_!() as i32; poe!(al << 24 | (cor!(u8_!()) & 0xFF_FFFF)) },
        -23978 => {
            while pos < n_px {
                let c = u8_!();
                if c > 127 { for _ in 0..c - 128 { poe!(cor!(u8_!())) } }
                else { let px = cor!(u8_!()); out.get_mut(pos..pos + c)?.fill(px); pos += c }
            }
            pos = 0;
            while pos < n_px {
                let mut al = u8_!() as i32; let mut r = 1;
                if al == 254 { r = u8_!(); al = u8_!() as i32 }
                for _ in 0..r { let p = out.get_mut(pos)?; *p = al << 24 | (*p & 0xFF_FFFF); pos += 1 }
            }
        }
        _ => {}
    }
    Some(())
}

/// args: this, indice do modulo, dados, inicio, w, h. Escreve em `m.b`.
fn decodificar(vm: &mut Vm, a: &[Valor]) -> Result<Option<Valor>, Th> {
    let (this, idx, dados, off) = (a[0], a[1].i(), a[2], a[3].i());
    let n = a[4].i().wrapping_mul(a[5].i());
    let saida_r = buffer(vm, "b")?;
    let campo = |vm: &Vm, nome, desc| vm.campo_nome(this, nome, desc).ok_or(Th::Fatal("lbc: campo"));
    let (e, pal_i, tudo) = (campo(vm, "e", "I")?.i(), campo(vm, "D", "I")?.i(), campo(vm, "a", "[[[I")?);
    let fmt = campo(vm, "b", "S")?.i() as i16;
    let i = usize::try_from(idx).map_err(|_| FORA)?;
    // paleta = a[idx][D], se existir
    let mut pal = 0;
    if pal_i >= 0 && pal_i < e && tudo.r() != 0 {
        let Obj::Rs(l1) = vm.obj(tudo.r())? else { return Err(Th::Fatal("lbc: paletas")) };
        let l2 = *l1.get(i).ok_or(FORA)?;
        let Obj::Rs(l2) = vm.obj(l2)? else { return Err(Th::Fatal("lbc: paletas")) };
        pal = l2.get(pal_i as usize).copied().unwrap_or(0);
    }
    if pal == 0 { return Ok(Some(Valor::I(0))) }
    let (mut mascara, mut desloc) = (0, 0);
    if fmt == 25840 {
        for (nome, v) in [("j", &mut mascara), ("k", &mut desloc)] {
            let r = campo(vm, nome, "[I")?; *v = *ints(vm, r)?.get(i).ok_or(FORA)?;
        }
    }
    let mut saida = core::mem::take(ints(vm, saida_r)?);
    let inicio = usize::try_from(off).ok();
    let ok = match (vm.obj(dados.r()), vm.obj(pal), inicio) {
        (Ok(Obj::Bs(d)), Ok(Obj::Is(p)), Some(o)) => expandir(fmt, d, o, n, p, mascara, desloc, &mut saida).is_some(),
        _ => false,
    };
    *ints(vm, saida_r)? = saida;
    if ok { Ok(Some(Valor::I(1))) } else { Err(FORA) }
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

/// Compara os atalhos com o bytecode original do jogo, com dados aleatorios (pula se o .jar nao estiver em extras/).
#[cfg(test)]
mod diferencial {
    use crate::{midlet::Midlet, vm::{Obj, Valor, Vm, SEM_ATALHO}};
    use alloc::{vec, vec::Vec};
    use core::sync::atomic::Ordering::Relaxed;
    fn ints(vm: &Vm, r: Valor) -> Vec<i32> { match vm.obj(r.r()) { Ok(Obj::Is(v)) => v.clone(), _ => panic!("int[]") } }
    fn novo(vm: &mut Vm, o: Obj) -> Valor { let r = Valor::R(vm.alloc(o)); vm.raizes.push(r.r()); r }
    fn poe(vm: &mut Vm, obj: Valor, nome: &str, desc: &str, v: Valor) {
        let i = vm.indice_campo(obj, nome, desc).expect(nome);
        if let Ok(Obj::Inst { f, .. }) = vm.obj_mut(obj.r()) { f[i] = v }
    }
    #[test]
    fn iguais_ao_bytecode() {
        let Ok(jar) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../extras/LBC_EN_240x320_TS.jar")) else { return };
        let mut m = Midlet::abrir(jar, None, 0).unwrap();
        let vm = &mut m.vm;
        let mut s = 7u32;
        let mut rnd = move || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s };
        let buf = |vm: &mut Vm| *vm.estatico_mut("m", "b", "[I").unwrap();
        let o = vm.novo_obj("m").unwrap(); vm.raizes.push(o); let this = Valor::R(o);
        let pal = novo(vm, Obj::Is((0..256).map(|_| rnd() as i32).collect()));
        let l2 = novo(vm, Obj::Rs(vec![pal.r()]));
        let l1 = novo(vm, Obj::Rs(vec![l2.r()]));
        let mask = novo(vm, Obj::Is(vec![15])); let shift = novo(vm, Obj::Is(vec![4]));
        for (n, d, v) in [("a", "[[[I", l1), ("e", "I", Valor::I(1)), ("D", "I", Valor::I(0)), ("j", "[I", mask), ("k", "[I", shift)] { poe(vm, this, n, d, v) }
        for fmt in [25840i16, 10225, 22258, 5632, 1024, 512, 22018, -23198, -23978] {
            poe(vm, this, "b", "S", Valor::I(fmt as i32));
            for (w, h) in [(16, 8), (13, 5), (1, 1)] {
                // bytes pequenos nos formatos com repeticao, para caber no buffer
                let dados = novo(vm, Obj::Bs((0..8000).map(|_| rnd() as i8).collect()));
                let args = [this, Valor::I(0), dados, Valor::I(3), Valor::I(w), Valor::I(h)];
                let mut r = Vec::new();
                for sem in [true, false] {
                    SEM_ATALHO.store(sem, Relaxed);
                    let b = buf(vm); if b.r() != 0 { if let Ok(Obj::Is(v)) = vm.obj_mut(b.r()) { v.fill(0) } }
                    let res = vm.chamar("m", "a", "(I[BIII)Z", &args).map(|v| v.map(|v| v.i())).map_err(|_| ());
                    let b = buf(vm); r.push((res, ints(vm, b)));
                }
                assert!(r[0] == r[1], "formato {fmt} {w}x{h}: {:?} {:?}", r[0].0, r[1].0);
            }
        }
        for t in 0..8 {
            for (w, h) in [(16, 8), (5, 13), (1, 1), (1, 9)] {
                let org = novo(vm, Obj::Is((0..(w * h)).map(|_| rnd() as i32).collect()));
                let args = [org, Valor::I(w), Valor::I(h), Valor::I(t), Valor::R(0)];
                let mut r = Vec::new();
                for sem in [true, false] {
                    SEM_ATALHO.store(sem, Relaxed);
                    let b = buf(vm); if let Ok(Obj::Is(v)) = vm.obj_mut(b.r()) { v.fill(0) }
                    let v = vm.chamar("m", "a", "([IIII[I)[I", &args).unwrap().unwrap(); r.push(ints(vm, v));
                }
                assert!(r[0] == r[1], "giro {t} {w}x{h}");
            }
        }
    }
}
