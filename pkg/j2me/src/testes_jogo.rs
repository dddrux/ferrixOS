//! Game API (Sprite/TiledLayer/LayerManager/GameCanvas) chamada direto nas natives, sem bytecode.
use crate::lcdui::{campo, graphics_da_tela};
use crate::vm::{Valor, Vm};

const L: &str = "javax/microedition/lcdui/";
const IMG: &str = "Ljavax/microedition/lcdui/Image;";
fn i(x: i32) -> Valor { Valor::I(x) }
fn vm(w: i32, h: i32) -> Vm { let mut v = Vm::novo(Box::new(|_: &str| None)); v.definir_tela(w, h); v }
fn cn(c: &str) -> String { alloc::format!("{}game/{}", L, c) }
fn novo(v: &mut Vm, c: &str, desc: &str, args: &[Valor]) -> Valor {
    let o = Valor::R(v.novo_obj(&cn(c)).unwrap()); let mut a = alloc::vec![o]; a.extend_from_slice(args); v.chamar(&cn(c), "<init>", desc, &a).unwrap(); o
}
fn imagem(v: &mut Vm, w: i32, h: i32, f: impl Fn(i32, i32) -> u32) -> Valor {
    let im = v.chamar(&alloc::format!("{}Image", L), "createImage", &alloc::format!("(II){}", IMG), &[i(w), i(h)]).unwrap().unwrap();
    let k = campo(v, im, 0).unwrap().i() as usize;
    for y in 0..h { for x in 0..w { v.imagens[k].px[(y * w + x) as usize] = f(x, y) } }
    im
}
fn m(v: &mut Vm, o: Valor, c: &str, n: &str, d: &str, args: &[Valor]) -> Option<Valor> {
    let mut a = alloc::vec![o]; a.extend_from_slice(args); v.chamar(&cn(c), n, d, &a).unwrap()
}
fn ii(v: Option<Valor>) -> i32 { v.unwrap().i() }
fn sprite(v: &mut Vm, im: Valor, fw: i32, fh: i32) -> Valor { novo(v, "Sprite", &alloc::format!("({}II)V", IMG), &[im, i(fw), i(fh)]) }
fn px(v: &Vm, x: i32, y: i32) -> u32 { v.tela.px[(y * v.tela.w + x) as usize] }
fn limpa(v: &mut Vm) { for p in v.tela.px.iter_mut() { *p = 0xFF000000 } }
fn gtela(v: &mut Vm) -> Valor { Valor::R(graphics_da_tela(v)) }

#[test]
fn quadros_e_sequencia() {
    let mut v = vm(20, 20);
    let im = imagem(&mut v, 6, 2, |x, _| 0xFF000000 | (x / 2) as u32 * 0x10); // 3 quadros 2x2
    let s = sprite(&mut v, im, 2, 2);
    assert_eq!((ii(m(&mut v, s, "Sprite", "getRawFrameCount", "()I", &[])), ii(m(&mut v, s, "Layer", "getWidth", "()I", &[]))), (3, 2));
    m(&mut v, s, "Sprite", "nextFrame", "()V", &[]); m(&mut v, s, "Sprite", "nextFrame", "()V", &[]);
    assert_eq!(ii(m(&mut v, s, "Sprite", "getFrame", "()I", &[])), 2);
    m(&mut v, s, "Sprite", "nextFrame", "()V", &[]); assert_eq!(ii(m(&mut v, s, "Sprite", "getFrame", "()I", &[])), 0);
    m(&mut v, s, "Sprite", "prevFrame", "()V", &[]); assert_eq!(ii(m(&mut v, s, "Sprite", "getFrame", "()I", &[])), 2);
    let seq = Valor::R(v.alloc(crate::vm::Obj::Is(alloc::vec![2, 0])));
    m(&mut v, s, "Sprite", "setFrameSequence", "([I)V", &[seq]);
    assert_eq!((ii(m(&mut v, s, "Sprite", "getFrame", "()I", &[])), ii(m(&mut v, s, "Sprite", "getFrameSequenceLength", "()I", &[]))), (0, 2));
    limpa(&mut v); let g = gtela(&mut v); m(&mut v, s, "Sprite", "paint", "(Ljavax/microedition/lcdui/Graphics;)V", &[g]);
    assert_eq!(px(&v, 0, 0), 0xFF000020); // quadro bruto 2 (x/2 = 2 -> 0x20)
    m(&mut v, s, "Sprite", "nextFrame", "()V", &[]); limpa(&mut v); let g = gtela(&mut v); m(&mut v, s, "Sprite", "paint", "(Ljavax/microedition/lcdui/Graphics;)V", &[g]);
    assert_eq!(px(&v, 1, 1), 0xFF000000); // quadro bruto 0
    assert!(v.chamar(&cn("Sprite"), "setFrame", "(I)V", &[s, i(5)]).is_err());
    let o = Valor::R(v.novo_obj(&cn("Sprite")).unwrap());
    assert!(v.chamar(&cn("Sprite"), "<init>", &alloc::format!("({}II)V", IMG), &[o, im, i(4), i(2)]).is_err()); // 6 % 4 != 0
}

