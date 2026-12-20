//! javax.microedition.lcdui.game: Layer, Sprite, TiledLayer, LayerManager, GameCanvas. Estado nos campos do objeto Java (ver indices abaixo);
//! pixels em `vm.imagens`. Desenho reaproveita `grafico::draw_regiao` (8 transformacoes, alfa, clip, translate).
use crate::grafico::{self as g, Gfx};
use crate::lcdui::{campo, com_src, gi, i_gfx, img_idx, registrar, set_campo};
use crate::vm::{Nat, Obj, Th, Valor, Vm};
use alloc::vec::Vec;

type Rs = Result<Option<Valor>, Th>;
const P: &str = "javax/microedition/lcdui/game/";
const CL_SPRITE: &str = "javax/microedition/lcdui/game/Sprite";
const CL_TILED: &str = "javax/microedition/lcdui/game/TiledLayer";
const CL_GC: &str = "javax/microedition/lcdui/game/GameCanvas";
const TL: i32 = 20; // ancora TOP|LEFT
// Layer: 0 x, 1 y, 2 w, 3 h, 4 visivel.  Sprite: 5 img, 6 fw, 7 fh, 8 quadro (indice na sequencia), 9 sequencia (int[] ou 0), 10 refx, 11 refy, 12 transf, 13..16 retangulo de colisao, 17 n quadros.
// TiledLayer: 5 img, 6 colunas, 7 linhas, 8 tw, 9 th, 10 celulas (int[]), 11 animados (int[]), 12 n animados, 13 n tiles.  GameCanvas: 1 suprime teclas, 2 Image do buffer.
const MAX_CELULAS: i32 = 1 << 22;

fn ie(vm: &Vm, r: Valor, i: usize) -> Result<i32, Th> { Ok(campo(vm, r, i)?.i()) }
fn si(vm: &mut Vm, r: Valor, i: usize, v: i32) -> Result<(), Th> { set_campo(vm, r, i, Valor::I(v)) }
fn iae<T>() -> Result<T, Th> { Err(Th::Throw("java/lang/IllegalArgumentException")) }
fn ioobe<T>() -> Result<T, Th> { Err(Th::Throw("java/lang/IndexOutOfBoundsException")) }

