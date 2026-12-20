//! `java.lang.Math` em ponto flutuante (sin/cos/sqrt/...) e `Float` bits sem libm: `core` não traz trigonometria em no_std.
//! Núcleos do fdlibm; precisão ~1e-15 para |x| razoável (jogos: ângulos, rotações, distâncias).
use crate::vm::{Nat, Th, Valor};

type Rs = Result<Option<Valor>, Th>;
const M: &str = "java/lang/Math";
const PI: f64 = core::f64::consts::PI;
const PIO2_1: f64 = 1.570_796_326_734_125_6; // 33 bits de pi/2
const PIO2_1T: f64 = 6.077_100_506_506_192e-11; // pi/2 - PIO2_1
const INV_PIO2: f64 = 0.636_619_772_367_581_4;

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let f: Nat = match (cls, nome, desc) {
        (M, "sin", "(D)D") => |_, a| dbl(sin(a[0].d())),
        (M, "cos", "(D)D") => |_, a| dbl(cos(a[0].d())),
        (M, "tan", "(D)D") => |_, a| dbl(sin(a[0].d()) / cos(a[0].d())),
        (M, "sqrt", "(D)D") => |_, a| dbl(sqrt(a[0].d())),
        (M, "toRadians", "(D)D") => |_, a| dbl(a[0].d() / 180.0 * PI),
        (M, "toDegrees", "(D)D") => |_, a| dbl(a[0].d() * 180.0 / PI),
        (M, "abs", "(F)F") => |_, a| Ok(Some(Valor::F(f32::from_bits(a[0].f().to_bits() & 0x7FFF_FFFF)))),
        (M, "abs", "(D)D") => |_, a| dbl(f64::from_bits(a[0].d().to_bits() & 0x7FFF_FFFF_FFFF_FFFF)),
        (M, "abs", "(J)J") => |_, a| Ok(Some(Valor::L(a[0].l().wrapping_abs()))),
        (M, "min", "(JJ)J") => |_, a| Ok(Some(Valor::L(a[0].l().min(a[1].l())))),
        (M, "max", "(JJ)J") => |_, a| Ok(Some(Valor::L(a[0].l().max(a[1].l())))),
        ("java/lang/Float", "floatToIntBits", "(F)I") => |_, a| Ok(Some(Valor::I(a[0].f().to_bits() as i32))),
        ("java/lang/Float", "intBitsToFloat", "(I)F") => |_, a| Ok(Some(Valor::F(f32::from_bits(a[0].i() as u32)))),
        _ => return crate::midia::procurar(cls, nome, desc),
    };
    Some(f)
}

fn dbl(x: f64) -> Rs { Ok(Some(Valor::D(x))) }

pub fn sqrt(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 { return f64::NAN }
    if x == 0.0 || x.is_infinite() { return x }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1FF8_0000_0000_0000);
    for _ in 0..6 { g = 0.5 * (g + x / g) }
    g
}

fn ksin(x: f64) -> f64 {
    let (z, v) = (x * x, 0.0);
    let _ = v;
    let r = 8.333_333_333_322_489e-3 + z * (-1.984_126_982_985_795e-4 + z * (2.755_731_370_707_007e-6 + z * (-2.505_076_025_340_686e-8 + z * 1.589_690_995_211_55e-10)));
    x + z * x * (-1.666_666_666_666_663_2e-1 + z * r)
}
fn kcos(x: f64) -> f64 {
    let z = x * x;
    let r = 4.166_666_666_666_66e-2 + z * (-1.388_888_888_887_411e-3 + z * (2.480_158_728_947_673e-5 + z * (-2.755_731_435_139_066_3e-7 + z * (2.087_572_321_298_175e-9 + z * -1.135_964_755_778_819_5e-11))));
    1.0 - 0.5 * z + z * z * r
}
/// (n mod 4, resto) com x = n*pi/2 + resto, |resto| <= pi/4.
fn reduzir(x: f64) -> (i32, f64) {
    let n = x * INV_PIO2;
    let n = if n >= 0.0 { (n + 0.5) as i64 } else { -((-n + 0.5) as i64) };
    let nf = n as f64;
    ((n & 3) as i32, (x - nf * PIO2_1) - nf * PIO2_1T)
}
pub fn sin(x: f64) -> f64 {
    if !x.is_finite() { return f64::NAN }
    if fabs(x) < 0.785_398 { return ksin(x) }
    let (n, y) = reduzir(x);
    match n { 0 => ksin(y), 1 => kcos(y), 2 => -ksin(y), _ => -kcos(y) }
}
pub fn cos(x: f64) -> f64 {
    if !x.is_finite() { return f64::NAN }
    if fabs(x) < 0.785_398 { return kcos(x) }
    let (n, y) = reduzir(x);
    match n { 0 => kcos(y), 1 => -ksin(y), 2 => -kcos(y), _ => ksin(y) }
}
fn fabs(x: f64) -> f64 { f64::from_bits(x.to_bits() & 0x7FFF_FFFF_FFFF_FFFF) }
