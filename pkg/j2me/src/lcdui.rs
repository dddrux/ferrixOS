//! javax.microedition.lcdui: Display, Displayable/Canvas, Command, Graphics, Font, Image (mutavel). Desenha em `vm.tela` (ver grafico.rs).
use crate::grafico::{self as g, Gfx, Img};
use crate::nativos::txt;
use crate::vm::{Nat, Obj, Th, Valor, Vm};
use alloc::vec::Vec;

type Rs = Result<Option<Valor>, Th>;
const L: &str = "javax/microedition/lcdui/";
const MAX_IMG_PX: usize = 1 << 24; // 16 Mpixels no total (64 MiB)

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let Some(c) = cls.strip_prefix(L) else { return crate::recursos::procurar(cls, nome, desc) };
    let f: Nat = match (c, nome, desc) {
        ("Display", "getDisplay", "(Ljavax/microedition/midlet/MIDlet;)Ljavax/microedition/lcdui/Display;") => d_get,
        ("Display", "setCurrent", "(Ljavax/microedition/lcdui/Displayable;)V") => d_set,
        ("Display", "getCurrent", "()Ljavax/microedition/lcdui/Displayable;") => d_cur,
        ("Display", "callSerially", "(Ljava/lang/Runnable;)V") => d_serial,
        ("Display", "isColor", "()Z") => um,
        ("Display", "numColors", "()I") => n65536,
        ("Display", "vibrate", "(I)Z") | ("Display", "flashBacklight", "(I)Z") => zero,
        ("Displayable", "setCommandListener", "(Ljavax/microedition/lcdui/CommandListener;)V") => dp_listener,
        ("Displayable", "addCommand", "(Ljavax/microedition/lcdui/Command;)V") => dp_add,
        ("Displayable", "removeCommand", "(Ljavax/microedition/lcdui/Command;)V") => dp_rem,
        ("Displayable", "isShown", "()Z") => dp_shown,
        ("Displayable", "setTitle", "(Ljava/lang/String;)V") => nop,
        ("Displayable", "getWidth", "()I") | ("Canvas", "getWidth", "()I") => larg,
        ("Displayable", "getHeight", "()I") | ("Canvas", "getHeight", "()I") => alt,
        ("Canvas", "repaint", "()V") | ("Canvas", "repaint", "(IIII)V") | ("Canvas", "serviceRepaints", "()V") => sujar,
        ("Canvas", "setFullScreenMode", "(Z)V") | ("Canvas", "showNotify", "()V") | ("Canvas", "hideNotify", "()V") | ("Canvas", "sizeChanged", "(II)V")
        | ("Canvas", "keyPressed", "(I)V") | ("Canvas", "keyReleased", "(I)V") | ("Canvas", "keyRepeated", "(I)V")
        | ("Canvas", "pointerPressed", "(II)V") | ("Canvas", "pointerReleased", "(II)V") | ("Canvas", "pointerDragged", "(II)V") => nop,
        ("Canvas", "isDoubleBuffered", "()Z") | ("Canvas", "hasRepeatEvents", "()Z") => um,
        ("Canvas", "hasPointerEvents", "()Z") | ("Canvas", "hasPointerMotionEvents", "()Z") => zero,
        ("Canvas", "getGameAction", "(I)I") => c_acao,
        ("Canvas", "getKeyCode", "(I)I") => c_codigo,
        ("Command", "<init>", "(Ljava/lang/String;II)V") => cmd_init,
        ("Command", "<init>", "(Ljava/lang/String;Ljava/lang/String;II)V") => cmd_init_l,
        ("Command", "getLabel", "()Ljava/lang/String;") | ("Command", "getLongLabel", "()Ljava/lang/String;") => cmd_rot,
        ("Command", "getCommandType", "()I") => cmd_tipo,
        ("Command", "getPriority", "()I") => cmd_prio,
        ("Font", "getDefaultFont", "()Ljavax/microedition/lcdui/Font;") => f_padrao,
        ("Font", "getFont", "(III)Ljavax/microedition/lcdui/Font;") => f_get,
        ("Font", "getHeight", "()I") => f_alt,
        ("Font", "getBaselinePosition", "()I") => f_base,
        ("Font", "stringWidth", "(Ljava/lang/String;)I") => f_sw,
        ("Font", "charWidth", "(C)I") => f_cw,
        ("Font", "substringWidth", "(Ljava/lang/String;II)I") => f_ssw,
        ("Font", "getStyle", "()I") | ("Font", "getFace", "()I") | ("Font", "isBold", "()Z") | ("Font", "isItalic", "()Z") | ("Font", "isUnderlined", "()Z") => zero,
        ("Font", "isPlain", "()Z") => um,
        ("Font", "getSize", "()I") => f_tam,
        ("Image", "createImage", "(II)Ljavax/microedition/lcdui/Image;") => i_nova,
        ("Image", "createImage", "(Ljavax/microedition/lcdui/Image;)Ljavax/microedition/lcdui/Image;") => i_copia,
        ("Image", "createRGBImage", "([IIIZ)Ljavax/microedition/lcdui/Image;") => i_rgb,
        ("Image", "getWidth", "()I") => i_larg,
        ("Image", "getHeight", "()I") => i_alt,
        ("Image", "isMutable", "()Z") => i_mut,
        ("Image", "getGraphics", "()Ljavax/microedition/lcdui/Graphics;") => i_gfx,
        ("Image", "getRGB", "([IIIIIII)V") => i_getrgb,
        ("Graphics", "setColor", "(I)V") => g_cor1,
        ("Graphics", "setColor", "(III)V") => g_cor3,
        ("Graphics", "setGrayScale", "(I)V") => g_cinza,
        ("Graphics", "getColor", "()I") => g_getcor,
        ("Graphics", "getRedComponent", "()I") => g_r,
        ("Graphics", "getGreenComponent", "()I") => g_g,
        ("Graphics", "getBlueComponent", "()I") => g_b,
        ("Graphics", "translate", "(II)V") => g_transl,
        ("Graphics", "getTranslateX", "()I") => g_tx,
        ("Graphics", "getTranslateY", "()I") => g_ty,
        ("Graphics", "setClip", "(IIII)V") => g_setclip,
        ("Graphics", "clipRect", "(IIII)V") => g_cliprect,
        ("Graphics", "getClipX", "()I") => g_cx,
        ("Graphics", "getClipY", "()I") => g_cy,
        ("Graphics", "getClipWidth", "()I") => g_cw,
        ("Graphics", "getClipHeight", "()I") => g_ch,
        ("Graphics", "setFont", "(Ljavax/microedition/lcdui/Font;)V") => g_setfont,
        ("Graphics", "getFont", "()Ljavax/microedition/lcdui/Font;") => g_getfont,
        ("Graphics", "setStrokeStyle", "(I)V") => g_stroke,
        ("Graphics", "getStrokeStyle", "()I") => g_getstroke,
        ("Graphics", "fillRect", "(IIII)V") => g_fillrect,
        ("Graphics", "drawRect", "(IIII)V") => g_drawrect,
        ("Graphics", "drawLine", "(IIII)V") => g_line,
        ("Graphics", "fillArc", "(IIIIII)V") => g_fillarc,
        ("Graphics", "drawArc", "(IIIIII)V") => g_drawarc,
        ("Graphics", "fillRoundRect", "(IIIIII)V") => g_fillrr,
        ("Graphics", "drawRoundRect", "(IIIIII)V") => g_drawrr,
        ("Graphics", "fillTriangle", "(IIIIII)V") => g_tri,
        ("Graphics", "drawString", "(Ljava/lang/String;III)V") => g_str,
        ("Graphics", "drawSubstring", "(Ljava/lang/String;IIIII)V") => g_substr,
        ("Graphics", "drawChar", "(CIII)V") => g_char,
        ("Graphics", "drawChars", "([CIIIII)V") => g_chars,
        ("Graphics", "drawImage", "(Ljavax/microedition/lcdui/Image;III)Z") => g_img,
        ("Graphics", "drawImage", "(Ljavax/microedition/lcdui/Image;III)V") => g_img_v, // MIDP 2.0: void (LittleBigCity)
        ("Graphics", "drawRegion", "(Ljavax/microedition/lcdui/Image;IIIIIIII)V") => g_regiao,
        ("Graphics", "drawRGB", "([IIIIIIIZ)V") => g_rgb,
        _ => return crate::jogo::procurar(cls, nome, desc),
    };
    Some(f)
}