#[test]
fn transformacoes_batem_com_o_rasterizador_e_a_referencia_fica() {
    for t in 0..8 {
        let mut v = vm(12, 12);
        let im = imagem(&mut v, 3, 2, |x, y| 0xFF000000 | ((x + 1) as u32) << 8 | (y + 1) as u32); // cada pixel tem cor unica
        let s = sprite(&mut v, im, 3, 2);
        m(&mut v, s, "Sprite", "defineReferencePixel", "(II)V", &[i(2), i(0)]);
        m(&mut v, s, "Sprite", "setRefPixelPosition", "(II)V", &[i(6), i(6)]);
        m(&mut v, s, "Sprite", "setTransform", "(I)V", &[i(t)]);
        assert_eq!((ii(m(&mut v, s, "Sprite", "getRefPixelX", "()I", &[])), ii(m(&mut v, s, "Sprite", "getRefPixelY", "()I", &[]))), (6, 6), "ref t={}", t);
        limpa(&mut v); let g = gtela(&mut v); m(&mut v, s, "Sprite", "paint", "(Ljavax/microedition/lcdui/Graphics;)V", &[g]);
        let (x0, y0) = (ii(m(&mut v, s, "Layer", "getX", "()I", &[])), ii(m(&mut v, s, "Layer", "getY", "()I", &[])));
        for (py, px_) in (0..2).flat_map(|y| (0..3).map(move |x| (y, x))) {
            let (qx, qy) = crate::jogo::mapa(t, px_, py, 3, 2);
            assert_eq!(px(&v, x0 + qx, y0 + qy), 0xFF000000 | ((px_ + 1) as u32) << 8 | (py + 1) as u32, "t={} pixel {},{}", t, px_, py);
        }
    }
}