// ---------- geometria das transformacoes (mesma numeracao do MIDP/draw_regiao) ----------
/// Onde o pixel (px,py) de um quadro fw x fh cai depois da transformacao `t`.
pub fn mapa(t: i32, px: i32, py: i32, fw: i32, fh: i32) -> (i32, i32) {
    match t { 1 => (px, fh - 1 - py), 2 => (fw - 1 - px, py), 3 => (fw - 1 - px, fh - 1 - py), 4 => (py, px), 5 => (fh - 1 - py, px), 6 => (py, fw - 1 - px), 7 => (fh - 1 - py, fw - 1 - px), _ => (px, py) }
}
pub fn dims(t: i32, fw: i32, fh: i32) -> (i32, i32) { if t >= 4 { (fh, fw) } else { (fw, fh) } }
fn inversa(t: i32) -> i32 { match t { 5 => 6, 6 => 5, x => x } }
fn inter(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> Option<(i32, i32, i32, i32)> {
    let (x0, y0) = (a.0.max(b.0), a.1.max(b.1));
    let (x1, y1) = ((a.0 as i64 + a.2 as i64).min(b.0 as i64 + b.2 as i64), (a.1 as i64 + a.3 as i64).min(b.1 as i64 + b.3 as i64));
    if x1 <= x0 as i64 || y1 <= y0 as i64 { None } else { Some((x0, y0, (x1 - x0 as i64) as i32, (y1 - y0 as i64) as i32)) }
}

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let Some(c) = cls.strip_prefix(P) else { return crate::recursos::procurar(cls, nome, desc) };
    let f: Nat = match (c, nome, desc) {
        ("Layer", "setPosition", "(II)V") => l_pos, ("Layer", "move", "(II)V") => l_mover,
        ("Layer", "getX", "()I") => l_x, ("Layer", "getY", "()I") => l_y, ("Layer", "getWidth", "()I") => l_w, ("Layer", "getHeight", "()I") => l_h,
        ("Layer", "setVisible", "(Z)V") => l_vis, ("Layer", "isVisible", "()Z") => l_visivel,
        ("Sprite", "<init>", "(Ljavax/microedition/lcdui/Image;)V") => s_init1,
        ("Sprite", "<init>", "(Ljavax/microedition/lcdui/Image;II)V") => s_init3,
        ("Sprite", "<init>", "(Ljavax/microedition/lcdui/game/Sprite;)V") => s_copia,
        ("Sprite", "defineReferencePixel", "(II)V") => s_defref, ("Sprite", "setRefPixelPosition", "(II)V") => s_setref,
        ("Sprite", "getRefPixelX", "()I") => s_refx, ("Sprite", "getRefPixelY", "()I") => s_refy,
        ("Sprite", "setFrame", "(I)V") => s_setframe, ("Sprite", "getFrame", "()I") => s_getframe,
        ("Sprite", "getRawFrameCount", "()I") => s_nraw, ("Sprite", "getFrameSequenceLength", "()I") => s_nseq,
        ("Sprite", "nextFrame", "()V") => s_next, ("Sprite", "prevFrame", "()V") => s_prev,
        ("Sprite", "setFrameSequence", "([I)V") => s_setseq,
        ("Sprite", "setImage", "(Ljavax/microedition/lcdui/Image;II)V") => s_setimg,
        ("Sprite", "defineCollisionRectangle", "(IIII)V") => s_defcol,
        ("Sprite", "setTransform", "(I)V") => s_settr,
        ("Sprite", "collidesWith", "(Ljavax/microedition/lcdui/game/Sprite;Z)Z") => s_col_s,
        ("Sprite", "collidesWith", "(Ljavax/microedition/lcdui/game/TiledLayer;Z)Z") => s_col_t,
        ("Sprite", "collidesWith", "(Ljavax/microedition/lcdui/Image;IIZ)Z") => s_col_i,
        ("Sprite", "paint", "(Ljavax/microedition/lcdui/Graphics;)V") => s_paint,
        ("TiledLayer", "<init>", "(IILjavax/microedition/lcdui/Image;II)V") => t_init,
        ("TiledLayer", "setStaticTileSet", "(Ljavax/microedition/lcdui/Image;II)V") => t_tileset,
        ("TiledLayer", "createAnimatedTile", "(I)I") => t_criaanim, ("TiledLayer", "setAnimatedTile", "(II)V") => t_setanim,
        ("TiledLayer", "getAnimatedTile", "(I)I") => t_getanim,
        ("TiledLayer", "setCell", "(III)V") => t_setcell, ("TiledLayer", "getCell", "(II)I") => t_getcell, ("TiledLayer", "fillCells", "(IIIII)V") => t_fill,
        ("TiledLayer", "getCellWidth", "()I") => t_tw, ("TiledLayer", "getCellHeight", "()I") => t_th,
        ("TiledLayer", "getColumns", "()I") => t_cols, ("TiledLayer", "getRows", "()I") => t_rows,
        ("TiledLayer", "paint", "(Ljavax/microedition/lcdui/Graphics;)V") => t_paint,
        ("LayerManager", "<init>", "()V") => lm_init, ("LayerManager", "append", "(Ljavax/microedition/lcdui/game/Layer;)V") => lm_append,
        ("LayerManager", "insert", "(Ljavax/microedition/lcdui/game/Layer;I)V") => lm_insert, ("LayerManager", "remove", "(Ljavax/microedition/lcdui/game/Layer;)V") => lm_remove,
        ("LayerManager", "getSize", "()I") => lm_size, ("LayerManager", "getLayerAt", "(I)Ljavax/microedition/lcdui/game/Layer;") => lm_at,
        ("LayerManager", "setViewWindow", "(IIII)V") => lm_view, ("LayerManager", "paint", "(Ljavax/microedition/lcdui/Graphics;II)V") => lm_paint,
        ("GameCanvas", "<init>", "(Z)V") => gc_init, ("GameCanvas", "getGraphics", "()Ljavax/microedition/lcdui/Graphics;") => gc_gfx,
        ("GameCanvas", "flushGraphics", "()V") | ("GameCanvas", "flushGraphics", "(IIII)V") => gc_flush,
        ("GameCanvas", "getKeyStates", "()I") => gc_teclas, ("GameCanvas", "paint", "(Ljavax/microedition/lcdui/Graphics;)V") => gc_paint,
        _ => return crate::recursos::procurar(cls, nome, desc),
    };
    Some(f)
}

// ---------- Layer ----------
fn l_pos(vm: &mut Vm, a: &[Valor]) -> Rs { si(vm, a[0], 0, a[1].i())?; si(vm, a[0], 1, a[2].i())?; Ok(None) }
fn l_mover(vm: &mut Vm, a: &[Valor]) -> Rs { let (x, y) = (ie(vm, a[0], 0)?.wrapping_add(a[1].i()), ie(vm, a[0], 1)?.wrapping_add(a[2].i())); si(vm, a[0], 0, x)?; si(vm, a[0], 1, y)?; Ok(None) }
fn l_x(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 0)?)) }
fn l_y(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 1)?)) }
fn l_w(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 2)?)) }
fn l_h(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 3)?)) }
fn l_vis(vm: &mut Vm, a: &[Valor]) -> Rs { si(vm, a[0], 4, (a[1].i() != 0) as i32)?; Ok(None) }
fn l_visivel(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 4)?)) }

