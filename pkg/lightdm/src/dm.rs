//! Gerenciador de login grafico (estilo LightDM), no "tty7". Tema escuro, tudo desenhado por codigo.
//! Tab ou clique troca de campo, Enter entra, Esc limpa; Ctrl+Alt+F1..F6 vai para os terminais de texto, tambem com o desktop aberto.
use crate::{console, fb, input, keyboard, task, tty};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering::Relaxed};
use kcore::scancode::Key;

pub enum Out { Tty(usize), Login(usize) }

// Layout estilo "tela de boas-vindas": avatar grande no centro, campos embaixo, botao redondo ao lado da senha,
// botao de desligar no canto. Formas suavizadas (mascaras alfa de tools/mklogin.py), sem ampliar bitmap nem bordas serrilhadas.
const ACC: u32 = 0x4A6FA5;                                      // tema "Azul" do rdesk
const TH: usize = 22;                                            // barra de titulo (igual a do rdesk)
const WW: usize = 340; const WH: usize = 176; const FW: usize = WW - 32; const FH: usize = 26; const BW: usize = 92; const BH: usize = 26;
const CAP: [usize; 3] = [26, 26, 40];                            // botoes de legenda (minimizar, maximizar, fechar): larguras do rdesk (`janelas::botao`)
/// Sessao: RDesk (/bin/rdesk, Rust puro). O rx (C, /bin/startx) esta DESCONTINUADO: so entra se o rdesk faltar na imagem.
fn rdesk_ok() -> bool { crate::uland::arquivo("rdesk").is_some() }
fn origin() -> (usize, usize, usize, usize) { let (w, h) = fb::mode().map_or((640, 480), |m| (m.w as usize, m.h as usize)); (w, h, 0, 0) }
/// Posicoes (px) da janela de login (centralizada), dos campos, do botao Entrar e dos botoes de legenda.
struct L { wx: usize, wy: usize, fx: usize, uy: usize, py: usize, bx: usize, by: usize }
fn lay() -> L {
    let (w, h, _, _) = origin();
    let wx = (w / 2).saturating_sub(WW / 2); let wy = (h / 2).saturating_sub(WH / 2).max(8);
    L { wx, wy, fx: wx + 16, uy: wy + TH + 28, py: wy + TH + 78, bx: wx + WW - 16 - BW, by: wy + TH + 110 }
}
/// Retangulo (x, y, w, h) do botao de legenda `k` (0 min, 1 max, 2 fechar), como `janelas::botao` do rdesk.
fn cap(l: &L, k: usize) -> (usize, usize, usize, usize) { let x0 = l.wx + WW - 5 - (CAP[0] + CAP[1] + CAP[2]); (x0 + CAP[..k].iter().sum::<usize>(), l.wy + 1, CAP[k], 18) }
fn mix(bg: u32, c: u32, a: u32) -> u32 { let m = |s: u32| (((bg >> s & 255) * (255 - a) + (c >> s & 255) * a) / 255) << s; m(16) | m(8) | m(0) }
/// Fundo pronto na RAM (w*h). A foto como esta (igual ao rdesk), ou (sem foto) um azul com brilho suave; decodificado uma vez.
static FUNDO: AtomicPtr<u32> = AtomicPtr::new(core::ptr::null_mut());
fn azul(x: usize, y: usize, w: usize, h: usize) -> u32 {
    let base = mix(0x0A3A78, 0x2B86CF, (y * 255 / h.max(1)) as u32);
    let (dx, dy) = (if x > w * 6 / 10 { x - w * 6 / 10 } else { w * 6 / 10 - x } as u32, if y > h / 2 { y - h / 2 } else { h / 2 - y } as u32);
    let r2 = (w * w / 3).max(1) as u32; let d2 = dx * dx + dy * dy;
    let g = if d2 >= r2 { 0 } else { 255 - d2 / (r2 / 255).max(1) }; mix(base, 0x7FC4F4, g * g / 255 * 110 / 255)
}
fn fundo(w: usize, h: usize) -> Option<&'static [u32]> {
    let mut p = FUNDO.load(Relaxed);
    if p.is_null() {
        let img = crate::uland::foto().and_then(kcore::image::decode);
        let mut v: Vec<u32> = Vec::new(); v.try_reserve_exact(w * h).ok()?; v.resize(w * h, 0);
        for (y, row) in v.chunks_exact_mut(w).enumerate() {
            match &img {
                Some(im) => { im.cover_row(w, h, y, row); }
                None => for (x, p) in row.iter_mut().enumerate() { *p = azul(x, y, w, h) },
            }
        }
        p = Box::leak(v.into_boxed_slice()).as_mut_ptr(); FUNDO.store(p, Relaxed);
    }
    Some(unsafe { core::slice::from_raw_parts(p, w * h) }) // o modo de video nao muda depois do boot
}
/// Area da tela montada na RAM sobre o fundo; as camadas misturam com alfa e `show` envia tudo de uma vez.
struct Cv { x: usize, y: usize, w: usize, h: usize, px: Vec<u32> }
impl Cv {
    fn new(x: usize, y: usize, w: usize, h: usize) -> Cv {
        let (sw, sh, _, _) = origin(); let bg = fundo(sw, sh); let mut px = Vec::with_capacity(w * h);
        for j in 0..h { for i in 0..w { px.push(match bg { Some(b) => b[(y + j) * sw + x + i], None => 0x1E6EBE }) } }
        Cv { x, y, w, h, px }
    }
    /// Pixel em coordenadas da tela (None fora da area).
    fn at(&mut self, x: usize, y: usize) -> Option<&mut u32> {
        if x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h { let (w, ox, oy) = (self.w, self.x, self.y); Some(&mut self.px[(y - oy) * w + x - ox]) } else { None }
    }
    /// Retangulo em degrade vertical c1 -> c2, com opacidade a/255 (255 = opaco), como o `degrade_alfa` do rdesk.
    fn grad(&mut self, x: usize, y: usize, w: usize, h: usize, c1: u32, c2: u32, a: u32) {
        for j in 0..h {
            let c = mix(c1, c2, (j * 255 / h.max(1)) as u32);
            for i in 0..w { if let Some(p) = self.at(x + i, y + j) { *p = if a >= 255 { c } else { mix(*p, c, a) } } }
        }
    }
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) { self.grad(x, y, w, h, c, c, 255) }
    fn frame(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) { self.rect(x, y, w, 1, c); self.rect(x, y + h - 1, w, 1, c); self.rect(x, y, 1, h, c); self.rect(x + w - 1, y, 1, h, c) }
    fn show(&self) { for j in 0..self.h { fb::put_row(self.x, self.y + j, &self.px[j * self.w..(j + 1) * self.w]) } }
}
/// Botao de vidro do rdesk: brilho na metade de cima, borda escura.
fn vidro(cv: &mut Cv, x: usize, y: usize, w: usize, h: usize, c1: u32, c2: u32, al: u32) {
    for row in 0..h - 1 {
        let c = mix(c1, c2, (row * 255 / h) as u32); let c = if row < h / 2 { mix(c, 0xFFFFFF, 45) } else { c };
        cv.grad(x, y + row, w, 1, c, c, al);
    }
    cv.frame(x, y, w, h, mix(ACC, 0x05080C, 200));
}
/// Botao de legenda do rdesk (`botao_vidro`, janela focada, sem hover): vidro com brilho na metade de cima, cantos de baixo arredondados nas pontas,
/// icone branco com sombra. k: 0 minimizar, 1 maximizar, 2 fechar (vermelho).
fn botao_vidro(cv: &mut Cv, (x, y, w, h): (usize, usize, usize, usize), k: usize) {
    let (c1, c2, al) = if k == 2 { (0xE8907E, 0xC23A28, 215) } else { (mix(ACC, 0xFFFFFF, 150), mix(ACC, 0x10151C, 90), 175) };
    let (il, ir) = (if k == 0 { 2 } else { 0 }, if k == 2 { 2 } else { 0 });
    for row in 0..h - 1 {
        let (li, ri) = (if row + 2 == h { il / 2 } else { 0 }, if row + 2 == h { ir / 2 } else { 0 });
        let c = mix(c1, c2, (row * 255 / h) as u32); let c = if row < h / 2 { mix(c, 0xFFFFFF, 45) } else { c };
        cv.grad(x + li, y + row, w - li - ri, 1, c, c, al);
    }
    let bd = mix(ACC, 0x05080C, 200); cv.rect(x + il, y + h - 1, w - il - ir, 1, bd);
    cv.rect(x, y, 1, h - 1, bd); if k == 2 { cv.rect(x + w - 1, y, 1, h - 1, bd) }
    let (cx, cy) = (x + w / 2, y + h / 2);
    for pass in 0..2usize {
        let (d, col) = if pass == 0 { (1, mix(ACC, 0, 210)) } else { (0, 0xFFFFFF) };
        match k {
            0 => cv.rect(cx - 5 + d, cy + 2 + d, 10, 3, col),
            1 => { cv.rect(cx - 5 + d, cy - 4 + d, 10, 3, col); cv.rect(cx - 5 + d, cy - 1 + d, 1, 5, col); cv.rect(cx + 4 + d, cy - 1 + d, 1, 5, col); cv.rect(cx - 5 + d, cy + 3 + d, 10, 1, col) }
            _ => for s in 0..8 { cv.rect(cx - 4 + s + d, cy - 4 + s + d, 2, 2, col); cv.rect(cx + 3 - s + d, cy - 4 + s + d, 2, 2, col) },
        }
    }
}
/// Papel de parede (a foto do rdesk, sem escurecer); a janela e desenhada por `form`.
fn background() {
    let (w, h, _, _) = origin();
    match fundo(w, h) { Some(v) => for (y, row) in v.chunks_exact(w).enumerate() { fb::put_row(0, y, row) }, None => fb::rect(0, 0, w, h, 0x1E6EBE) }
}
/// Campo escuro com borda do tema (mais clara com foco), como os menus do rdesk.
fn campo(cv: &mut Cv, x: usize, y: usize, focus: bool) {
    cv.rect(x, y, FW, FH, mix(ACC, 0xFFFFFF, if focus { 130 } else { 50 })); cv.rect(x + 1, y + 1, FW - 2, FH - 2, 0x10151C);
}
fn texto_campo(x: usize, y: usize, value: &str, hint: &str, focus: bool) {
    if value.is_empty() { if !focus { fb::text(x + 7, y + 5, hint, 0x8A929E, 1) } else { fb::rect(x + 7, y + 4, 1, 17, 0xFFFFFF) } return }
    let skip = value.chars().count().saturating_sub(35); let shown: String = value.chars().skip(skip).collect();
    fb::text(x + 7, y + 5, &shown, 0xFFFFFF, 1);
    if focus { fb::rect(x + 7 + shown.chars().count() * 8, y + 4, 1, 17, 0xFFFFFF) }
}
/// Janela "Entrar" com a mesma moldura das janelas do rdesk: titulo de vidro com os 3 botoes de legenda, corpo escuro, campos e botao de vidro.
fn form(user: &str, pass: &str, focus: usize, msg: &str) {
    let l = lay(); let (x, y) = (l.wx, l.wy);
    let mut cv = Cv::new(x, y, WW, WH);
    let (ca, cb, al) = (mix(ACC, 0xFFFFFF, 95), mix(ACC, 0x10151C, 110), 140);
    cv.grad(x, y, WW, TH, ca, cb, al);
    cv.grad(x, y + TH, 2, WH - TH, cb, cb, al); cv.grad(x + WW - 2, y + TH, 2, WH - TH, cb, cb, al); cv.grad(x + 2, y + WH - 2, WW - 4, 2, cb, cb, al);
    let bc = mix(ACC, 0xFFFFFF, 100);
    cv.rect(x, y, WW, 1, mix(ACC, 0xFFFFFF, 140)); cv.rect(x, y + WH - 1, WW, 1, bc); cv.rect(x, y + 1, 1, WH - 2, bc); cv.rect(x + WW - 1, y + 1, 1, WH - 2, bc);
    cv.rect(x + 1, y + TH - 1, WW - 2, 1, mix(ACC, 0xFFFFFF, 60)); cv.rect(x + 2, y + TH, WW - 4, WH - TH - 2, 0x1C2530);
    campo(&mut cv, l.fx, l.uy, focus == 0); campo(&mut cv, l.fx, l.py, focus == 1);
    for k in 0..3 { botao_vidro(&mut cv, cap(&l, k), k) }
    vidro(&mut cv, l.bx, l.by, BW, BH, mix(ACC, 0xFFFFFF, 150), mix(ACC, 0x10151C, 90), 215);
    cv.show();
    fb::text(x + 8, y + 2, "Ferrix - Entrar", 0xFFFFFF, 1);
    fb::text(l.fx, l.uy - 18, "Usuario", 0xDDE3EA, 1); fb::text(l.fx, l.py - 18, "Senha", 0xDDE3EA, 1);
    texto_campo(l.fx, l.uy, user, "", focus == 0);
    let mask: String = pass.chars().map(|_| '*').collect(); texto_campo(l.fx, l.py, &mask, "", focus == 1);
    let tx = l.bx + (BW - 6 * 8) / 2; fb::text(tx + 1, l.by + 5 + 1, "Entrar", mix(ACC, 0, 210), 1); fb::text(tx, l.by + 5, "Entrar", 0xFFFFFF, 1);
    fb::text(l.fx, l.by + 5, msg, 0xFF9A8A, 1);
}