fn nop(_: &mut Vm, _: &[Valor]) -> Rs { Ok(None) }
fn um(_: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::I(1))) }
fn zero(_: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::I(0))) }
fn n65536(_: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::I(65536))) }
pub(crate) fn campo(vm: &Vm, r: Valor, i: usize) -> Result<Valor, Th> { match vm.obj(r.r())? { Obj::Inst { f, .. } => f.get(i).copied().ok_or(Th::Fatal("campo")), _ => Err(Th::Fatal("nao e instancia")) } }
pub(crate) fn set_campo(vm: &mut Vm, r: Valor, i: usize, v: Valor) -> Result<(), Th> { if let Obj::Inst { f, .. } = vm.obj_mut(r.r())? { *f.get_mut(i).ok_or(Th::Fatal("campo"))? = v } Ok(()) }
fn inst(vm: &mut Vm, cls: &str, f: Vec<Valor>) -> Valor { let c = vm.classe(&alloc::format!("{}{}", L, cls)).unwrap_or(0); Valor::R(vm.alloc(Obj::Inst { cls: c, f })) }

// ---------- Display / Displayable / Canvas / Command ----------
fn d_get(vm: &mut Vm, _: &[Valor]) -> Rs { if vm.display == 0 { vm.display = inst(vm, "Display", Vec::new()).r() } Ok(Some(Valor::R(vm.display))) }
fn d_set(vm: &mut Vm, a: &[Valor]) -> Rs { vm.atual = a[1].r(); vm.sujo = true; Ok(None) }
fn d_cur(vm: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::R(vm.atual))) }
fn d_serial(vm: &mut Vm, a: &[Valor]) -> Rs { vm.lancar_fio(a[1].r())?; Ok(None) }
fn dp_listener(vm: &mut Vm, a: &[Valor]) -> Rs { set_campo(vm, a[0], 0, a[1])?; Ok(None) }
fn dp_add(vm: &mut Vm, a: &[Valor]) -> Rs { let p = (a[0].r(), a[1].r()); if p.1 != 0 && !vm.comandos.contains(&p) { vm.comandos.push(p) } Ok(None) }
fn dp_rem(vm: &mut Vm, a: &[Valor]) -> Rs { let p = (a[0].r(), a[1].r()); vm.comandos.retain(|&x| x != p); Ok(None) }
fn dp_shown(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I((vm.atual == a[0].r()) as i32))) }
fn larg(vm: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::I(vm.tela.w))) }
fn alt(vm: &mut Vm, _: &[Valor]) -> Rs { Ok(Some(Valor::I(vm.tela.h))) }
fn sujar(vm: &mut Vm, _: &[Valor]) -> Rs { vm.sujo = true; Ok(None) }
/// Tecla -> acao de jogo (Canvas.UP=1 LEFT=2 RIGHT=5 DOWN=6 FIRE=8 GAME_A..D=9..12). Aceita teclado numerico e os codigos -1..-5 comuns em aparelhos.
pub fn acao_de_tecla(k: i32) -> i32 { match k { 50 | -1 => 1, 52 | -3 => 2, 54 | -4 => 5, 56 | -2 => 6, 53 | -5 => 8, 49 => 9, 51 => 10, 55 => 11, 57 => 12, _ => 0 } }
pub fn tecla_de_acao(a: i32) -> i32 { match a { 1 => 50, 2 => 52, 5 => 54, 6 => 56, 8 => 53, 9 => 49, 10 => 51, 11 => 55, 12 => 57, _ => 0 } }
fn c_acao(_: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(acao_de_tecla(a[1].i())))) }
fn c_codigo(_: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(tecla_de_acao(a[1].i())))) }
fn cmd_init(vm: &mut Vm, a: &[Valor]) -> Rs { set_campo(vm, a[0], 0, a[1])?; set_campo(vm, a[0], 1, Valor::I(a[2].i()))?; set_campo(vm, a[0], 2, Valor::I(a[3].i()))?; Ok(None) }
fn cmd_init_l(vm: &mut Vm, a: &[Valor]) -> Rs { set_campo(vm, a[0], 0, a[1])?; set_campo(vm, a[0], 1, Valor::I(a[3].i()))?; set_campo(vm, a[0], 2, Valor::I(a[4].i()))?; Ok(None) }
fn cmd_rot(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 0)?)) }
fn cmd_tipo(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 1)?)) }
fn cmd_prio(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 2)?)) }