#[test]
fn colisao_retangulo_pixel_imagem_e_tiles() {
    let mut v = vm(40, 40);
    // quadro 4x4: so o canto superior esquerdo 2x2 e opaco
    let im = imagem(&mut v, 4, 4, |x, y| if x < 2 && y < 2 { 0xFFFFFFFF } else { 0 });
    let a = sprite(&mut v, im, 4, 4); let b = sprite(&mut v, im, 4, 4);
    m(&mut v, b, "Layer", "setPosition", "(II)V", &[i(3), i(3)]);
    let col = |v: &mut Vm, p: bool| ii(m(v, a, "Sprite", "collidesWith", "(Ljavax/microedition/lcdui/game/Sprite;Z)Z", &[b, i(p as i32)]));
    assert_eq!((col(&mut v, false), col(&mut v, true)), (1, 0)); // retangulos se tocam em (3,3); pixels opacos nao
    m(&mut v, b, "Layer", "setPosition", "(II)V", &[i(1), i(1)]);
    assert_eq!(col(&mut v, true), 1);
    m(&mut v, b, "Layer", "setPosition", "(II)V", &[i(4), i(0)]); assert_eq!(col(&mut v, false), 0); // encostado, nao sobrepoe
    m(&mut v, b, "Layer", "setPosition", "(II)V", &[i(1), i(1)]);
    m(&mut v, b, "Layer", "setVisible", "(Z)V", &[i(0)]); assert_eq!(col(&mut v, false), 0); // invisivel nunca colide
    m(&mut v, b, "Layer", "setVisible", "(Z)V", &[i(1)]);
    m(&mut v, a, "Sprite", "defineCollisionRectangle", "(IIII)V", &[i(2), i(2), i(1), i(1)]); // so o pixel (2,2), transparente em `a`
    assert_eq!((col(&mut v, false), col(&mut v, true)), (1, 0));
    // com transformacao: opaco do `b` vai para o canto inferior direito
    m(&mut v, a, "Sprite", "defineCollisionRectangle", "(IIII)V", &[i(0), i(0), i(4), i(4)]);
    m(&mut v, b, "Layer", "setPosition", "(II)V", &[i(3), i(3)]); m(&mut v, b, "Sprite", "setTransform", "(I)V", &[i(3)]); // ROT180
    let (bx, by) = (ii(m(&mut v, b, "Layer", "getX", "()I", &[])), ii(m(&mut v, b, "Layer", "getY", "()I", &[])));
    assert_eq!((bx, by), (0, 0)); // a referencia (0,0) vai para (3,3) no quadro girado: o sprite recua 3 para ela continuar em (3,3)
    // imagem
    let alvo = imagem(&mut v, 2, 2, |_, _| 0xFF00FF00);
    let ci = |v: &mut Vm, x: i32, y: i32, p: bool| ii(m(v, a, "Sprite", "collidesWith", &alloc::format!("({}IIZ)Z", IMG), &[alvo, i(x), i(y), i(p as i32)]));
    assert_eq!((ci(&mut v, 1, 1, true), ci(&mut v, 2, 2, false), ci(&mut v, 2, 2, true)), (1, 1, 0));
    // TiledLayer: tile 1 = opaco todo, tile 2 = transparente
    let ts = imagem(&mut v, 8, 4, |x, _| if x < 4 { 0xFFFF0000 } else { 0 });
    let t = novo(&mut v, "TiledLayer", &alloc::format!("(II{}II)V", IMG), &[i(5), i(5), ts, i(4), i(4)]);
    m(&mut v, t, "TiledLayer", "setCell", "(III)V", &[i(1), i(1), i(1)]);
    m(&mut v, t, "Layer", "setPosition", "(II)V", &[i(10), i(10)]);
    let ct = |v: &mut Vm, s: Valor, p: bool| ii(m(v, s, "Sprite", "collidesWith", "(Ljavax/microedition/lcdui/game/TiledLayer;Z)Z", &[t, i(p as i32)]));
    m(&mut v, a, "Layer", "setPosition", "(II)V", &[i(0), i(0)]); assert_eq!(ct(&mut v, a, false), 0);
    m(&mut v, a, "Layer", "setPosition", "(II)V", &[i(10), i(10)]); assert_eq!(ct(&mut v, a, false), 0); // so toca a celula (0,0), vazia
    m(&mut v, a, "Layer", "setPosition", "(II)V", &[i(14), i(14)]); assert_eq!((ct(&mut v, a, false), ct(&mut v, a, true)), (1, 1));
    m(&mut v, t, "TiledLayer", "setCell", "(III)V", &[i(1), i(1), i(2)]); assert_eq!((ct(&mut v, a, false), ct(&mut v, a, true)), (1, 0)); // tile transparente
}