static CUR: &[u8] = include_bytes!("../../../userland/cursor.dat"); // seta do capitaine-cursors (tools/mkcursor.py): [w,h,hx,hy] + RGBA
fn cur() -> (usize, usize, usize, usize) { (CUR[0] as usize, CUR[1] as usize, CUR[2] as usize, CUR[3] as usize) }
struct Mouse { x: usize, y: usize, under: Vec<u32>, open: bool } // x,y = ponto ativo da seta
impl Mouse {
    fn new() -> Mouse {
        let (w, h, _, _) = origin(); let open = input::has_mouse(); if open { input::open(1) }
        Mouse { x: w / 2, y: h * 7 / 10, under: Vec::new(), open }
    }
    fn show(&mut self) {
        if !self.open { return }
        let (cw, ch, hx, hy) = cur(); let (ox, oy) = (self.x - hx, self.y - hy);
        self.under = fb::snapshot(ox, oy, cw, ch).unwrap_or_default();
        if self.under.len() < cw * ch { self.under.clear(); return }
        for j in 0..ch { for i in 0..cw {
            let o = 4 + (j * cw + i) * 4; let a = CUR[o + 3] as u32; if a == 0 { continue }
            let c = (CUR[o] as u32) << 16 | (CUR[o + 1] as u32) << 8 | CUR[o + 2] as u32;
            fb::rect(ox + i, oy + j, 1, 1, mix(self.under[j * cw + i], c, a));
        } }
    }
    fn hide(&mut self) { if !self.under.is_empty() { let (cw, ch, hx, hy) = cur(); fb::restore(self.x - hx, self.y - hy, cw, ch, &self.under); self.under.clear() } }
    /// Consome os eventos pendentes; `true` = houve clique com o botao esquerdo.
    fn poll(&mut self) -> bool {
        let (w, h, _, _) = origin(); let (cw, ch, hx, hy) = cur(); let mut click = false;
        if !self.open || !input::pending(1) { return false }
        self.hide();
        while let Some(e) = input::pop(1) {
            let (ty, code, v) = (u16::from_le_bytes([e[8], e[9]]), u16::from_le_bytes([e[10], e[11]]), i32::from_le_bytes([e[12], e[13], e[14], e[15]]));
            if ty == 2 && code == 0 { self.x = (self.x as i32 + v).clamp(hx as i32, (w - cw + hx) as i32) as usize }
            if ty == 2 && code == 1 { self.y = (self.y as i32 + v).clamp(hy as i32, (h - ch + hy) as i32) as usize }
            if ty == 3 && code == 0 { self.x = (v.clamp(0, 65535) as usize * (w - 1) / 65535).clamp(hx, w - cw + hx) } // mouse absoluto do QEMU (vmmouse, teste.sh): 0..65535
            if ty == 3 && code == 1 { self.y = (v.clamp(0, 65535) as usize * (h - 1) / 65535).clamp(hy, h - ch + hy) }
            if ty == 1 && code == 0x110 && v == 1 { click = true; break }
        }
        self.show(); click
    }
    /// Tecla equivalente ao ponto clicado; os campos mudam o foco direto; Entrar envia; o botao fechar da janela desliga.
    fn hit(&self, focus: &mut usize) -> Option<Key> {
        let l = lay(); let c = cap(&l, 2); let (mx, my) = (self.x, self.y);
        let inside = |bx: usize, by: usize, bw: usize, bh: usize| mx >= bx && mx < bx + bw && my >= by && my < by + bh;
        if inside(l.fx, l.uy, FW, FH) { *focus = 0 } else if inside(l.fx, l.py, FW, FH) { *focus = 1 }
        else if inside(l.bx, l.by, BW, BH) { *focus = 1; return Some(Key::Char('\n')) }
        else if inside(c.0, c.1, c.2, c.3) { crate::power::acpi_off() } // botao fechar = desligar (nao ha mais barra com botao de desligar)
        None
    }
}
impl Drop for Mouse { fn drop(&mut self) { if self.open { input::close(1) } } }

