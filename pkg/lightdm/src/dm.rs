//! Gerenciador de login grafico (estilo LightDM), no "tty7". Tema escuro, tudo desenhado por codigo.
//! Tab ou clique troca de campo, Enter entra, Esc limpa; Ctrl+Alt+F1..F6 vai para os terminais de texto, tambem com o desktop aberto.
use crate::{console, fb, input, keyboard, rtc, task, tty};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering::Relaxed};
use kcore::scancode::Key;

pub enum Out { Tty(usize), Login(usize) }

// Mesmas cores e medidas do desktop (userland/rx.c): painel embaixo, janela com barra de titulo azul.
const ACC: u32 = 0x4A6FA5; const PANEL: u32 = 0x262A31; const LINE: u32 = 0x4A5160;
const WIN: u32 = 0x2B313A; const BORDER: u32 = 0x2F4468; const PH: usize = 28; const TH: usize = 20;
const BOX_W: usize = 360; const BOX_H: usize = 206;
/// Sessao escolhida no greeter: 0 = Openbox (rx, /bin/startx), 1 = RDesk (/bin/rdesk, Rust puro).
static SESSAO: AtomicUsize = AtomicUsize::new(0);
fn rdesk_ok() -> bool { crate::uland::arquivo("rdesk").is_some() }
fn sessao() -> usize { if SESSAO.load(Relaxed) == 1 && rdesk_ok() { 1 } else { 0 } }
fn escolher(n: usize) -> bool { if n == 1 && !rdesk_ok() { return false } SESSAO.store(n, Relaxed); true }

// gerado por tools/mkicons.py: avatar 32px (paleta de 64) + usuario, senha e entrar 16px (paleta de 32).
static ICONS: &[u8] = include_bytes!("../../../userland/dm_icons.bin");
const AVATAR: (usize, usize, usize) = (0, 64, 32); // (posicao, cores, lado)
const I_USER: (usize, usize, usize) = (1280, 32, 16); const I_LOCK: (usize, usize, usize) = (1664, 32, 16); const I_GO: (usize, usize, usize) = (2048, 32, 16);
/// Desenha um icone com transparencia sobre a cor lisa `bg`.
fn icon((off, n, side): (usize, usize, usize), x: usize, y: usize, scale: usize, bg: u32) {
    let (pal, px) = ICONS[off..off + n * 4 + side * side].split_at(n * 4);
    for (i, &p) in px.iter().enumerate() {
        let o = p as usize * 4;
        let c = u32::from_le_bytes([pal[o], pal[o + 1], pal[o + 2], pal[o + 3]]);
        let a = c >> 24;
        if a == 0 { continue }
        let mix = |s: u32| (((c >> s & 255) * a + (bg >> s & 255) * (255 - a)) / 255) << s;
        fb::rect(x + i % side * scale, y + i / side * scale, scale, scale, mix(16) | mix(8) | mix(0));
    }
}
fn origin() -> (usize, usize, usize, usize) {
    let (w, h) = fb::mode().map_or((640, 480), |m| (m.w as usize, m.h as usize));
    (w, h, (w - BOX_W) / 2, (h - PH - BOX_H) / 2)
}
/// Fundo pronto na RAM (w*h). Decodificado uma vez; voltar de um terminal so copia.
static FUNDO: AtomicPtr<u32> = AtomicPtr::new(core::ptr::null_mut());
fn fundo(w: usize, h: usize) -> Option<&'static [u32]> {
    let mut p = FUNDO.load(Relaxed);
    if p.is_null() {
        let img = kcore::image::decode(crate::uland::foto()?)?;
        let mut v: Vec<u32> = Vec::new(); v.try_reserve_exact(w * h).ok()?; v.resize(w * h, 0);
        for (y, row) in v.chunks_exact_mut(w).enumerate() { img.cover_row(w, h, y, row) }
        p = Box::leak(v.into_boxed_slice()).as_mut_ptr(); FUNDO.store(p, Relaxed);
    }
    Some(unsafe { core::slice::from_raw_parts(p, w * h) }) // o modo de video nao muda depois do boot
}
fn background() {
    let (w, h, _, _) = origin();
    match fundo(w, h) {
        Some(v) => for (y, row) in v.chunks_exact(w).enumerate() { fb::put_row(0, y, row) },
        None => for y in 0..h { let t = (y * 32 / h) as u32; fb::rect(0, y, w, 1, 0x16202E + t * 0x000102) },
    }
    let y = h - PH;
    fb::rect(0, y, w, PH, PANEL); fb::rect(0, y, w, 1, LINE);
    fb::text(10, y + 6, "Ferrix", 0xFFFFFF, 1);
    let now = rtc::now().fmt();
    fb::text(w.saturating_sub(now.len() * 8 + 10), y + 6, &now, 0xFFFFFF, 1);
}
fn field(x: usize, y: usize, value: &str, hint: &str, focus: bool) {
    fb::rect(x, y, 232, 28, if focus { ACC } else { LINE });
    fb::rect(x + 2, y + 2, 228, 24, 0x1B2027);
    if value.is_empty() && !focus { fb::text(x + 8, y + 6, hint, 0x909090, 1) }
    else {
        let skip = value.chars().count().saturating_sub(26);
        let shown: String = value.chars().skip(skip).collect();
        fb::text(x + 8, y + 6, &shown, 0xFFFFFF, 1);
        if focus { fb::rect(x + 8 + shown.chars().count() * 8, y + 6, 1, 16, 0xFFFFFF) }
    }
}
fn form(user: &str, pass: &str, focus: usize, msg: &str) {
    let (_, _, x, y) = origin();
    fb::rect(x, y, BOX_W, BOX_H, BORDER);
    fb::rect(x + 1, y + 1, BOX_W - 2, TH - 1, ACC);
    fb::text(x + 8, y + 2, "Iniciar sessao", 0xFFFFFF, 1);
    fb::rect(x + 2, y + TH, BOX_W - 4, BOX_H - TH - 2, WIN);
    icon(AVATAR, x + 16, y + 40, 2, WIN);
    icon(I_USER, x + 86, y + 42, 1, WIN);
    icon(I_LOCK, x + 86, y + 78, 1, WIN);
    field(x + 108, y + 36, user, "usuario", focus == 0);
    let mask: String = pass.chars().map(|_| '*').collect();
    field(x + 108, y + 72, &mask, "senha", focus == 1);
    fb::text(x + 108, y + 110, msg, 0xE07A6A, 1);
    fb::rect(x + 108, y + 128, 232, 22, LINE);
    fb::rect(x + 109, y + 129, 230, 20, 0x1B2027);
    fb::text(x + 116, y + 131, if sessao() == 1 { "< Sessao: RDesk (F2) >" } else { "< Sessao: Openbox (F1) >" }, 0xFFFFFF, 1);
    fb::rect(x + 108, y + 160, 232, 30, ACC);
    fb::text(x + 196, y + 167, "Entrar", 0xFFFFFF, 1);
    icon(I_GO, x + 252, y + 167, 1, ACC);
}