// ---------- Font (3 tamanhos fixos: 0 pequena, 1 media, 2 grande) ----------
fn fnt(vm: &Vm, r: Valor) -> Result<usize, Th> { Ok(campo(vm, r, 0)?.i().clamp(0, 2) as usize) }
fn nova_fonte(vm: &mut Vm, i: usize) -> Rs { Ok(Some(inst(vm, "Font", alloc::vec![Valor::I(i as i32)]))) }
fn f_padrao(vm: &mut Vm, _: &[Valor]) -> Rs { nova_fonte(vm, 1) }
fn f_get(vm: &mut Vm, a: &[Valor]) -> Rs { nova_fonte(vm, match a[2].i() { 8 => 0, 16 => 2, _ => 1 }) }
fn f_alt(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(g::fonte(fnt(vm, a[0])?).h))) }
fn f_base(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(g::fonte(fnt(vm, a[0])?).base))) }
fn f_tam(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I([8, 0, 16][fnt(vm, a[0])?]))) }
fn f_sw(vm: &mut Vm, a: &[Valor]) -> Rs { let n = txt(vm, a[1])?.len(); Ok(Some(Valor::I(g::largura_texto(fnt(vm, a[0])?, n)))) }
fn f_cw(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(g::largura_texto(fnt(vm, a[0])?, 1)))) }
fn f_ssw(vm: &mut Vm, a: &[Valor]) -> Rs { let t = txt(vm, a[1])?; let (i, n) = (a[2].i(), a[3].i()); if i < 0 || n < 0 || (i + n) as usize > t.len() { return Err(Th::Throw("java/lang/StringIndexOutOfBoundsException")) } Ok(Some(Valor::I(g::largura_texto(fnt(vm, a[0])?, n as usize)))) }