// ---------- Sprite ----------
#[derive(Clone, Copy)]
struct Spr { x: i32, y: i32, vis: bool, fw: i32, fh: i32, tr: i32, col: (i32, i32, i32, i32), rx: i32, ry: i32, img: usize, sx: i32, sy: i32 }
impl Spr {
    fn dim(&self) -> (i32, i32) { dims(self.tr, self.fw, self.fh) }
    /// deslocamento do pixel de referencia dentro do quadro transformado
    fn ref_off(&self) -> (i32, i32) { mapa(self.tr, self.rx, self.ry, self.fw, self.fh) }
    /// retangulo de colisao em coordenadas absolutas (w ou h = 0: vazio)
    fn rect(&self) -> (i32, i32, i32, i32) {
        let (cx, cy, cw, ch) = self.col; if cw <= 0 || ch <= 0 { return (self.x, self.y, 0, 0) }
        let p = mapa(self.tr, cx, cy, self.fw, self.fh); let q = mapa(self.tr, cx + cw - 1, cy + ch - 1, self.fw, self.fh);
        (self.x + p.0.min(q.0), self.y + p.1.min(q.1), (p.0 - q.0).abs() + 1, (p.1 - q.1).abs() + 1)
    }
    /// pixel opaco (alfa != 0) do sprite na posicao absoluta (ax,ay)
    fn opaco(&self, vm: &Vm, ax: i32, ay: i32) -> bool {
        let (lx, ly) = (ax - self.x, ay - self.y); let (dw, dh) = self.dim();
        if lx < 0 || ly < 0 || lx >= dw || ly >= dh { return false }
        let (ux, uy) = mapa(inversa(self.tr), lx, ly, dw, dh);
        vm.imagens[self.img].pega(self.sx + ux, self.sy + uy) >> 24 != 0
    }
}
fn quadro_bruto(vm: &Vm, r: Valor) -> Result<i32, Th> {
    let (f, seq) = (ie(vm, r, 8)?, campo(vm, r, 9)?);
    if seq.r() == 0 { Ok(f) } else { Ok(vm.aload(seq.r(), f)?.i()) }
}
fn snap(vm: &Vm, r: Valor) -> Result<Spr, Th> {
    let img = img_idx(vm, campo(vm, r, 5)?)?; let (fw, fh) = (ie(vm, r, 6)?, ie(vm, r, 7)?);
    let f = quadro_bruto(vm, r)?; let cols = (vm.imagens[img].w / fw.max(1)).max(1);
    Ok(Spr { x: ie(vm, r, 0)?, y: ie(vm, r, 1)?, vis: ie(vm, r, 4)? != 0, fw, fh, tr: ie(vm, r, 12)?, col: (ie(vm, r, 13)?, ie(vm, r, 14)?, ie(vm, r, 15)?, ie(vm, r, 16)?),
        rx: ie(vm, r, 10)?, ry: ie(vm, r, 11)?, img, sx: (f % cols) * fw, sy: (f / cols) * fh })
}
/// Valida e instala imagem/quadros; devolve o numero de quadros.
fn s_quadros(vm: &Vm, img: Valor, fw: i32, fh: i32) -> Result<(usize, i32), Th> {
    let i = img_idx(vm, img)?; let (w, h) = (vm.imagens[i].w, vm.imagens[i].h);
    if fw <= 0 || fh <= 0 || w % fw != 0 || h % fh != 0 { return iae() }
    Ok((i, (w / fw) * (h / fh)))
}
fn s_def(vm: &mut Vm, s: Valor, img: Valor, fw: i32, fh: i32) -> Result<(), Th> {
    let (_, n) = s_quadros(vm, img, fw, fh)?;
    set_campo(vm, s, 5, img)?; for (i, v) in [(6, fw), (7, fh), (8, 0), (10, 0), (11, 0), (12, 0), (13, 0), (14, 0), (15, fw), (16, fh), (17, n), (2, fw), (3, fh)] { si(vm, s, i, v)? }
    set_campo(vm, s, 9, Valor::R(0))
}
fn s_init1(vm: &mut Vm, a: &[Valor]) -> Rs { let i = img_idx(vm, a[1])?; let (w, h) = (vm.imagens[i].w, vm.imagens[i].h); s_def(vm, a[0], a[1], w, h)?; Ok(None) }
fn s_init3(vm: &mut Vm, a: &[Valor]) -> Rs { s_def(vm, a[0], a[1], a[2].i(), a[3].i())?; Ok(None) }
fn s_copia(vm: &mut Vm, a: &[Valor]) -> Rs { for i in 0..18 { let v = campo(vm, a[1], i)?; set_campo(vm, a[0], i, v)? } Ok(None) }
fn s_defref(vm: &mut Vm, a: &[Valor]) -> Rs { si(vm, a[0], 10, a[1].i())?; si(vm, a[0], 11, a[2].i())?; Ok(None) }
fn s_setref(vm: &mut Vm, a: &[Valor]) -> Rs { let s = snap(vm, a[0])?; let o = s.ref_off(); si(vm, a[0], 0, a[1].i().wrapping_sub(o.0))?; si(vm, a[0], 1, a[2].i().wrapping_sub(o.1))?; Ok(None) }
fn s_refx(vm: &mut Vm, a: &[Valor]) -> Rs { let s = snap(vm, a[0])?; Ok(Some(Valor::I(s.x.wrapping_add(s.ref_off().0)))) }
fn s_refy(vm: &mut Vm, a: &[Valor]) -> Rs { let s = snap(vm, a[0])?; Ok(Some(Valor::I(s.y.wrapping_add(s.ref_off().1)))) }
fn tam_seq(vm: &Vm, s: Valor) -> Result<i32, Th> { let q = campo(vm, s, 9)?; if q.r() == 0 { ie(vm, s, 17) } else { Ok(vm.alen(q.r())? as i32) } }
fn s_setframe(vm: &mut Vm, a: &[Valor]) -> Rs { let f = a[1].i(); if f < 0 || f >= tam_seq(vm, a[0])? { return ioobe() } si(vm, a[0], 8, f)?; Ok(None) }
fn s_getframe(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 8)?)) }
fn s_nraw(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 17)?)) }
fn s_nseq(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(tam_seq(vm, a[0])?))) }
fn s_next(vm: &mut Vm, a: &[Valor]) -> Rs { let n = tam_seq(vm, a[0])?; let f = (ie(vm, a[0], 8)? + 1) % n.max(1); si(vm, a[0], 8, f)?; Ok(None) }
fn s_prev(vm: &mut Vm, a: &[Valor]) -> Rs { let n = tam_seq(vm, a[0])?.max(1); let f = (ie(vm, a[0], 8)? + n - 1) % n; si(vm, a[0], 8, f)?; Ok(None) }
fn s_setseq(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() != 0 {
        let n = vm.alen(a[1].r())?; let nf = ie(vm, a[0], 17)?;
        if n == 0 { return ioobe() }
        for k in 0..n { let v = vm.aload(a[1].r(), k as i32)?.i(); if v < 0 || v >= nf { return ioobe() } }
    }
    set_campo(vm, a[0], 9, a[1])?; si(vm, a[0], 8, 0)?; Ok(None)
}
fn s_setimg(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (fw, fh) = (a[2].i(), a[3].i()); let (_, n) = s_quadros(vm, a[1], fw, fh)?; let s = snap(vm, a[0])?;
    let (ox, oy) = s.ref_off(); let (px, py) = (s.x.wrapping_add(ox), s.y.wrapping_add(oy)); // pixel de referencia em coordenadas do painter
    let mudou = (fw, fh) != (s.fw, s.fh);
    set_campo(vm, a[0], 5, a[1])?; si(vm, a[0], 6, fw)?; si(vm, a[0], 7, fh)?;
    if n < ie(vm, a[0], 17)? { si(vm, a[0], 8, 0)?; set_campo(vm, a[0], 9, Valor::R(0))? }
    si(vm, a[0], 17, n)?;
    if mudou { for (i, v) in [(10, 0), (11, 0), (13, 0), (14, 0), (15, fw), (16, fh)] { si(vm, a[0], i, v)? } }
    let s = snap(vm, a[0])?; let (dw, dh) = s.dim(); let (nx, ny) = s.ref_off();
    si(vm, a[0], 2, dw)?; si(vm, a[0], 3, dh)?; si(vm, a[0], 0, px.wrapping_sub(nx))?; si(vm, a[0], 1, py.wrapping_sub(ny))?; Ok(None)
}
fn s_defcol(vm: &mut Vm, a: &[Valor]) -> Rs { if a[3].i() < 0 || a[4].i() < 0 { return iae() } for k in 0..4 { si(vm, a[0], 13 + k, a[1 + k].i())? } Ok(None) }
fn s_settr(vm: &mut Vm, a: &[Valor]) -> Rs {
    let t = a[1].i(); if !(0..=7).contains(&t) { return iae() }
    let s = snap(vm, a[0])?; let (ox, oy) = s.ref_off(); si(vm, a[0], 12, t)?;
    let s = snap(vm, a[0])?; let (nx, ny) = s.ref_off(); let (dw, dh) = s.dim();
    si(vm, a[0], 2, dw)?; si(vm, a[0], 3, dh)?; si(vm, a[0], 0, s.x.wrapping_add(ox - nx))?; si(vm, a[0], 1, s.y.wrapping_add(oy - ny))?; Ok(None)
}
fn s_col_s(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (p, q) = (snap(vm, a[0])?, snap(vm, a[1])?);
    if !p.vis || !q.vis { return Ok(Some(Valor::I(0))) }
    let Some((x, y, w, h)) = inter(p.rect(), q.rect()) else { return Ok(Some(Valor::I(0))) };
    if a[2].i() == 0 { return Ok(Some(Valor::I(1))) }
    for yy in y..y + h { for xx in x..x + w { if p.opaco(vm, xx, yy) && q.opaco(vm, xx, yy) { return Ok(Some(Valor::I(1))) } } }
    Ok(Some(Valor::I(0)))
}
fn s_col_i(vm: &mut Vm, a: &[Valor]) -> Rs {
    let p = snap(vm, a[0])?; let im = img_idx(vm, a[1])?; let (iw, ih) = (vm.imagens[im].w, vm.imagens[im].h); let (ix, iy) = (a[2].i(), a[3].i());
    if !p.vis { return Ok(Some(Valor::I(0))) }
    let Some((x, y, w, h)) = inter(p.rect(), (ix, iy, iw, ih)) else { return Ok(Some(Valor::I(0))) };
    if a[4].i() == 0 { return Ok(Some(Valor::I(1))) }
    for yy in y..y + h { for xx in x..x + w { if p.opaco(vm, xx, yy) && vm.imagens[im].pega(xx - ix, yy - iy) >> 24 != 0 { return Ok(Some(Valor::I(1))) } } }
    Ok(Some(Valor::I(0)))
}
fn s_col_t(vm: &mut Vm, a: &[Valor]) -> Rs {
    let p = snap(vm, a[0])?; let t = Til::le(vm, a[1])?;
    if !p.vis || !t.vis { return Ok(Some(Valor::I(0))) }
    let Some(r) = inter(p.rect(), (t.x, t.y, t.cols * t.tw, t.rows * t.th)) else { return Ok(Some(Valor::I(0))) };
    let (c0, c1) = ((r.0 - t.x) / t.tw, (r.0 + r.2 - 1 - t.x) / t.tw); let (r0, r1) = ((r.1 - t.y) / t.th, (r.1 + r.3 - 1 - t.y) / t.th);
    for cy in r0..=r1 { for cx in c0..=c1 {
        let tile = t.tile(cx, cy); if tile == 0 { continue }
        if a[2].i() == 0 { return Ok(Some(Valor::I(1))) }
        let Some((x, y, w, h)) = inter(r, (t.x + cx * t.tw, t.y + cy * t.th, t.tw, t.th)) else { continue };
        let (tx0, ty0) = (t.x + cx * t.tw, t.y + cy * t.th);
        for yy in y..y + h { for xx in x..x + w { if p.opaco(vm, xx, yy) && vm.imagens[t.img].pega(t.sx(tile) + xx - tx0, t.sy(tile) + yy - ty0) >> 24 != 0 { return Ok(Some(Valor::I(1))) } } }
    } }
    Ok(Some(Valor::I(0)))
}
fn s_paint(vm: &mut Vm, a: &[Valor]) -> Rs {
    gi(vm, a[1])?; // null -> NPE
    let s = snap(vm, a[0])?; if !s.vis { return Ok(None) }
    let imgobj = campo(vm, a[0], 5)?;
    com_src(vm, a[1], imgobj, |d, gf, src| g::draw_regiao(d, gf, src, s.sx, s.sy, s.fw, s.fh, s.tr, s.x, s.y, TL))
}

