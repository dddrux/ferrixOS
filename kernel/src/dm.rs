//! Gerenciador de login grafico (estilo LightDM), no "tty7". Tema escuro, tudo desenhado por codigo.
//! Tab troca de campo, Enter entra, Esc limpa; Ctrl+Alt+F1..F6 vai para os terminais de texto.
use crate::{console, fb, keyboard, rtc, tty};
use alloc::{format, string::String};
use kcore::scancode::Key;

pub enum Out { Tty(usize), Login(usize) }

// Mesmas cores e medidas do desktop (userland/rx.c): painel embaixo, janela com barra de titulo azul.
const ACC: u32 = 0x4A6FA5; const PANEL: u32 = 0x262A31; const LINE: u32 = 0x4A5160; const BTN: u32 = 0x39414D;
const WIN: u32 = 0x2B313A; const BORDER: u32 = 0x2F4468; const PH: usize = 28; const TH: usize = 20;
const BOX_W: usize = 360; const BOX_H: usize = 190;

fn origin() -> (usize, usize, usize, usize) {
    let (w, h) = fb::mode().map_or((640, 480), |m| (m.w as usize, m.h as usize));
    (w, h, (w - BOX_W) / 2, (h - PH - BOX_H) / 2)
}
fn background() {
    let (w, h, _, _) = origin();
    for y in 0..h { let t = (y * 32 / h) as u32; fb::rect(0, y, w, 1, 0x16202E + t * 0x000102) }
    let y = h - PH;
    fb::rect(0, y, w, PH, PANEL); fb::rect(0, y, w, 1, LINE);
    fb::rect(3, y + 3, 62, PH - 6, BTN); fb::text(10, y + 6, "Ferrix", 0xFFFFFF, 1);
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
    // avatar: cabeca e ombros
    fb::rect(x + 40, y + 40, 24, 24, 0x7D8896); fb::rect(x + 28, y + 68, 48, 28, 0x7D8896);
    field(x + 108, y + 36, user, "usuario", focus == 0);
    let mask: String = pass.chars().map(|_| '*').collect();
    field(x + 108, y + 72, &mask, "senha", focus == 1);
    fb::text(x + 108, y + 110, msg, 0xE07A6A, 1);
    for (bx, label, c) in [(16, "Esc: limpar", BTN), (BOX_W - 160, "Enter: entrar", ACC)] {
        fb::rect(x + bx, y + 144, 144, 30, c);
        fb::text(x + bx + (144 - label.len() * 8) / 2, y + 151, label, 0xFFFFFF, 1);
    }
}

/// Mostra a tela de login ate alguem entrar ou pedir um terminal. `msg` e o aviso inicial.
pub fn greet(mut msg: &str) -> Out {
    console::set_quiet(true); console::show_cursor(false);
    let (mut user, mut pass, mut focus) = (String::new(), String::new(), 0);
    background();
    loop {
        form(&user, &pass, focus, msg);
        match keyboard::wait_key() {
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

/// Sessao grafica do usuario `i`; volta quando a area de trabalho termina. Devolve o aviso para o greeter.
pub fn session(i: usize) -> String {
    let (uid, home) = tty::user(i);
    let r = crate::task::run_wait_as("/bin/startx", &[String::from("startx")], uid, String::from(home));
    keyboard::drain();
    match r { Ok(0) => String::new(), Ok(st) if st & 0x7f != 0 => { crate::klog::event("sessao", format_args!("rx terminou por sinal {}", st & 0x7f)); crate::klog::flush_quiet(); format!("A sessao travou (sinal {}). Veja o FERRIX.LOG", st & 0x7f) }, Ok(st) => format!("Sessao falhou ({})", st >> 8), Err(e) => format!("Erro {}", e) }
}