const CW: usize = 10; const CH: usize = 16;
struct Mouse { x: usize, y: usize, under: Vec<u32>, open: bool }
impl Mouse {
    fn new() -> Mouse {
        let (w, h, _, _) = origin(); let open = input::has_mouse(); if open { input::open(1) }
        Mouse { x: w / 2, y: h * 3 / 4, under: Vec::new(), open }
    }
    fn show(&mut self) {
        if !self.open { return }
        self.under = fb::snapshot(self.x, self.y, CW, CH).unwrap_or_default();
        for i in 0..CH { let l = if i < 10 { i + 1 } else { 3 }; fb::rect(self.x, self.y + i, l, 1, 0); if l > 2 { fb::rect(self.x + 1, self.y + i, l - 2, 1, 0xFFFFFF) } }
    }
    fn hide(&mut self) { if !self.under.is_empty() { fb::restore(self.x, self.y, CW, CH, &self.under); self.under.clear() } }
    /// Consome os eventos pendentes; `true` = houve clique com o botao esquerdo.
    fn poll(&mut self) -> bool {
        let (w, h, _, _) = origin(); let mut click = false;
        if !self.open || !input::pending(1) { return false }
        self.hide();
        while let Some(e) = input::pop(1) {
            let (ty, code, v) = (u16::from_le_bytes([e[8], e[9]]), u16::from_le_bytes([e[10], e[11]]), i32::from_le_bytes([e[12], e[13], e[14], e[15]]));
            if ty == 2 && code == 0 { self.x = (self.x as i32 + v).clamp(0, (w - CW) as i32) as usize }
            if ty == 2 && code == 1 { self.y = (self.y as i32 + v).clamp(0, (h - CH) as i32) as usize }
            if ty == 1 && code == 0x110 && v == 1 { click = true; break }
        }
        self.show(); click
    }
    /// Tecla equivalente ao ponto clicado; os campos mudam o foco direto.
    fn hit(&self, focus: &mut usize) -> Option<Key> {
        let (_, _, x, y) = origin(); let (mx, my) = (self.x, self.y);
        let inside = |bx: usize, by: usize, bw: usize, bh: usize| mx >= x + bx && mx < x + bx + bw && my >= y + by && my < y + by + bh;
        if inside(108, 36, 232, 28) { *focus = 0 } else if inside(108, 72, 232, 28) { *focus = 1 }
        else if inside(108, 128, 232, 22) { return Some(Key::F(if sessao() == 1 { 1 } else { 2 })) }
        else if inside(108, 160, 232, 30) { *focus = 1; return Some(Key::Char('\n')) }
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
            Key::F(1) => { escolher(0); msg = "" }
            Key::F(2) => { msg = if escolher(1) { "" } else { "RDesk nao esta na imagem (make rdesk)" } }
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

pub fn start(i: usize) -> Result<Session, String> {
    let (uid, home) = tty::user(i);
    let (bin, nome) = if sessao() == 1 { ("/bin/rdesk", "rdesk") } else { ("/bin/startx", "startx") };
    task::spawn_as(bin, &[String::from(nome)], uid, String::from(home)).map(|pid| { OPEN.store(true, Relaxed); Session { pid, shot: None } }).map_err(|e| format!("Erro {}", e))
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