// ---------- TiledLayer ----------
struct Til { x: i32, y: i32, vis: bool, cols: i32, rows: i32, tw: i32, th: i32, img: usize, tcols: i32, cells: Vec<i32>, anim: Vec<i32> }
impl Til {
    fn le(vm: &Vm, r: Valor) -> Result<Til, Th> {
        let img = img_idx(vm, campo(vm, r, 5)?)?; let (tw, th) = (ie(vm, r, 8)?, ie(vm, r, 9)?);
        let v = |q: Valor| -> Vec<i32> { match vm.obj(q.r()) { Ok(Obj::Is(v)) => v.clone(), _ => Vec::new() } };
        Ok(Til { x: ie(vm, r, 0)?, y: ie(vm, r, 1)?, vis: ie(vm, r, 4)? != 0, cols: ie(vm, r, 6)?, rows: ie(vm, r, 7)?, tw, th, img, tcols: (vm.imagens[img].w / tw.max(1)).max(1),
            cells: v(campo(vm, r, 10)?), anim: v(campo(vm, r, 11)?) })
    }
    /// tile estatico (0 = vazio) da celula, resolvendo tiles animados
    fn tile(&self, c: i32, r: i32) -> i32 {
        let v = self.cells.get((r * self.cols + c) as usize).copied().unwrap_or(0);
        if v < 0 { self.anim.get((-v - 1) as usize).copied().unwrap_or(0) } else { v }
    }
    fn sx(&self, t: i32) -> i32 { ((t - 1) % self.tcols) * self.tw }
    fn sy(&self, t: i32) -> i32 { ((t - 1) / self.tcols) * self.th }
}
fn t_ntiles(vm: &Vm, img: Valor, tw: i32, th: i32) -> Result<i32, Th> {
    let i = img_idx(vm, img)?; let (w, h) = (vm.imagens[i].w, vm.imagens[i].h);
    if tw <= 0 || th <= 0 || w % tw != 0 || h % th != 0 { return iae() }
    Ok((w / tw) * (h / th))
}
fn t_init(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (c, r, tw, th) = (a[1].i(), a[2].i(), a[4].i(), a[5].i());
    if c <= 0 || r <= 0 || (c as i64) * (r as i64) > MAX_CELULAS as i64 { return iae() }
    let n = t_ntiles(vm, a[3], tw, th)?;
    let cel = vm.alloc(Obj::Is(alloc::vec![0; (c * r) as usize]));
    set_campo(vm, a[0], 5, a[3])?;
    for (i, v) in [(6, c), (7, r), (8, tw), (9, th), (12, 0), (13, n), (2, c * tw), (3, r * th)] { si(vm, a[0], i, v)? }
    set_campo(vm, a[0], 10, Valor::R(cel))?; set_campo(vm, a[0], 11, Valor::R(0))?; Ok(None)
}
fn t_tileset(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (tw, th) = (a[2].i(), a[3].i()); let n = t_ntiles(vm, a[1], tw, th)?;
    let (c, r) = (ie(vm, a[0], 6)?, ie(vm, a[0], 7)?);
    if n < ie(vm, a[0], 13)? { // menos tiles que antes: limpa tudo
        let cel = vm.alloc(Obj::Is(alloc::vec![0; (c * r) as usize])); set_campo(vm, a[0], 10, Valor::R(cel))?;
        set_campo(vm, a[0], 11, Valor::R(0))?; si(vm, a[0], 12, 0)?;
    }
    set_campo(vm, a[0], 5, a[1])?; for (i, v) in [(8, tw), (9, th), (13, n), (2, c * tw), (3, r * th)] { si(vm, a[0], i, v)? }
    Ok(None)
}
fn t_criaanim(vm: &mut Vm, a: &[Valor]) -> Rs {
    let e = a[1].i(); if e < 1 || e > ie(vm, a[0], 13)? { return ioobe() }
    let n = ie(vm, a[0], 12)? as usize; let mut v = match vm.obj(campo(vm, a[0], 11)?.r()) { Ok(Obj::Is(v)) => v.clone(), _ => Vec::new() };
    v.resize(n, 0); v.push(e); let r = vm.alloc(Obj::Is(v));
    set_campo(vm, a[0], 11, Valor::R(r))?; si(vm, a[0], 12, n as i32 + 1)?; Ok(Some(Valor::I(-(n as i32) - 1)))
}
fn anim_ref(vm: &Vm, t: Valor, idx: i32) -> Result<u32, Th> { let n = ie(vm, t, 12)?; if idx >= 0 || -idx > n { return ioobe() } Ok(campo(vm, t, 11)?.r()) }
fn t_setanim(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (i, e) = (a[1].i(), a[2].i()); let r = anim_ref(vm, a[0], i)?; if e < 0 || e > ie(vm, a[0], 13)? { return ioobe() }
    vm.astore(r, -i - 1, Valor::I(e))?; Ok(None)
}
fn t_getanim(vm: &mut Vm, a: &[Valor]) -> Rs { let i = a[1].i(); let r = anim_ref(vm, a[0], i)?; Ok(Some(vm.aload(r, -i - 1)?)) }
fn celula(vm: &Vm, t: Valor, c: i32, r: i32) -> Result<(u32, i32), Th> {
    let (nc, nr) = (ie(vm, t, 6)?, ie(vm, t, 7)?); if c < 0 || r < 0 || c >= nc || r >= nr { return ioobe() }
    Ok((campo(vm, t, 10)?.r(), r * nc + c))
}
fn valida_tile(vm: &Vm, t: Valor, v: i32) -> Result<(), Th> { if v > ie(vm, t, 13)? || -v > ie(vm, t, 12)? { ioobe() } else { Ok(()) } }
fn t_setcell(vm: &mut Vm, a: &[Valor]) -> Rs { let (r, i) = celula(vm, a[0], a[1].i(), a[2].i())?; valida_tile(vm, a[0], a[3].i())?; vm.astore(r, i, Valor::I(a[3].i()))?; Ok(None) }
fn t_getcell(vm: &mut Vm, a: &[Valor]) -> Rs { let (r, i) = celula(vm, a[0], a[1].i(), a[2].i())?; Ok(Some(vm.aload(r, i)?)) }
fn t_fill(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (c, r, w, h, v) = (a[1].i(), a[2].i(), a[3].i(), a[4].i(), a[5].i());
    if w < 0 || h < 0 { return iae() }
    let (nc, nr) = (ie(vm, a[0], 6)?, ie(vm, a[0], 7)?);
    if c < 0 || r < 0 || c as i64 + w as i64 > nc as i64 || r as i64 + h as i64 > nr as i64 { return ioobe() }
    valida_tile(vm, a[0], v)?; let arr = campo(vm, a[0], 10)?.r();
    for y in r..r + h { for x in c..c + w { vm.astore(arr, y * nc + x, Valor::I(v))? } } Ok(None)
}
fn t_tw(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 8)?)) }
fn t_th(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 9)?)) }
fn t_cols(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 6)?)) }
fn t_rows(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(campo(vm, a[0], 7)?)) }
fn t_paint(vm: &mut Vm, a: &[Valor]) -> Rs {
    let gs = vm.gfx[gi(vm, a[1])?]; let t = Til::le(vm, a[0])?; if !t.vis { return Ok(None) }
    let (cx, cy, cw, ch) = gs.clip; if cw <= 0 || ch <= 0 { return Ok(None) }
    let c0 = (cx as i64 - t.x as i64).div_euclid(t.tw as i64).max(0); let c1 = ((cx as i64 + cw as i64 - 1) - t.x as i64).div_euclid(t.tw as i64).min(t.cols as i64 - 1);
    let r0 = (cy as i64 - t.y as i64).div_euclid(t.th as i64).max(0); let r1 = ((cy as i64 + ch as i64 - 1) - t.y as i64).div_euclid(t.th as i64).min(t.rows as i64 - 1);
    let mut desenhos: Vec<(i32, i32, i32, i32)> = Vec::new();
    for r in r0..=r1 { for c in c0..=c1 { let (c, r) = (c as i32, r as i32); let v = t.tile(c, r); if v > 0 { desenhos.push((t.sx(v), t.sy(v), t.x + c * t.tw, t.y + r * t.th)) } } }
    let imgobj = campo(vm, a[0], 5)?; let (tw, th) = (t.tw, t.th);
    com_src(vm, a[1], imgobj, |d, gf, src| for &(sx, sy, x, y) in &desenhos { g::draw_regiao(d, gf, src, sx, sy, tw, th, 0, x, y, TL) })
}

