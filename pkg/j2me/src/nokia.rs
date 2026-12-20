//! Extensões Nokia UI usadas por jogos de S40/S60: `DeviceControl` (luz/vibração: sem efeito aqui) e `DirectUtils`/`DirectGraphics`
//! (`fillPolygon`/`fillTriangle` com cor ARGB). Campo 0 do `DirectGraphics` = o `Graphics` que ele envolve.
use crate::{grafico as g, lcdui::{campo, gi}, vm::{Nat, Obj, Th, Valor, Vm}};
use alloc::vec::Vec;

type Rs = Result<Option<Valor>, Th>;
const DC: &str = "com/nokia/mid/ui/DeviceControl";
const DU: &str = "com/nokia/mid/ui/DirectUtils";
const DG: &str = "com/nokia/mid/ui/DirectGraphics";
const NPE: Th = Th::Throw("java/lang/NullPointerException");

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let f: Nat = match (cls, nome, desc) {
        (DC, "setLights", "(II)V") | (DC, "startVibra", "(II)V") | (DC, "flashLights", "(J)V") | (DC, "stopVibra", "()V") => nada,
        (DU, "getDirectGraphics", "(Ljavax/microedition/lcdui/Graphics;)Lcom/nokia/mid/ui/DirectGraphics;") => dg_de,
        (DG, "fillPolygon", "([II[IIII)V") => poligono,
        (DG, "fillTriangle", "(IIIIIII)V") => triangulo,
        (DG, "getNativePixelFormat", "()I") => |_, _| Ok(Some(Valor::I(8888))), // TYPE_INT_8888_ARGB
        _ => return crate::lcdui::procurar(cls, nome, desc),
    };
    Some(f)
}

fn nada(_: &mut Vm, _: &[Valor]) -> Rs { Ok(None) }
fn dg_de(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[0].r() == 0 { return Err(NPE) }
    let c = vm.classe(DG).unwrap_or(0);
    Ok(Some(Valor::R(vm.alloc(Obj::Inst { cls: c, f: alloc::vec![a[0]] }))))
}
fn inteiros(vm: &Vm, r: Valor) -> Result<Vec<i32>, Th> {
    if r.r() == 0 { return Err(NPE) }
    match vm.obj(r.r())? { Obj::Is(v) => Ok(v.clone()), _ => Err(Th::Fatal("esperava int[]")) }
}
/// Preenche um triângulo no alvo do `Graphics` com `argb` (a cor do Graphics não muda).
fn tri(vm: &mut Vm, graf: Valor, argb: i32, p: [i32; 6]) -> Result<(), Th> {
    let mut gs = vm.gfx[gi(vm, graf)?];
    gs.cor = argb as u32;
    if gs.alvo == 0 { g::fill_triangle(&mut vm.tela, &gs, p[0], p[1], p[2], p[3], p[4], p[5]) }
    else { g::fill_triangle(vm.imagens.get_mut(gs.alvo - 1).ok_or(Th::Fatal("imagem"))?, &gs, p[0], p[1], p[2], p[3], p[4], p[5]) }
    Ok(())
}
/// fillPolygon(xPoints, xOffset, yPoints, yOffset, nPoints, argbColor): leque de triângulos a partir do 1º vértice (correto para polígonos convexos).
fn poligono(vm: &mut Vm, a: &[Valor]) -> Rs {
    let graf = campo(vm, a[0], 0)?;
    let (xs, ys) = (inteiros(vm, a[1])?, inteiros(vm, a[3])?);
    let (xo, yo, n, argb) = (a[2].i(), a[4].i(), a[5].i(), a[6].i());
    if n < 0 || xo < 0 || yo < 0 || (xo + n) as usize > xs.len() || (yo + n) as usize > ys.len() { return Err(Th::Throw("java/lang/ArrayIndexOutOfBoundsException")) }
    let pt = |k: i32| (xs[(xo + k) as usize], ys[(yo + k) as usize]);
    for k in 1..n.saturating_sub(1) {
        let (p0, p1, p2) = (pt(0), pt(k), pt(k + 1));
        tri(vm, graf, argb, [p0.0, p0.1, p1.0, p1.1, p2.0, p2.1])?;
    }
    Ok(None)
}
fn triangulo(vm: &mut Vm, a: &[Valor]) -> Rs {
    let graf = campo(vm, a[0], 0)?;
    tri(vm, graf, a[7].i(), [a[1].i(), a[2].i(), a[3].i(), a[4].i(), a[5].i(), a[6].i()])?;
    Ok(None)
}