// ---------- Image ----------
pub(crate) fn registrar(vm: &mut Vm, img: Img) -> Rs {
    let px = (img.w.max(0) as usize) * (img.h.max(0) as usize);
    if img.w <= 0 || img.h <= 0 { return Err(Th::Throw("java/lang/IllegalArgumentException")) }
    if px > MAX_IMG_PX || vm.px_imagens + px > MAX_IMG_PX { return Err(Th::Throw("java/lang/OutOfMemoryError")) }
    vm.px_imagens += px; vm.imagens.push(img);
    Ok(Some(inst(vm, "Image", alloc::vec![Valor::I(vm.imagens.len() as i32 - 1), Valor::R(0)])))
}
pub(crate) fn img_idx(vm: &Vm, r: Valor) -> Result<usize, Th> { let i = campo(vm, r, 0)?.i() as usize; if i < vm.imagens.len() { Ok(i) } else { Err(Th::Fatal("imagem invalida")) } }
fn i_nova(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (w, h) = (a[0].i(), a[1].i()); let r = registrar(vm, Img::nova(w, h, 0xFFFFFFFF))?;
    if w == vm.tela.w && h == vm.tela.h { vm.ext.telas.push(vm.imagens.len() - 1) } // buffer do tamanho da tela: acompanha o resize
    Ok(r)
}
fn i_copia(vm: &mut Vm, a: &[Valor]) -> Rs { let i = img_idx(vm, a[0])?; let mut c = vm.imagens[i].clone(); c.mutavel = false; registrar(vm, c) }
fn i_rgb(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (w, h, alfa) = (a[1].i(), a[2].i(), a[3].i() != 0);
    let dados = match vm.obj(a[0].r())? { Obj::Is(v) => v.clone(), _ => return Err(Th::Fatal("esperava int[]")) };
    if w <= 0 || h <= 0 || dados.len() < (w as usize) * (h as usize) { return Err(Th::Throw("java/lang/IllegalArgumentException")) }
    let px = dados.iter().take((w * h) as usize).map(|&v| if alfa { v as u32 } else { v as u32 | 0xFF00_0000 }).collect();
    registrar(vm, Img { w, h, px, mutavel: false })
}
fn i_larg(vm: &mut Vm, a: &[Valor]) -> Rs { let i = img_idx(vm, a[0])?; Ok(Some(Valor::I(vm.imagens[i].w))) }
fn i_alt(vm: &mut Vm, a: &[Valor]) -> Rs { let i = img_idx(vm, a[0])?; Ok(Some(Valor::I(vm.imagens[i].h))) }
fn i_mut(vm: &mut Vm, a: &[Valor]) -> Rs { let i = img_idx(vm, a[0])?; Ok(Some(Valor::I(vm.imagens[i].mutavel as i32))) }
pub(crate) fn i_gfx(vm: &mut Vm, a: &[Valor]) -> Rs {
    let i = img_idx(vm, a[0])?; if !vm.imagens[i].mutavel { return Err(Th::Throw("java/lang/IllegalStateException")) }
    let em_cache = campo(vm, a[0], 1)?; if em_cache.r() != 0 { return Ok(Some(em_cache)) }
    let (w, h) = (vm.imagens[i].w, vm.imagens[i].h);
    vm.gfx.push(Gfx::novo(i + 1, w, h));
    let gr = inst(vm, "Graphics", alloc::vec![Valor::I(vm.gfx.len() as i32 - 1)]);
    set_campo(vm, a[0], 1, gr)?; Ok(Some(gr))
}
fn i_getrgb(vm: &mut Vm, a: &[Valor]) -> Rs {
    let i = img_idx(vm, a[0])?; let (off, scan, x, y, w, h) = (a[2].i(), a[3].i(), a[4].i(), a[5].i(), a[6].i(), a[7].i());
    if x < 0 || y < 0 || w < 0 || h < 0 || x + w > vm.imagens[i].w || y + h > vm.imagens[i].h { return Err(Th::Throw("java/lang/IllegalArgumentException")) }
    for j in 0..h { for k in 0..w {
        let v = vm.imagens[i].pega(x + k, y + j) as i32;
        vm.astore(a[1].r(), off + j * scan + k, Valor::I(v))?;
    } }
    Ok(None)
}