#[test]
fn tiledlayer_pinta_celulas_e_animados() {
    let mut v = vm(20, 20);
    let ts = imagem(&mut v, 8, 4, |x, _| if x < 4 { 0xFFFF0000 } else { 0xFF0000FF }); // tile1 vermelho, tile2 azul (4x4)
    let t = novo(&mut v, "TiledLayer", &alloc::format!("(II{}II)V", IMG), &[i(3), i(2), ts, i(4), i(4)]);
    assert_eq!((ii(m(&mut v, t, "Layer", "getWidth", "()I", &[])), ii(m(&mut v, t, "Layer", "getHeight", "()I", &[])), ii(m(&mut v, t, "TiledLayer", "getColumns", "()I", &[]))), (12, 8, 3));
    m(&mut v, t, "TiledLayer", "fillCells", "(IIIII)V", &[i(0), i(0), i(3), i(1), i(1)]);
    m(&mut v, t, "TiledLayer", "setCell", "(III)V", &[i(2), i(1), i(2)]);
    let an = ii(m(&mut v, t, "TiledLayer", "createAnimatedTile", "(I)I", &[i(1)]));
    assert_eq!(an, -1);
    m(&mut v, t, "TiledLayer", "setCell", "(III)V", &[i(0), i(1), i(an)]);
    m(&mut v, t, "Layer", "setPosition", "(II)V", &[i(2), i(3)]);
    let pinta = |v: &mut Vm| { limpa(v); let g = gtela(v); m(v, t, "TiledLayer", "paint", "(Ljavax/microedition/lcdui/Graphics;)V", &[g]); };
    pinta(&mut v);
    assert_eq!((px(&v, 2, 3), px(&v, 13, 3), px(&v, 2, 7), px(&v, 11, 7), px(&v, 1, 3), px(&v, 6, 7)), (0xFFFF0000, 0xFFFF0000, 0xFFFF0000, 0xFF0000FF, 0xFF000000, 0xFF000000));
    m(&mut v, t, "TiledLayer", "setAnimatedTile", "(II)V", &[i(an), i(2)]); pinta(&mut v); // animado 1 agora aponta p/ tile 2
    assert_eq!((px(&v, 2, 7), ii(m(&mut v, t, "TiledLayer", "getAnimatedTile", "(I)I", &[i(an)])), ii(m(&mut v, t, "TiledLayer", "getCell", "(II)I", &[i(0), i(1)]))), (0xFF0000FF, 2, -1));
    m(&mut v, t, "Layer", "setVisible", "(Z)V", &[i(0)]); pinta(&mut v); assert_eq!(px(&v, 2, 3), 0xFF000000);
    assert!(v.chamar(&cn("TiledLayer"), "setCell", "(III)V", &[t, i(3), i(0), i(1)]).is_err()); // coluna fora
    assert!(v.chamar(&cn("TiledLayer"), "setCell", "(III)V", &[t, i(0), i(0), i(9)]).is_err()); // tile inexistente
    // clip: so a metade esquerda e repintada
    m(&mut v, t, "Layer", "setVisible", "(Z)V", &[i(1)]); limpa(&mut v); let g = gtela(&mut v);
    v.chamar(&alloc::format!("{}Graphics", L), "setClip", "(IIII)V", &[g, i(0), i(0), i(6), i(20)]).unwrap();
    m(&mut v, t, "TiledLayer", "paint", "(Ljavax/microedition/lcdui/Graphics;)V", &[g]);
    assert_eq!((px(&v, 5, 3), px(&v, 9, 3)), (0xFFFF0000, 0xFF000000));
}