/// Mostra a tela de login ate alguem entrar ou pedir um terminal. `msg` e o aviso inicial.
pub fn greet(mut msg: &str) -> Out {
    console::set_quiet(true); console::show_cursor(false);
    let (mut user, mut pass, mut focus) = (String::new(), String::new(), 0);
    let mut mouse = Mouse::new();
    background();
    loop {
        form(&user, &pass, focus, msg);
        mouse.show();
        let k = loop {
            if let Some(k) = keyboard::read_key() { break k }
            if mouse.poll() { if let Some(k) = mouse.hit(&mut focus) { break k } break Key::F(0) }
            task::relax();
        };
        mouse.hide();
        match k {
            Key::CtrlAltF(n) | Key::AltF(n) if (1..=6).contains(&n) => return Out::Tty(n as usize - 1),
            Key::Char('\t') | Key::Up | Key::Down => focus ^= 1,
            Key::Char('\x1b') => { user.clear(); pass.clear(); focus = 0; msg = "" }
            Key::Char('\x08') => { if focus == 0 { user.pop(); } else { pass.pop(); } }
            Key::Char('\n') if focus == 0 => focus = 1,
            Key::Char('\n') => {
                form(&user, &pass, focus, "Verificando...");
                if let Some(i) = tty::auth(user.trim(), &pass) { return Out::Login(i) }
                pass.clear(); msg = "Usuario ou senha errados"
            }
            Key::Char(c) if !c.is_control() => { let s = if focus == 0 { &mut user } else { &mut pass }; if s.len() < 64 { s.push(c) } msg = "" }
            _ => {}
        }
    }
}