// ---------- LayerManager ----------  campos: 0..3 janela de visao, 4 lista (Obj::Rs; indice 0 = camada de cima)
fn lista(vm: &Vm, lm: Valor) -> Result<Vec<u32>, Th> { match vm.obj(campo(vm, lm, 4)?.r())? { Obj::Rs(v) => Ok(v.clone()), _ => Ok(Vec::new()) } }
fn grava(vm: &mut Vm, lm: Valor, v: Vec<u32>) -> Rs { let r = vm.alloc(Obj::Rs(v)); set_campo(vm, lm, 4, Valor::R(r))?; Ok(None) }
fn lm_init(vm: &mut Vm, a: &[Valor]) -> Rs { for (i, v) in [(0, 0), (1, 0), (2, i32::MAX), (3, i32::MAX)] { si(vm, a[0], i, v)? } grava(vm, a[0], Vec::new()) }
fn lm_append(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(Th::Throw("java/lang/NullPointerException")) }
    let mut v = lista(vm, a[0])?; v.retain(|&x| x != a[1].r()); v.push(a[1].r()); grava(vm, a[0], v)
}
fn lm_insert(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(Th::Throw("java/lang/NullPointerException")) }
    let mut v = lista(vm, a[0])?; v.retain(|&x| x != a[1].r());
    let i = a[2].i(); if i < 0 || i as usize > v.len() { return ioobe() }
    v.insert(i as usize, a[1].r()); grava(vm, a[0], v)
}
fn lm_remove(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(Th::Throw("java/lang/NullPointerException")) }
    let mut v = lista(vm, a[0])?; v.retain(|&x| x != a[1].r()); grava(vm, a[0], v)
}
fn lm_size(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(lista(vm, a[0])?.len() as i32))) }
fn lm_at(vm: &mut Vm, a: &[Valor]) -> Rs { let v = lista(vm, a[0])?; let i = a[1].i(); if i < 0 || i as usize >= v.len() { return ioobe() } Ok(Some(Valor::R(v[i as usize]))) }
fn lm_view(vm: &mut Vm, a: &[Valor]) -> Rs { if a[3].i() < 0 || a[4].i() < 0 { return iae() } for k in 0..4 { si(vm, a[0], k, a[1 + k].i())? } Ok(None) }
fn lm_paint(vm: &mut Vm, a: &[Valor]) -> Rs {
    let gix = gi(vm, a[1])?; let (vx, vy, vw, vh) = (ie(vm, a[0], 0)?, ie(vm, a[0], 1)?, ie(vm, a[0], 2)?, ie(vm, a[0], 3)?);
    let (px, py) = (a[2].i(), a[3].i()); let salvo: Gfx = vm.gfx[gix]; let camadas = lista(vm, a[0])?;
    // a janela (vx,vy,vw,vh) aparece em (px,py): translada o desenho e leva o clip antigo para o novo sistema de coordenadas
    let (dx, dy) = (px.wrapping_sub(vx), py.wrapping_sub(vy)); let c = salvo.clip;
    let Some(clip) = inter((c.0.wrapping_sub(dx), c.1.wrapping_sub(dy), c.2, c.3), (vx, vy, vw, vh)) else { return Ok(None) };
    vm.gfx[gix].clip = clip; vm.gfx[gix].tx = salvo.tx.wrapping_add(dx); vm.gfx[gix].ty = salvo.ty.wrapping_add(dy);
    let mut r = Ok(None);
    for &l in camadas.iter().rev() {
        let c = vm.cls_de(l);
        r = if vm.sub(c, CL_SPRITE) { s_paint(vm, &[Valor::R(l), a[1]]) } else if vm.sub(c, CL_TILED) { t_paint(vm, &[Valor::R(l), a[1]]) } else { Ok(None) };
        if r.is_err() { break }
    }
    vm.gfx[gix] = salvo; r
}