#[test]
fn layermanager_ordem_janela_e_translate() {
    let mut v = vm(30, 30);
    let ve = imagem(&mut v, 4, 4, |_, _| 0xFFFF0000); let az = imagem(&mut v, 4, 4, |_, _| 0xFF0000FF);
    let (a, b) = (sprite(&mut v, ve, 4, 4), sprite(&mut v, az, 4, 4)); // a = vermelho, b = azul
    m(&mut v, a, "Layer", "setPosition", "(II)V", &[i(10), i(10)]); m(&mut v, b, "Layer", "setPosition", "(II)V", &[i(12), i(12)]);
    let lm = novo(&mut v, "LayerManager", "()V", &[]);
    let lay = "Ljavax/microedition/lcdui/game/Layer;";
    m(&mut v, lm, "LayerManager", "append", &alloc::format!("({})V", lay), &[a]); m(&mut v, lm, "LayerManager", "append", &alloc::format!("({})V", lay), &[b]);
    m(&mut v, lm, "LayerManager", "append", &alloc::format!("({})V", lay), &[a]); // repetido: vai para o fim, sem duplicar
    assert_eq!(ii(m(&mut v, lm, "LayerManager", "getSize", "()I", &[])), 2);
    assert_eq!(m(&mut v, lm, "LayerManager", "getLayerAt", &alloc::format!("(I){}", lay), &[i(0)]), Some(b)); // indice 0 = topo
    let pinta = |v: &mut Vm, x: i32, y: i32| { limpa(v); let g = gtela(v); m(v, lm, "LayerManager", "paint", "(Ljavax/microedition/lcdui/Graphics;II)V", &[g, i(x), i(y)]); g };
    pinta(&mut v, 0, 0);
    assert_eq!((px(&v, 11, 11), px(&v, 13, 13), px(&v, 15, 15)), (0xFFFF0000, 0xFF0000FF, 0xFF0000FF)); // b (indice 0) por cima de a
    m(&mut v, lm, "LayerManager", "insert", &alloc::format!("({}I)V", lay), &[a, i(0)]); pinta(&mut v, 0, 0);
    assert_eq!((px(&v, 13, 13), px(&v, 15, 15)), (0xFFFF0000, 0xFF0000FF)); // a agora no topo
    m(&mut v, lm, "LayerManager", "remove", &alloc::format!("({})V", lay), &[a]); assert_eq!(ii(m(&mut v, lm, "LayerManager", "getSize", "()I", &[])), 1);
    // janela de visao (10,10,6,6) desenhada em (2,3): b em (12,12) cai em (4,5); recorta em 6x6
    m(&mut v, lm, "LayerManager", "setViewWindow", "(IIII)V", &[i(10), i(10), i(6), i(6)]);
    let g = pinta(&mut v, 2, 3);
    assert_eq!((px(&v, 4, 5), px(&v, 7, 8), px(&v, 8, 9), px(&v, 1, 1)), (0xFF0000FF, 0xFF0000FF, 0xFF000000, 0xFF000000)); // b ocupa 4..8 x 5..9, janela vai ate 8x9 (exclusivo)
    let gp = "javax/microedition/lcdui/Graphics";
    assert_eq!((ii(v.chamar(gp, "getTranslateX", "()I", &[g]).unwrap()), ii(v.chamar(gp, "getClipWidth", "()I", &[g]).unwrap())), (0, 30)); // estado restaurado
}

#[test]
fn gamecanvas_buffer_flush_e_teclas() {
    let mut v = vm(16, 16);
    let c = novo(&mut v, "GameCanvas", "(Z)V", &[i(1)]); v.atual = c.r();
    assert!(crate::jogo::suprime(&v));
    let g = m(&mut v, c, "GameCanvas", "getGraphics", "()Ljavax/microedition/lcdui/Graphics;", &[]).unwrap();
    let gp = "javax/microedition/lcdui/Graphics";
    v.chamar(gp, "setColor", "(I)V", &[g, i(0xFF0000)]).unwrap(); v.chamar(gp, "fillRect", "(IIII)V", &[g, i(1), i(1), i(4), i(4)]).unwrap();
    assert_eq!(m(&mut v, c, "GameCanvas", "getGraphics", "()Ljavax/microedition/lcdui/Graphics;", &[]), Some(g)); // mesmo buffer
    limpa(&mut v); assert_eq!(px(&v, 2, 2), 0xFF000000); // o buffer nao aparece antes do flush
    v.sujo = false; m(&mut v, c, "GameCanvas", "flushGraphics", "()V", &[]); assert!(v.sujo);
    let sg = gtela(&mut v); m(&mut v, c, "GameCanvas", "paint", "(Ljavax/microedition/lcdui/Graphics;)V", &[sg]);
    assert_eq!((px(&v, 2, 2), px(&v, 8, 8)), (0xFFFF0000, 0xFFFFFFFF)); // buffer branco com o retangulo vermelho
    // teclas: UP=1<<1, FIRE=1<<8; pressionada e solta antes de ler ainda conta (latch); depois zera
    crate::jogo::tecla(&mut v, 50, true); crate::jogo::tecla(&mut v, 50, false); crate::jogo::tecla(&mut v, 53, true);
    assert_eq!(ii(m(&mut v, c, "GameCanvas", "getKeyStates", "()I", &[])), 2 | 256);
    assert_eq!(ii(m(&mut v, c, "GameCanvas", "getKeyStates", "()I", &[])), 256); // FIRE segue apertada
    crate::jogo::tecla(&mut v, 53, false); assert_eq!(ii(m(&mut v, c, "GameCanvas", "getKeyStates", "()I", &[])), 0);
    let d = novo(&mut v, "GameCanvas", "(Z)V", &[i(0)]); v.atual = d.r(); assert!(!crate::jogo::suprime(&v));
}