/// Sessao grafica em andamento; `shot` guarda a tela enquanto um terminal esta na frente.
pub struct Session { pid: u32, shot: Option<Vec<u32>> }
static OPEN: AtomicBool = AtomicBool::new(false);
pub fn active() -> bool { OPEN.load(Relaxed) }
impl Drop for Session { fn drop(&mut self) { OPEN.store(false, Relaxed) } }
pub enum Front { Ended(String), Tty(usize) }

/// Menu de boot "Instalar Ferrix": a primeira sessao pula o login e abre no instalador.
pub static INSTALL: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
pub fn start(i: usize) -> Result<Session, String> {
    let (uid, home) = tty::user(i);
    let (bin, nome) = if rdesk_ok() { ("/bin/rdesk", "rdesk") } else { ("/bin/startx", "startx") };
    let inst = INSTALL.swap(false, Relaxed) && bin == "/bin/rdesk"; // "Instalar Ferrix": abre direto no instalador (rdesk -i)
    let args = [String::from(nome), String::from("-i")];
    task::spawn_as(bin, &args[..if inst { 2 } else { 1 }], uid, String::from(home)).map(|pid| { OPEN.store(true, Relaxed); Session { pid, shot: None } }).map_err(|e| format!("Erro {}", e))
}

impl Session {
    /// Poe a sessao na frente ate ela terminar ou alguem teclar Ctrl+Alt+F1..F6.
    pub fn front(&mut self) -> Front {
        let (w, h, _, _) = origin();
        console::set_quiet(true); console::show_cursor(false);
        if let Some(v) = self.shot.take() { fb::restore(0, 0, w, h, &v); input::resume(); task::freeze(self.pid, false) }
        keyboard::drain();
        loop {
            match task::wait(self.pid as i32, true) {
                Ok(None) => {}
                Ok(Some((_, st))) => { keyboard::drain(); return Front::Ended(if st == 0 { String::new() } else { format!("Sessao falhou ({})", st >> 8) }) }
                Err(e) => return Front::Ended(format!("Erro {}", e)),
            }
            if let Some(Key::CtrlAltF(n)) = keyboard::read_key() {
                if (1..=6).contains(&n) {
                    task::freeze(self.pid, true);
                    let (w, h, _, _) = origin();
                    match fb::snapshot(0, 0, w, h) { Some(v) => { self.shot = Some(v); return Front::Tty(n as usize - 1) } None => task::freeze(self.pid, false) }
                }
            }
            task::relax();
        }
    }
}