// ---------- GameCanvas ----------
fn buffer(vm: &mut Vm, c: Valor) -> Result<Valor, Th> {
    let b = campo(vm, c, 2)?;
    if b.r() != 0 { // canvas redimensionado (16:9 <-> normal): o buffer acompanha a tela, senao o jogo desenha com largura antiga
        let i = img_idx(vm, b)?; let (w, h) = (vm.tela.w.max(1), vm.tela.h.max(1));
        if vm.imagens[i].w != w || vm.imagens[i].h != h { vm.px_imagens = vm.px_imagens.saturating_sub(vm.imagens[i].px.len()) + (w * h) as usize; vm.imagens[i] = g::Img::nova(w, h, 0xFFFFFFFF) }
        return Ok(b)
    }
    let img = g::Img::nova(vm.tela.w.max(1), vm.tela.h.max(1), 0xFFFFFFFF);
    let b = registrar(vm, img)?.ok_or(Th::Fatal("buffer"))?; set_campo(vm, c, 2, b)?; Ok(b)
}
fn gc_init(vm: &mut Vm, a: &[Valor]) -> Rs { si(vm, a[0], 1, (a[1].i() != 0) as i32)?; Ok(None) }
fn gc_gfx(vm: &mut Vm, a: &[Valor]) -> Rs { let b = buffer(vm, a[0])?; i_gfx(vm, &[b]) }
fn gc_flush(vm: &mut Vm, _: &[Valor]) -> Rs { vm.sujo = true; Ok(None) } // o host chama paint() -> gc_paint copia o buffer
fn gc_paint(vm: &mut Vm, a: &[Valor]) -> Rs { let b = buffer(vm, a[0])?; com_src(vm, a[1], b, |d, gf, src| g::draw_regiao(d, gf, src, 0, 0, src.w, src.h, 0, 0, 0, TL)) }
fn gc_teclas(vm: &mut Vm, _: &[Valor]) -> Rs { let (d, l) = vm.ks; vm.ks.1 = 0; Ok(Some(Valor::I(d | l))) }

/// Chamado pelo host a cada tecla: atualiza o estado de `getKeyStates` (bit = 1 << gameAction, como UP_PRESSED etc.).
pub fn tecla(vm: &mut Vm, codigo: i32, baixo: bool) {
    let a = crate::lcdui::acao_de_tecla(codigo); if a == 0 { return }
    let b = 1 << a; if baixo { vm.ks.0 |= b; vm.ks.1 |= b } else { vm.ks.0 &= !b }
}
/// true se o Displayable atual e um GameCanvas criado com suppressKeyEvents (keyPressed etc. nao sao chamados).
pub fn suprime(vm: &Vm) -> bool {
    vm.atual != 0 && vm.sub(vm.cls_de(vm.atual), CL_GC) && matches!(campo(vm, Valor::R(vm.atual), 1), Ok(Valor::I(1)))
}