// ---------- Graphics ----------
pub(crate) fn gi(vm: &Vm, r: Valor) -> Result<usize, Th> { let i = campo(vm, r, 0)?.i() as usize; if i < vm.gfx.len() { Ok(i) } else { Err(Th::Fatal("graphics invalido")) } }
fn st<'a>(vm: &'a mut Vm, r: Valor) -> Result<&'a mut Gfx, Th> { let i = gi(vm, r)?; Ok(&mut vm.gfx[i]) }
fn com(vm: &mut Vm, r: Valor, f: impl FnOnce(&mut Img, &Gfx)) -> Rs {
    let gs = vm.gfx[gi(vm, r)?];
    if gs.alvo == 0 { f(&mut vm.tela, &gs) } else { f(vm.imagens.get_mut(gs.alvo - 1).ok_or(Th::Fatal("imagem"))?, &gs) }
    Ok(None)
}
pub(crate) fn com_src(vm: &mut Vm, r: Valor, src: Valor, f: impl FnOnce(&mut Img, &Gfx, &Img)) -> Rs {
    let gs = vm.gfx[gi(vm, r)?]; let si = img_idx(vm, src)?;
    if gs.alvo == 0 { f(&mut vm.tela, &gs, &vm.imagens[si]) }
    else if gs.alvo - 1 == si { let c = vm.imagens[si].clone(); f(&mut vm.imagens[si], &gs, &c) }
    else { let mut d = core::mem::take(&mut vm.imagens[gs.alvo - 1]); f(&mut d, &gs, &vm.imagens[si]); vm.imagens[gs.alvo - 1] = d }
    Ok(None)
}
fn g_cor1(vm: &mut Vm, a: &[Valor]) -> Rs { st(vm, a[0])?.cor = a[1].i() as u32 & 0xFFFFFF; Ok(None) }
fn g_cor3(vm: &mut Vm, a: &[Valor]) -> Rs {
    if (0..3).any(|k| !(0..=255).contains(&a[1 + k].i())) { return Err(Th::Throw("java/lang/IllegalArgumentException")) }
    st(vm, a[0])?.cor = (a[1].i() as u32) << 16 | (a[2].i() as u32) << 8 | a[3].i() as u32; Ok(None)
}
fn g_cinza(vm: &mut Vm, a: &[Valor]) -> Rs { let v = a[1].i() as u32 & 255; st(vm, a[0])?.cor = v << 16 | v << 8 | v; Ok(None) }
fn g_getcor(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(st(vm, a[0])?.cor as i32 & 0xFFFFFF))) }
fn g_r(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I((st(vm, a[0])?.cor >> 16 & 255) as i32))) }
fn g_g(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I((st(vm, a[0])?.cor >> 8 & 255) as i32))) }
fn g_b(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I((st(vm, a[0])?.cor & 255) as i32))) }
/// MIDP: o clip fica fixo no espaço do dispositivo; só o sistema de coordenadas muda. `clip` é guardado relativo ao translate corrente
/// (dispositivo = clip + tx), então ao transladar compensamos o clip, e `getClipX/Y` seguem devolvendo coordenadas do novo sistema.
fn g_transl(vm: &mut Vm, a: &[Valor]) -> Rs {
    let s = st(vm, a[0])?; let (dx, dy) = (a[1].i(), a[2].i());
    s.tx += dx; s.ty += dy; s.clip.0 -= dx; s.clip.1 -= dy; Ok(None)
}
fn g_tx(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(st(vm, a[0])?.tx))) }
fn g_ty(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(st(vm, a[0])?.ty))) }
fn g_setclip(vm: &mut Vm, a: &[Valor]) -> Rs { st(vm, a[0])?.clip = (a[1].i(), a[2].i(), a[3].i().max(0), a[4].i().max(0)); Ok(None) }
fn g_cliprect(vm: &mut Vm, a: &[Valor]) -> Rs {
    let s = st(vm, a[0])?; let (x, y, w, h) = s.clip;
    let (nx, ny) = (x.max(a[1].i()), y.max(a[2].i())); let (fx, fy) = ((x + w).min(a[1].i() + a[3].i()), (y + h).min(a[2].i() + a[4].i()));
    s.clip = (nx, ny, (fx - nx).max(0), (fy - ny).max(0)); Ok(None)
}
fn g_cx(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(st(vm, a[0])?.clip.0))) }
fn g_cy(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(st(vm, a[0])?.clip.1))) }
fn g_cw(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(st(vm, a[0])?.clip.2))) }
fn g_ch(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(st(vm, a[0])?.clip.3))) }
fn g_setfont(vm: &mut Vm, a: &[Valor]) -> Rs { let f = if a[1].r() == 0 { 1 } else { fnt(vm, a[1])? }; st(vm, a[0])?.fonte = f; Ok(None) }
fn g_getfont(vm: &mut Vm, a: &[Valor]) -> Rs { let f = st(vm, a[0])?.fonte; nova_fonte(vm, f) }
fn g_stroke(vm: &mut Vm, a: &[Valor]) -> Rs { st(vm, a[0])?.pontilhado = a[1].i() == 1; Ok(None) }
fn g_getstroke(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(st(vm, a[0])?.pontilhado as i32))) }
fn g_fillrect(vm: &mut Vm, a: &[Valor]) -> Rs { let (x, y, w, h) = (a[1].i(), a[2].i(), a[3].i(), a[4].i()); com(vm, a[0], |i, s| g::fill_rect(i, s, x, y, w, h)) }
fn g_drawrect(vm: &mut Vm, a: &[Valor]) -> Rs { let (x, y, w, h) = (a[1].i(), a[2].i(), a[3].i(), a[4].i()); com(vm, a[0], |i, s| g::draw_rect(i, s, x, y, w, h)) }
fn g_line(vm: &mut Vm, a: &[Valor]) -> Rs { let (x, y, u, v) = (a[1].i(), a[2].i(), a[3].i(), a[4].i()); com(vm, a[0], |i, s| g::draw_line(i, s, x, y, u, v)) }
fn g_fillarc(vm: &mut Vm, a: &[Valor]) -> Rs { let (x, y, w, h, p, q) = (a[1].i(), a[2].i(), a[3].i(), a[4].i(), a[5].i(), a[6].i()); com(vm, a[0], |i, s| g::fill_arc(i, s, x, y, w, h, p, q)) }
fn g_drawarc(vm: &mut Vm, a: &[Valor]) -> Rs { let (x, y, w, h, p, q) = (a[1].i(), a[2].i(), a[3].i(), a[4].i(), a[5].i(), a[6].i()); com(vm, a[0], |i, s| g::draw_arc(i, s, x, y, w, h, p, q)) }
fn g_fillrr(vm: &mut Vm, a: &[Valor]) -> Rs { let (x, y, w, h, p, q) = (a[1].i(), a[2].i(), a[3].i(), a[4].i(), a[5].i(), a[6].i()); com(vm, a[0], |i, s| g::fill_round_rect(i, s, x, y, w, h, p, q)) }
fn g_drawrr(vm: &mut Vm, a: &[Valor]) -> Rs { let (x, y, w, h, p, q) = (a[1].i(), a[2].i(), a[3].i(), a[4].i(), a[5].i(), a[6].i()); com(vm, a[0], |i, s| g::draw_round_rect(i, s, x, y, w, h, p, q)) }
fn g_tri(vm: &mut Vm, a: &[Valor]) -> Rs { let v: Vec<i32> = a[1..7].iter().map(|x| x.i()).collect(); com(vm, a[0], |i, s| g::fill_triangle(i, s, v[0], v[1], v[2], v[3], v[4], v[5])) }
fn g_str(vm: &mut Vm, a: &[Valor]) -> Rs { let t = txt(vm, a[1])?; let (x, y, c) = (a[2].i(), a[3].i(), a[4].i()); com(vm, a[0], |i, s| g::draw_texto(i, s, &t, x, y, c)) }
fn g_substr(vm: &mut Vm, a: &[Valor]) -> Rs {
    let t = txt(vm, a[1])?; let (o, n) = (a[2].i(), a[3].i());
    if o < 0 || n < 0 || (o + n) as usize > t.len() { return Err(Th::Throw("java/lang/StringIndexOutOfBoundsException")) }
    let t = t[o as usize..(o + n) as usize].to_vec(); let (x, y, c) = (a[4].i(), a[5].i(), a[6].i()); com(vm, a[0], |i, s| g::draw_texto(i, s, &t, x, y, c))
}
fn g_char(vm: &mut Vm, a: &[Valor]) -> Rs { let t = [a[1].i() as u16]; let (x, y, c) = (a[2].i(), a[3].i(), a[4].i()); com(vm, a[0], |i, s| g::draw_texto(i, s, &t, x, y, c)) }
fn g_chars(vm: &mut Vm, a: &[Valor]) -> Rs {
    let v = match vm.obj(a[1].r())? { Obj::Cs(v) => v.clone(), _ => return Err(Th::Fatal("esperava char[]")) };
    let (o, n) = (a[2].i(), a[3].i()); if o < 0 || n < 0 || (o + n) as usize > v.len() { return Err(Th::Throw("java/lang/ArrayIndexOutOfBoundsException")) }
    let t = v[o as usize..(o + n) as usize].to_vec(); let (x, y, c) = (a[4].i(), a[5].i(), a[6].i()); com(vm, a[0], |i, s| g::draw_texto(i, s, &t, x, y, c))
}
fn g_img(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(Th::Throw("java/lang/NullPointerException")) }
    let (x, y, c) = (a[2].i(), a[3].i(), a[4].i());
    com_src(vm, a[0], a[1], |d, s, src| g::draw_regiao(d, s, src, 0, 0, src.w, src.h, 0, x, y, c))?; Ok(Some(Valor::I(1)))
}
fn g_img_v(vm: &mut Vm, a: &[Valor]) -> Rs { g_img(vm, a)?; Ok(None) }
fn g_regiao(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(Th::Throw("java/lang/NullPointerException")) }
    let v: Vec<i32> = a[2..10].iter().map(|x| x.i()).collect(); // sx sy w h transform x y anchor
    if !(0..=7).contains(&v[4]) { return Err(Th::Throw("java/lang/IllegalArgumentException")) }
    com_src(vm, a[0], a[1], |d, s, src| g::draw_regiao(d, s, src, v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]))
}
fn g_rgb(vm: &mut Vm, a: &[Valor]) -> Rs {
    let dados = match vm.obj(a[1].r())? { Obj::Is(v) => v.clone(), _ => return Err(Th::Fatal("esperava int[]")) };
    let (off, scan, x, y, w, h, alfa) = (a[2].i(), a[3].i(), a[4].i(), a[5].i(), a[6].i(), a[7].i(), a[8].i() != 0);
    com(vm, a[0], |i, s| g::draw_rgb(i, s, &dados, off, scan, x, y, w, h, alfa))
}

/// Cria (uma vez) o `Graphics` da tela e o devolve com o estado reiniciado (cor preta, sem translate, clip total, fonte media).
pub fn graphics_da_tela(vm: &mut Vm) -> u32 {
    let (w, h) = (vm.tela.w, vm.tela.h);
    if vm.gfx_tela == 0 {
        vm.gfx.push(Gfx::novo(0, w, h));
        vm.gfx_tela = inst(vm, "Graphics", alloc::vec![Valor::I(vm.gfx.len() as i32 - 1)]).r();
    }
    if let Ok(i) = gi(vm, Valor::R(vm.gfx_tela)) { vm.gfx[i].reiniciar(w, h) }
    vm.gfx_tela
}
