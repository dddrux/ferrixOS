//! rdesk: desktop do Ferrix em Rust puro (partes 5 a 7).
//! Painel: Iniciar, 4 areas de trabalho, lista de janelas, Wi-Fi, volume e relogio. Os apps (Terminal, Arquivos, Notas, Calculadora, Ajustes) vivem em crates proprios (pkg/app-*) e o rdesk so os hospeda (trait `Aplicativo`).
//! Redesenho so do retangulo que mudou; 5 temas (acento) gravados em /home/live/.rdesk-tema.
//! Teclado: Alt+Tab (seletor), Alt+F4 fecha, Alt+F1 ou Super abre o Iniciar, Ctrl+Alt+1..4 troca de area, Alt+Shift+1..4 manda a janela para a area,
//! Ctrl+Alt+B Navegador, Ctrl+Alt+T Terminal, F Arquivos, N Notas, C Calculadora, A Ajustes, P Fotos, Ctrl+Alt+Backspace sai.
#![no_std]
#![no_main]
use core::arch::global_asm;
use app_ajustes::{Ajustes, PAPEIS, TEMAS};
use app_arquivos::Arquivos;
use app_calculadora::Calculadora;
use app_fotos::Fotos;
use app_gba::JanelaGba;
use app_j2me::JanelaJ2me;
use app_instalador::Instalador;
use app_notas::{Notas, ARQUIVO_PADRAO as NOTAS_ARQ};
use app_terminal::Terminal;
use libferrix::{icones::ids as ic, app::{Aplicativo, Area, Ctx, Efeito}, apps::{data, hhmm, Bandeja}, cor::mistura, janelas::{botao, Alvo, Rect, Wm, MAX, TH}, desktop::{self as dk, Entrada}, sys::{self, PollFd}, tela::Tela};

global_asm!(".globl _start", "_start:", "xor ebp,ebp", "mov eax,esp", "and esp,-16", "sub esp,12", "push eax", "call inicio");
#[panic_handler]
fn panico(_: &core::panic::PanicInfo) -> ! { sys::exit(101) }

const PH: usize = 40; // altura da barra de tarefas (igual ao Windows 7)
const LH: i32 = 38; const BH: i32 = 52; const MWL: i32 = 250; const MWR: i32 = 190; // menu Iniciar: altura da linha, barra de baixo, largura das colunas
const MENU_DIR: &[u8] = b"/home/live/.apps\0"; // atalhos .desktop do menu Iniciar
const NM: usize = 12;
const TEMA_ARQ: &[u8] = b"/home/live/.rdesk-tema\0";
const NADA: usize = 99;
// Papeis de parede: lista em app-ajustes. Salvo em PAPEL_ARQ: [indice, estilo] em ASCII (0..); estilo 1 = cor solida.
const PAPEL_ARQ: &[u8] = b"/home/live/.rdesk-papel\0";

// ---------------------------------------------------------------- apps (janelas de cliente)
enum App { Nada, Web(app_web::Web), Ajustes(Ajustes), Calc(Calculadora), Notas(Notas), Term(Terminal), Arq(Arquivos), Foto(Fotos), Inst(Instalador), Gba(JanelaGba), J2me(JanelaJ2me) }
impl App {
    fn r(&self) -> Option<&dyn Aplicativo> { match self { App::Nada => None, App::Web(a) => Some(a), App::Ajustes(a) => Some(a), App::Calc(a) => Some(a), App::Notas(a) => Some(a), App::Term(a) => Some(a), App::Arq(a) => Some(a), App::Foto(a) => Some(a), App::Gba(a) => Some(a), App::J2me(a) => Some(a), App::Inst(a) => Some(a) } }
    fn m(&mut self) -> Option<&mut dyn Aplicativo> { match self { App::Nada => None, App::Web(a) => Some(a), App::Ajustes(a) => Some(a), App::Calc(a) => Some(a), App::Notas(a) => Some(a), App::Term(a) => Some(a), App::Arq(a) => Some(a), App::Foto(a) => Some(a), App::Gba(a) => Some(a), App::J2me(a) => Some(a), App::Inst(a) => Some(a) } }
}
static mut DRENAR: bool = false; // apos rodar o gba: ignora as teclas que o jogo deixou na fila do teclado
static mut APPS: *mut App = core::ptr::null_mut(); // um por slot do Wm; vive em memoria anonima (sao uns 50 KB)
fn apps() -> &'static mut [App; MAX] { unsafe { &mut *(APPS as *mut [App; MAX]) } }

fn u(v: i32) -> usize { v.max(0) as usize }
fn txt(b: &[u8]) -> &str { core::str::from_utf8(b).unwrap_or("?") }
fn rr(x: i32, y: i32, w: i32, h: i32) -> Rect { Rect { x, y, w, h } }
fn marca(s: &mut Option<Rect>, r: Rect) { if r.w > 0 && r.h > 0 { *s = Some(match *s { Some(a) => a.uniao(r), None => r }) } }
fn cheia(t: &Tela) -> Rect { rr(0, 0, t.w as i32, t.h as i32) }
fn inter(a: [usize; 4], b: [usize; 4]) -> [usize; 4] { [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]).max(a[0].max(b[0])), a[3].min(b[3]).max(a[1].max(b[1]))] }

struct Est { ctx: Option<(usize, i32, i32)>, acc: u32, claro: u32, tema: usize, menu: bool, msel: usize, hi: bool, hover: Alvo, tab: Option<usize>, bj: Bandeja, agora: u32, ult_bj: u32, sel: u32, ult: usize, dt: u32, rb: Option<(i32, i32, i32, i32)>, dr: Option<(usize, i32, i32, bool)>, gh: (i32, i32), pap: usize, solido: bool, inst: bool, sub: bool }
fn set_tema(e: &mut Est, n: usize) { e.tema = n % TEMAS.len(); e.acc = TEMAS[e.tema].1; e.claro = mistura(e.acc, 0xffffff, 90) }

// ---------------------------------------------------------------- geometria do painel e dos menus
fn ty(t: &Tela) -> i32 { (t.h - PH) as i32 }
fn r_iniciar(t: &Tela) -> Rect { rr(2, ty(t), 50, PH as i32) }
/// Area de clique do Iniciar igual a do Windows 7: vai ate a borda esquerda e a borda de baixo da tela (o canto extremo tambem abre o menu).
fn iniciar_em(t: &Tela, x: i32, y: i32) -> bool { x < 52 && y >= ty(t) }
fn r_mostrar(t: &Tela) -> Rect { rr(t.w as i32 - 15, ty(t), 15, PH as i32) } // "mostrar area de trabalho"
fn r_relogio(t: &Tela) -> Rect { rr(t.w as i32 - 15 - 88, ty(t), 88, PH as i32) }
fn r_vol(t: &Tela) -> Rect { rr(r_relogio(t).x - 28, ty(t), 28, PH as i32) }
fn r_wifi(t: &Tela) -> Rect { rr(r_vol(t).x - 28, ty(t), 28, PH as i32) }
fn x_lim(t: &Tela) -> i32 { r_wifi(t).x - 6 }
fn r_painel(t: &Tela) -> Rect { rr(0, (t.h - PH) as i32, t.w as i32, PH as i32) }
fn r_tarefa(t: &Tela, k: usize, n: usize) -> Rect { let bw = ((x_lim(t) - 58) / n.max(1) as i32 - 2).clamp(36, 54); rr(58 + (bw + 2) * k as i32, ty(t) + 2, bw, PH as i32 - 4) }
fn tarefas(wm: &Wm, o: &mut [usize; MAX]) -> usize { let mut n = 0; for i in 0..MAX { if wm.w[i].vivo && wm.w[i].ws == wm.atual { o[n] = i; n += 1 } } n }
// ---- icones fixados na barra de tarefas (lista em /home/live/.rdesk-pins: um .desktop do menu por linha) ----
const PINS_ARQ: &[u8] = b"/home/live/.rdesk-pins\0"; const NPIN: usize = 8; const NS: usize = MAX + NPIN;
type Slot = (Option<usize>, Option<usize>); // (indice do fixado, janela aberta)
static mut PINS: [[u8; 48]; NPIN] = [[0; 48]; NPIN]; static mut PINL: [u8; NPIN] = [0; NPIN]; static mut NP: usize = 0;
static mut TBC: Option<(Option<usize>, Option<usize>, i32)> = None; // popup "Fixar/Desafixar" (botao direito no painel)
fn pin_nome(p: usize) -> &'static [u8] { unsafe { let (ps, pl) = (&*core::ptr::addr_of!(PINS), &*core::ptr::addr_of!(PINL)); &ps[p][..pl[p] as usize] } }
fn pin_entrada(p: usize) -> Option<Entrada> { let n = pin_nome(p); menu_ap().iter().find(|e| e.arq() == n).copied() }
fn tipo_n(i: usize) -> usize { match &apps()[i] { App::Web(_) => 10, App::Term(_) => 0, App::Arq(_) => 1, App::Notas(_) => 2, App::Calc(_) => 3, App::Ajustes(_) => 4, App::Foto(_) => 6, App::Inst(_) => 7, App::Gba(_) => 8, App::J2me(_) => 9, _ => 99 } }
fn pin_possivel(ti: usize) -> bool { menu_ap().iter().any(|e| dk::app_de_exec(e.exec()) == Some(ti)) }
fn slots(wm: &Wm, o: &mut [Slot; NS]) -> usize {
    let mut l = [0usize; MAX]; let nw = tarefas(wm, &mut l); let mut usado = [false; MAX]; let mut n = 0;
    for p in 0..unsafe { NP } {
        let ti = pin_entrada(p).and_then(|e| dk::app_de_exec(e.exec())); let mut w = None;
        for k in 0..nw { if !usado[k] && Some(tipo_n(l[k])) == ti { usado[k] = true; w = Some(l[k]); break } }
        o[n] = (Some(p), w); n += 1
    }
    for k in 0..nw { if !usado[k] { o[n] = (None, Some(l[k])); n += 1 } }
    n
}
fn slot_em(t: &Tela, wm: &Wm, x: i32, y: i32) -> Option<Slot> { let mut s = [(None, None); NS]; let n = slots(wm, &mut s); (0..n).find(|&k| r_tarefa(t, k, n).tem(x, y)).map(|k| s[k]) }
fn salvar_pins() {
    let (mut b, mut n) = ([0u8; NPIN * 49 + 1], 0usize);
    for p in 0..unsafe { NP } { let nm = pin_nome(p); b[n..n + nm.len()].copy_from_slice(nm); n += nm.len(); b[n] = b'\n'; n += 1 }
    if n == 0 { b[0] = b'\n'; n = 1 } sys::gravar(PINS_ARQ, &b[..n], 0x241);
}
fn carregar_pins() {
    let mut buf = [0u8; 512]; let l = sys::ler(PINS_ARQ, &mut buf); unsafe { NP = 0 }
    for ln in buf[..l].split(|&c| c == b'\n') {
        let np = unsafe { NP }; if np >= NPIN || ln.is_empty() || ln.len() > 48 || !menu_ap().iter().any(|e| e.arq() == ln) { continue }
        unsafe { (&mut *core::ptr::addr_of_mut!(PINS))[np][..ln.len()].copy_from_slice(ln); (*core::ptr::addr_of_mut!(PINL))[np] = ln.len() as u8; NP = np + 1 }
    }
}
fn fixar(ti: usize) {
    let np = unsafe { NP }; let Some(e) = menu_ap().iter().find(|e| dk::app_de_exec(e.exec()) == Some(ti)) else { return };
    if np >= NPIN || (0..np).any(|p| pin_nome(p) == e.arq()) { return }
    let a = e.arq(); unsafe { (&mut *core::ptr::addr_of_mut!(PINS))[np][..a.len()].copy_from_slice(a); (*core::ptr::addr_of_mut!(PINL))[np] = a.len() as u8; NP = np + 1 } salvar_pins();
}
fn desafixar(p: usize) {
    let np = unsafe { NP }; if p >= np { return }
    unsafe { let (ps, pl) = (&mut *core::ptr::addr_of_mut!(PINS), &mut *core::ptr::addr_of_mut!(PINL)); for k in p..np - 1 { ps[k] = ps[k + 1]; pl[k] = pl[k + 1] } NP = np - 1 } salvar_pins();
}
fn r_tbp(t: &Tela, x: i32) -> Rect { rr(x, ty(t) - PHH - 2, PW, PHH) }
fn tb_popup(t: &mut Tela) {
    let Some((p, _, x)) = (unsafe { TBC }) else { return }; let r = r_tbp(t, x); let (x, y, w, h) = (u(r.x), u(r.y), u(r.w), u(r.h));
    t.degrade_alfa(x, y, w, h, 0x6aa0d8, 0x6aa0d8, 225); t.degrade_alfa(x + 1, y + 1, w - 2, h - 2, 0x2a3544, 0x1c2530, 220);
    t.texto(x + 10, y + 6, if p.is_some() { "Desafixar da barra de tarefas" } else { "Fixar na barra de tarefas" }, 0xffffff);
}
/// Clique esquerdo com o popup aberto: fecha; se foi nele, fixa/desafixa. true = clique consumido.
fn tb_clique(t: &Tela, cx: i32, cy: i32, suj: &mut Option<Rect>) -> bool {
    let Some((p, wi, x)) = (unsafe { TBC }) else { return false }; unsafe { TBC = None } marca(suj, cheia(t));
    if !r_tbp(t, x).tem(cx, cy) { return false }
    match p { Some(p) => desafixar(p), None => if let Some(i) = wi { fixar(tipo_n(i)) } } true
}
fn lancar(e: Entrada, wm: &mut Wm, est: &mut Est, t: &Tela) { match dk::app_de_exec(e.exec()) { Some(7) => entrar_inst(wm, est, t), Some(ti) => { abrir_app(wm, est, ti, None); } None => { let mut o = [0u8; 64]; sys::shell(e.exec(), &mut o); } } }
// ---- area de trabalho: icones (estilo Windows 7, sem Aero). Clique seleciona; duplo clique (<=1 s) abre o app.
// ---- area de trabalho: atalhos .desktop reais em /home/live/Desktop + Lixeira (/home/live/.Trash)
const ICW: i32 = 92; const ICH: i32 = 80; const LIX: usize = 31; // LIX = a Lixeira (sempre no canto inferior direito)
static mut DESK: [Entrada; dk::ND] = [Entrada::VAZIA; dk::ND]; static mut NDESK: usize = 0; static mut LIX_CHEIA: bool = false;
fn desk() -> &'static [Entrada] { unsafe { &*core::ptr::addr_of!(DESK) }.split_at(unsafe { NDESK }).0 }
fn bit(k: usize) -> u32 { 1 << k }
fn linhas(t: &Tela) -> usize { ((ty(t) - 12) / ICH).max(1) as usize }
fn r_ic(t: &Tela, k: usize) -> Rect { if k == LIX { return rr(t.w as i32 - ICW - 8, ty(t) - ICH - 6, ICW, ICH) } let l = linhas(t); rr(12 + ICW * (k / l) as i32, 12 + ICH * (k % l) as i32, ICW, ICH) }
fn ic_em(t: &Tela, x: i32, y: i32) -> Option<usize> { if r_ic(t, LIX).tem(x, y) { Some(LIX) } else { (0..desk().len()).find(|&k| r_ic(t, k).tem(x, y)) } }
/// Le /home/live/Desktop (cria as pastas; sem atalhos padrao, so a Lixeira) e ve se a lixeira tem algo.
fn carregar_desktop() {
    sys::mkdir(b"/home/live\0"); sys::mkdir(dk::PASTA); sys::mkdir(dk::LIXEIRA); sem_instalador();
    let mut m = [0u8; 1];
    let lido = sys::ler(dk::MARCA, &mut m); // marca '1' = patch 76 (sem Fotos); '2' = sem GBA; '3' = completo
    if lido == 0 { sys::gravar(dk::MARCA, b"4", 0x241); } // 1a vez: area de trabalho so com a Lixeira (atalhos vem do Iniciar > botao direito > Enviar para a area de trabalho); marcas 1..3 = homes antigos, mantem o que ja tem
    let mut nomes = [[0u8; 48]; dk::ND]; let mut ln = [0usize; dk::ND]; let mut n = 0;
    sys::listar(dk::PASTA, |nm, dir| if !dir && n < dk::ND && nm.len() <= 48 && dk::termina_desktop(nm) { nomes[n][..nm.len()].copy_from_slice(nm); ln[n] = nm.len(); n += 1 });
    let mut c = 0; let mut buf = [0u8; 512];
    for k in 0..n {
        let mut o = [0u8; 128]; let cam = dk::caminho(dk::PASTA, &nomes[k][..ln[k]], &mut o);
        let l = sys::ler(cam, &mut buf); if let Some(e) = dk::parse(&buf[..l], &nomes[k][..ln[k]]) { unsafe { (*core::ptr::addr_of_mut!(DESK))[c] = e }; c += 1 }
    }
    unsafe { NDESK = c }; lixeira_cheia();
}
fn lixeira_cheia() { let mut c = false; sys::listar(dk::LIXEIRA, |n, _| if n != b"." && n != b".." { c = true }); unsafe { LIX_CHEIA = c } }
/// Move os atalhos selecionados para a lixeira (rename; o arquivo continua la ate esvaziar).
fn jogar_fora(sel: u32) {
    for k in 0..desk().len() { if sel & bit(k) != 0 {
        let (mut a, mut b) = ([0u8; 128], [0u8; 128]); let e = desk()[k];
        let de = dk::caminho(dk::PASTA, e.arq(), &mut a); let para = dk::caminho(dk::LIXEIRA, e.arq(), &mut b);
        sys::apagar(para); sys::renomear(de, para);
    } }
    carregar_desktop();
}
/// Esvazia (`restaurar` = false) ou devolve tudo para a area de trabalho (`restaurar` = true).
fn limpar_lixeira(restaurar: bool) {
    let mut nomes = [[0u8; 48]; 32]; let mut ln = [0usize; 32]; let mut n = 0;
    sys::listar(dk::LIXEIRA, |nm, _| if nm != b"." && nm != b".." && n < 32 && nm.len() <= 48 { nomes[n][..nm.len()].copy_from_slice(nm); ln[n] = nm.len(); n += 1 });
    for k in 0..n { let (mut a, mut b) = ([0u8; 128], [0u8; 128]); let nm = &nomes[k][..ln[k]]; let de = dk::caminho(dk::LIXEIRA, nm, &mut a);
        if restaurar { let para = dk::caminho(dk::PASTA, nm, &mut b); sys::apagar(para); sys::renomear(de, para); } else { sys::apagar(de); } }
    carregar_desktop();
}
/// Roda o atalho k: `rdesk:app` abre o app embutido; outro Exec vai para o shell do kernel.
fn ativar(k: usize, wm: &mut Wm, est: &Est) {
    if k == LIX { abrir_app(wm, est, 5, None); return }
    let e = desk()[k];
    match dk::app_de_exec(e.exec()) { Some(t) => abrir_app(wm, est, t, None), None => { let mut o = [0u8; 64]; sys::shell(e.exec(), &mut o); } }
}
fn icones(t: &mut Tela, est: &Est) {
    for k in (0..desk().len()).chain(core::iter::once(LIX)) {
        let r = r_ic(t, k); let (x, y) = (u(r.x), u(r.y)); let sel = est.sel & bit(k) != 0;
        if sel { t.degrade_alfa(x + 2, y + 2, u(r.w) - 4, u(r.h) - 4, 0xc8e0ff, 0x6fa0e0, 80); let c = 0x8fb8ea; t.rect(x + 2, y + 2, u(r.w) - 4, 1, c); t.rect(x + 2, y + u(r.h) - 3, u(r.w) - 4, 1, c); t.rect(x + 2, y + 2, 1, u(r.h) - 4, c); t.rect(x + u(r.w) - 3, y + 2, 1, u(r.h) - 4, c) }
        let id = if k == LIX { if unsafe { LIX_CHEIA } { ic::LIXEIRA_CHEIA } else { ic::LIXEIRA } } else { desk()[k].icone };
        t.icone(id, 48, x + (u(r.w) - 48) / 2, y + 4);
        let n = if k == LIX { "Lixeira" } else { desk()[k].nome() }; let n = &n[..n.len().min(11)]; let lx = x + (u(r.w) - n.len() * 8) / 2; let ly = y + 55;
        t.texto(lx + 1, ly + 1, n, 0x000000); t.texto(lx, ly, n, 0xffffff);
    }
}
/// Retangulo de selecao translucido (arrasto no fundo) e o icone "fantasma" arrastado.
fn selecao(t: &mut Tela, est: &Est) {
    if let Some((ax, ay, bx, by)) = est.rb { let (x, y, w, h) = dk::entre(ax, ay, bx, by); let (x, y, w, h) = (u(x), u(y), u(w), u(h));
        t.degrade_alfa(x, y, w, h, 0xb8d4f4, 0x5f95d8, 70); let c = 0xd8e8ff; t.rect(x, y, w, 1, c); t.rect(x, y + h - 1, w, 1, c); t.rect(x, y, 1, h, c); t.rect(x + w - 1, y, 1, h, c) }
    if let Some((k, _, _, true)) = est.dr { t.icone(desk()[k].icone, 48, u(est.gh.0 - 24), u(est.gh.1 - 24)) }
}
fn r_fantasma(c: (i32, i32)) -> Rect { rr(c.0 - 26, c.1 - 26, 52, 52) }
/// Icone Oxygen do app da janela `i` (barra de tarefas).
fn tipo_app(i: usize) -> u8 { match &apps()[i] { App::Term(_) => ic::TERMINAL, App::Arq(_) => ic::PASTA, App::Notas(_) => ic::NOTAS, App::Calc(_) => ic::CALC, App::Ajustes(_) => ic::AJUSTES, App::Foto(_) => ic::FOTOS, App::Gba(_) => ic::GBA, App::J2me(_) => ic::J2ME, _ => ic::APP } }
/// Botao da ponta direita: minimiza todas as janelas da area; se ja estao todas minimizadas, traz de volta.
fn mostrar_desktop(wm: &mut Wm) {
    let mut l = [0usize; MAX]; let n = tarefas(wm, &mut l); let alguma = (0..n).any(|k| !wm.w[l[k]].min);
    for k in 0..n { if alguma { if !wm.w[l[k]].min { wm.minimizar(l[k]) } } else { wm.focar(l[k]) } }
}
// ---- fundo de tela a partir de imagem P6 (os wallpapers .ppm de /home/live): cobre a tela, vizinho mais proximo.
// Le o arquivo INTEIRO numa leitura so (antes: ~1 leitura de disco por linha) e guarda o resultado pronto de cada papel (troca repetida = so trocar o ponteiro).
static mut FUNDO: *mut u32 = core::ptr::null_mut(); static mut FUNDO_OK: bool = false;
static mut FCACHE: [*mut u32; PAPEIS.len()] = [core::ptr::null_mut(); PAPEIS.len()]; static mut FCACHE_DIM: (usize, usize) = (0, 0);
/// Cabecalho P6 (aceita comentarios '#'): (largura, altura, deslocamento dos pixels).
fn ppm_cab(d: &[u8]) -> Option<(usize, usize, usize)> {
    if d.len() < 10 || &d[..2] != b"P6" { return None }
    let (mut p, mut v, mut k) = (2usize, [0usize; 3], 0usize);
    while k < 3 {
        while p < d.len() && (d[p].is_ascii_whitespace() || d[p] == b'#') { if d[p] == b'#' { while p < d.len() && d[p] != b'\n' { p += 1 } } else { p += 1 } }
        let ini = p; let mut x = 0usize; while p < d.len() && d[p].is_ascii_digit() { x = x.saturating_mul(10).saturating_add((d[p] - b'0') as usize); p += 1 }
        if p == ini { return None } v[k] = x; k += 1;
    }
    p += 1; // um unico espaco depois do maxval
    if v[2] != 255 || v[0] == 0 || v[1] == 0 || v[0] > 4096 || v[1] > 4096 || d.len() < p + v[0] * v[1] * 3 { return None }
    Some((v[0], v[1], p))
}
/// Cobre `sw`x`sh` com a imagem (recorte central, vizinho mais proximo) em `dst`. Sem divisao por pixel (mapa de colunas).
unsafe fn pintar_fundo(d: &[u8], iw: usize, ih: usize, off: usize, sw: usize, sh: usize, dst: *mut u32) {
    let f = core::cmp::max((sw << 16) / iw, (sh << 16) / ih).max(1);
    let (ow, oh) = (((iw * f) >> 16).saturating_sub(sw) / 2, ((ih * f) >> 16).saturating_sub(sh) / 2);
    let mut mx = [0u16; 4096]; for dx in 0..sw { mx[dx] = ((((dx + ow) << 16) / f).min(iw - 1)) as u16 }
    for dy in 0..sh {
        let sy = (((dy + oh) << 16) / f).min(ih - 1); let lin = &d[off + sy * iw * 3..off + (sy + 1) * iw * 3]; let o = dst.add(dy * sw);
        for dx in 0..sw { let p = mx[dx] as usize * 3; *o.add(dx) = (lin[p] as u32) << 16 | (lin[p + 1] as u32) << 8 | lin[p + 2] as u32 }
    }
}
fn carregar_fundo(t: &Tela, k: usize) {
    unsafe {
        FUNDO_OK = false; let caminho = PAPEIS[k].3; if caminho.is_empty() { return }
        let (sw, sh) = (t.w, t.h); if sw == 0 || sh == 0 || sw > 4096 { return }
        if FCACHE_DIM != (sw, sh) { for i in 0..PAPEIS.len() { if !FCACHE[i].is_null() { sys::munmap(FCACHE[i], FCACHE_DIM.0 * FCACHE_DIM.1 * 4); FCACHE[i] = core::ptr::null_mut() } } FCACHE_DIM = (sw, sh) }
        if !FCACHE[k].is_null() { FUNDO = FCACHE[k]; FUNDO_OK = true; return }
        let Some((m, n, mapa)) = sys::ler_tudo(caminho, 16 << 20) else { return };
        let d = core::slice::from_raw_parts(m as *const u8, n);
        if let Some((iw, ih, off)) = ppm_cab(d) { if let Some(dst) = sys::mmap_anon(sw * sh * 4) { pintar_fundo(d, iw, ih, off, sw, sh, dst); FCACHE[k] = dst; FUNDO = dst; FUNDO_OK = true } }
        sys::munmap(m, mapa);
    }
}
static mut MENU: [Entrada; NM] = [Entrada::VAZIA; NM]; static mut NMENU: usize = 0;
fn menu_n() -> usize { unsafe { NMENU } }
fn menu_ap() -> &'static [Entrada] { unsafe { &*core::ptr::addr_of!(MENU) }.split_at(menu_n()).0 }
/// Itens do Iniciar em ordem: apps (.desktop) | 5 atalhos da direita | Desligar | seta | (se aberto) Reiniciar, Sair do rdesk.
fn nitens(est: &Est) -> usize { menu_n() + 7 + if est.sub { 2 } else { 0 } }
fn r_menu(t: &Tela) -> Rect { let h = 8 + menu_n().max(8) as i32 * LH + BH; rr(0, (t.h - PH) as i32 - h, MWL + MWR, h) }
fn r_item(t: &Tela, k: usize) -> Rect {
    let (m, n) = (r_menu(t), menu_n()); let (x0, py) = (m.x + MWL, m.y + m.h - BH + 12);
    if k < n { rr(m.x + 6, m.y + 6 + LH * k as i32, MWL - 12, LH) }
    else if k < n + 5 { let j = (k - n) as i32; rr(x0 + 8, m.y + 62 + 30 * j + if j >= 3 { 10 } else { 0 }, MWR - 16, 28) }
    else if k == n + 5 { rr(x0 + 12, py, 104, 28) } else if k == n + 6 { rr(x0 + 118, py, 30, 28) }
    else { rr(x0 + 12, py - 64 + 30 * (k - n - 7) as i32, 136, 28) }
}
fn item_em(t: &Tela, est: &Est, x: i32, y: i32) -> Option<usize> { (0..nitens(est)).find(|&k| r_item(t, k).tem(x, y)) }
/// Fora da sessao live (sistema instalado) o atalho "Instalar Ferrix" nao faz sentido: apaga do Iniciar e da area de trabalho (o HOME clonado traz ele).
fn live() -> bool { sys::instalador(2, 0, 0) == 1 }
fn sem_instalador() { if live() { return } for d in [MENU_DIR, dk::PASTA] { let mut o = [0u8; 128]; let p = dk::caminho(d, dk::INSTALADOR.0.as_bytes(), &mut o); sys::apagar(p); } }
fn grava_atalho(nm: &str, c: &str) { let mut o = [0u8; 128]; let p = dk::caminho(MENU_DIR, nm.as_bytes(), &mut o); sys::gravar(p, c.as_bytes(), 0x241); }
/// Le os .desktop de /home/live/.apps (cria os apps embutidos na 1a vez) e ordena por nome.
fn carregar_menu() {
    sys::mkdir(b"/home/live\0"); sys::mkdir(MENU_DIR); sem_instalador();
    let (mut nomes, mut ln, mut n) = ([[0u8; 48]; NM], [0usize; NM], 0usize);
    for volta in 0..3 {
        n = 0; sys::listar(MENU_DIR, |nm, dir| if !dir && n < NM && nm.len() <= 48 && dk::termina_desktop(nm) { nomes[n][..nm.len()].copy_from_slice(nm); ln[n] = nm.len(); n += 1 });
        let tem_gba = (0..n).any(|k| &nomes[k][..ln[k]] == dk::GBA.0.as_bytes());
        let tem_j2me = (0..n).any(|k| &nomes[k][..ln[k]] == dk::J2ME.0.as_bytes());
        let tem_web = (0..n).any(|k| &nomes[k][..ln[k]] == dk::WEB.0.as_bytes());
        if volta == 2 || (n > 0 && tem_gba && tem_j2me && tem_web) { break }
        // Preserva os atalhos existentes em homes de versoes anteriores.
        if n == 0 { for (nm, c) in dk::PADRAO.iter().copied().chain([dk::FOTOS]).chain(if live() { Some(dk::INSTALADOR) } else { None }) { grava_atalho(nm, c) } }
        if !tem_web { grava_atalho(dk::WEB.0, dk::WEB.1); }
        if !tem_gba { grava_atalho(dk::GBA.0, dk::GBA.1); }
        if !tem_j2me { grava_atalho(dk::J2ME.0, dk::J2ME.1); }
    }
    let mut buf = [0u8; 512]; let mut c = 0;
    for k in 0..n {
        let mut o = [0u8; 128]; let cam = dk::caminho(MENU_DIR, &nomes[k][..ln[k]], &mut o);
        let l = sys::ler(cam, &mut buf); if let Some(e) = dk::parse(&buf[..l], &nomes[k][..ln[k]]) { unsafe { (*core::ptr::addr_of_mut!(MENU))[c] = e }; c += 1 }
    }
    let m = unsafe { &mut *core::ptr::addr_of_mut!(MENU) };
    for a in 1..c { let mut b = a; while b > 0 && m[b].nome().as_bytes() < m[b - 1].nome().as_bytes() { m.swap(b, b - 1); b -= 1 } }
    unsafe { NMENU = c }
}
fn r_alvo(wm: &Wm, a: Alvo) -> Rect { match a { Alvo::Min(i) => botao(&wm.w[i].r, 0), Alvo::Max(i) => botao(&wm.w[i].r, 1), Alvo::Fechar(i) => botao(&wm.w[i].r, 2), Alvo::Corpo(i) | Alvo::Titulo(i) | Alvo::Borda(i, _) => wm.w[i].r, Alvo::Nada => Rect::default() } }
fn hov(a: Alvo) -> Alvo { match a { Alvo::Min(_) | Alvo::Max(_) | Alvo::Fechar(_) => a, _ => Alvo::Nada } } // so os botoes de legenda mudam o desenho no hover

// ---------------------------------------------------------------- desenho
fn conteudo(t: &mut Tela, i: usize, r: Rect, est: &Est) {
    let (cx, cy, cw, ch) = (u(r.x) + 2, u(r.y) + u(TH), u(r.w).saturating_sub(4), u(r.h).saturating_sub(u(TH) + 2));
    if cw < 100 || ch < 60 { return }
    if let Some(a) = apps()[i].r() { a.desenhar(t, Area { x: cx, y: cy, w: cw, h: ch }, &Ctx { acc: est.acc, claro: est.claro, fundo: if unsafe { FUNDO_OK } && !PAPEIS[est.pap % PAPEIS.len()].3.is_empty() { unsafe { FUNDO as *const u32 } } else { core::ptr::null() } }) }
}

/// Botao de legenda estilo Windows 7: vidro com brilho na metade de cima, cantos de baixo arredondados nas pontas do grupo, icone branco com sombra.
/// k: 0 minimizar, 1 maximizar/restaurar, 2 fechar (vermelho brilhante).
fn botao_vidro(t: &mut Tela, b: Rect, k: usize, foco: bool, max: bool, hv: bool, acc: u32) {
    let (x, y, w, h) = (u(b.x), u(b.y), u(b.w), u(b.h));
    let (c1, c2, al) = if k == 2 { match (foco, hv) { (_, true) => (0xf8b0a0, 0xe0402c, 235), (true, _) => (0xe8907e, 0xc23a28, 215), _ => (0xb08a84, 0x8a4a44, 150) } }
        else { (mistura(acc, 0xffffff, if hv { 200 } else if foco { 150 } else { 100 }), mistura(acc, 0x10151c, if foco { 90 } else { 150 }), if hv { 215 } else if foco { 175 } else { 130 }) };
    let (il, ir) = (if k == 0 { 2 } else { 0 }, if k == 2 { 2 } else { 0 });
    for row in 0..h - 1 {
        let (li, ri) = (if row + 2 == h { il / 2 } else { 0 }, if row + 2 == h { ir / 2 } else { 0 });
        let c = mistura(c1, c2, row * 256 / h); let c = if row < h / 2 { mistura(c, 0xffffff, 45) } else { c };
        t.degrade_alfa(x + li, y + row, w - li - ri, 1, c, c, al);
    }
    let bd = mistura(acc, 0x05080c, 200); t.rect(x + il, y + h - 1, w - il - ir, 1, bd);
    t.rect(x, y, 1, h - 1, bd); if k == 2 { t.rect(x + w - 1, y, 1, h - 1, bd) }
    let (cx, cy) = (x + w / 2, y + h / 2);
    for pass in 0..2usize {
        let (d, col) = if pass == 0 { (1, mistura(acc, 0, 210)) } else { (0, if foco || k == 2 { 0xffffff } else { 0xd8dee6 }) };
        match k {
            0 => t.rect(cx - 5 + d, cy + 2 + d, 10, 3, col),
            1 if !max => { t.rect(cx - 5 + d, cy - 4 + d, 10, 3, col); t.rect(cx - 5 + d, cy - 1 + d, 1, 5, col); t.rect(cx + 4 + d, cy - 1 + d, 1, 5, col); t.rect(cx - 5 + d, cy + 3 + d, 10, 1, col) }
            1 => { t.rect(cx - 2 + d, cy - 5 + d, 7, 1, col); t.rect(cx + 4 + d, cy - 5 + d, 1, 5, col); t.rect(cx - 5 + d, cy - 2 + d, 7, 2, col); t.rect(cx - 5 + d, cy + d, 1, 4, col); t.rect(cx + 1 + d, cy + d, 1, 4, col); t.rect(cx - 5 + d, cy + 3 + d, 7, 1, col) }
            _ => for s in 0..8 { t.rect(cx - 4 + s + d, cy - 4 + s + d, 2, 2, col); t.rect(cx + 3 - s + d, cy - 4 + s + d, 2, 2, col) },
        }
    }
}
fn janela(t: &mut Tela, i: usize, wm: &Wm, est: &Est) {
    let w = &wm.w[i]; let r = w.r; let foco = wm.foco() == Some(i); let acc = est.acc;
    let (x, y, ww, h) = (u(r.x), u(r.y), u(r.w), u(r.h));
    let salvo = t.clip(); t.recorte(inter(salvo, [x, y, x + ww, y + h])); // nada vaza para fora da janela
    // moldura de vidro (mais leve que a barra: ~55% de opacidade): so as faixas da moldura sao misturadas com o fundo (titulo + 2 px nas laterais/base), nunca a janela inteira
    let (th, ca, al) = (u(TH), if foco { mistura(acc, 0xffffff, 95) } else { 0x8a929e }, if foco { 140 } else { 112 });
    let cb = mistura(acc, 0x10151c, if foco { 110 } else { 170 });
    t.degrade_alfa(x, y, ww, th, ca, cb, al);
    t.degrade_alfa(x, y + th, 2, h - th, cb, cb, al); t.degrade_alfa(x + ww - 2, y + th, 2, h - th, cb, cb, al); t.degrade_alfa(x + 2, y + h - 2, ww - 4, 2, cb, cb, al);
    let bc = mistura(acc, 0xffffff, if foco { 100 } else { 55 }); t.rect(x, y, ww, 1, mistura(acc, 0xffffff, 140)); t.rect(x, y + h - 1, ww, 1, bc); t.rect(x, y + 1, 1, h - 2, bc); t.rect(x + ww - 1, y + 1, 1, h - 2, bc);
    t.texto(x + 8, y + 2, w.titulo(), 0xffffff);
    for k in 0..3 { let al = [Alvo::Min(i), Alvo::Max(i), Alvo::Fechar(i)][k]; botao_vidro(t, botao(&r, k), k, foco, w.max, est.hover == al, acc) }
    t.rect(x + 1, y + u(TH) - 1, ww - 2, 1, mistura(acc, 0xffffff, 60)); t.rect(x + 2, y + u(TH), ww - 4, h - u(TH) - 2, 0x1c2530);
    let c = [x + 2, y + u(TH), x + ww - 2, y + h - 2]; t.recorte(inter(salvo, c));
    conteudo(t, i, r, est);
    t.recorte(salvo);
}

fn painel(t: &mut Tela, wm: &Wm, est: &Est) {
    let (w, h, acc) = (t.w, t.h, est.acc); let y0 = h - PH;
    t.degrade_alfa(0, y0, w, PH, mistura(acc, 0x10151c, 150), mistura(acc, 0x05080c, 200), 170); // meio transparente: mostra o fundo por tras
    t.rect(0, y0, w, 1, mistura(acc, 0xffffff, 70));
    if est.hi || est.menu { // brilho amarelo no hover (mais forte com o menu aberto), preso a barra
        let salvo = t.clip(); t.recorte(inter(salvo, [0, y0, 56, h])); t.brilho(26, y0 + PH / 2, 30, 0xffd24a, if est.menu { 235 } else { 190 }); t.recorte(salvo) }
    t.icone(ic::INICIAR, 32, 10, y0 + 4); // logo radioativo do Ferrix (tools/iniciar-ferrix.png)
    let mut sl = [(None, None); NS]; let n = slots(wm, &mut sl); let foco = wm.foco();
    for k in 0..n { // um botao por janela da area atual: so o icone, como no Windows 7
        let (p, wi) = sl[k]; let b = r_tarefa(t, k, n); let (bx, by, bw, bh) = (u(b.x), u(b.y), u(b.w), u(b.h));
        let (ativo, min) = match wi { Some(i) => (foco == Some(i) && !wm.w[i].min, wm.w[i].min), None => (false, false) };
        if ativo { t.degrade(bx, by, bw, bh, mistura(acc, 0xffffff, 110), mistura(acc, 0, 60)) } else if min { t.rect(bx, by, bw, bh, mistura(acc, 0x05080c, 200)) } // nao focado (e nao minimizado): sem fundo nem borda, so o icone
        if ativo { let c = mistura(acc, 0xffffff, 150); t.rect(bx, by, bw, 1, c); t.rect(bx, by + bh - 1, bw, 1, c); t.rect(bx, by, 1, bh, c); t.rect(bx + bw - 1, by, 1, bh, c) }
        let ico = match wi { Some(i) => tipo_app(i), None => p.and_then(pin_entrada).map_or(ic::APP, |e| e.icone) }; t.icone(ico, 32, bx + bw.saturating_sub(32) / 2, by + bh.saturating_sub(32) / 2);
    }
    // bandeja: Wi-Fi, volume (icones Oxygen) e relogio com data
    let (rw, rv, rc, rm) = (r_wifi(t), r_vol(t), r_relogio(t), r_mostrar(t));
    t.icone(match est.bj.wifi { 2 => ic::WIFI_ON, 1 => ic::WIFI_BUSCA, _ => ic::WIFI_OFF }, 22, u(rw.x) + 3, y0 + 9);
    t.icone(if est.bj.mudo { ic::VOL_MUDO } else { match est.bj.vol { 0..=33 => ic::VOL_BAIXO, 34..=66 => ic::VOL_MEDIO, _ => ic::VOL_ALTO } }, 22, u(rv.x) + 3, y0 + 9);
    let mut hm = [0u8; 5]; hhmm(est.agora, &mut hm); let (d, m, a) = data(est.agora);
    let ds = [b'0' + (d / 10) as u8, b'0' + (d % 10) as u8, b'/', b'0' + (m / 10) as u8, b'0' + (m % 10) as u8, b'/', b'0' + (a / 1000) as u8, b'0' + (a / 100 % 10) as u8, b'0' + (a / 10 % 10) as u8, b'0' + (a % 10) as u8];
    t.texto(u(rc.x) + 24, y0 + 3, txt(&hm), 0xffffff); t.texto(u(rc.x) + 4, y0 + 20, txt(&ds), 0xdde3ea);
    t.degrade_alfa(u(rm.x), y0 + 1, 15, PH - 1, 0xffffff, 0xffffff, 40); t.rect(u(rm.x), y0 + 4, 1, PH - 8, mistura(acc, 0xffffff, 90));
}

fn realce(t: &mut Tela, r: Rect, acc: u32) { let (x, y, w, h) = (u(r.x), u(r.y), u(r.w), u(r.h)); t.degrade_alfa(x, y, w, h, mistura(acc, 0xffffff, 110), mistura(acc, 0, 60), 210); let c = mistura(acc, 0xffffff, 150); t.rect(x, y, w, 1, c); t.rect(x, y + h - 1, w, 1, c); t.rect(x, y, 1, h, c); t.rect(x + w - 1, y, 1, h, c) }
const PW: i32 = 252; const PHH: i32 = 28; // menu de contexto do Iniciar (botao direito num app)
fn r_popup(est: &Est) -> Option<Rect> { est.ctx.map(|(_, x, y)| rr(x, y, PW, PHH)) }
fn popup(t: &mut Tela, est: &Est) {
    let Some(r) = r_popup(est) else { return }; let (x, y, w, h) = (u(r.x), u(r.y), u(r.w), u(r.h));
    t.degrade_alfa(x, y, w, h, est.acc, est.acc, 225); t.degrade_alfa(x + 1, y + 1, w - 2, h - 2, 0x2a3544, 0x1c2530, 220);
    t.texto(x + 10, y + 6, "Enviar para a area de trabalho", 0xffffff);
}
/// Copia o .desktop do app k do menu para a area de trabalho e recarrega os icones.
fn enviar_desktop(k: usize) {
    let e = menu_ap()[k]; let (mut a, mut b, mut buf) = ([0u8; 128], [0u8; 128], [0u8; 512]);
    let src = dk::caminho(MENU_DIR, e.arq(), &mut a); let l = sys::ler(src, &mut buf);
    if l > 0 { let dst = dk::caminho(dk::PASTA, e.arq(), &mut b); sys::gravar(dst, &buf[..l], 0x241); carregar_desktop() }
}
/// Menu Iniciar (layout do Windows 7: apps a esquerda, atalhos e Desligar a direita) no estilo do rdesk.
fn menu(t: &mut Tela, est: &Est) {
    let (m, n, acc) = (r_menu(t), menu_n(), est.acc); let (mx, my, mw, mh) = (u(m.x), u(m.y), u(m.w), u(m.h)); let x0 = mx + u(MWL);
    // vidro como a barra e as janelas: tudo misturado com o que esta por tras (borda ~80%, corpo ~65%)
    for (bx, by, bw, bh) in [(mx, my, mw, 1), (mx, my + mh - 1, mw, 1), (mx, my, 1, mh), (mx + mw - 1, my, 1, mh)] { t.degrade_alfa(bx, by, bw, bh, acc, acc, 200) }
    t.degrade_alfa(mx + 1, my + 1, u(MWL) - 1, mh - 2, 0x2a3544, 0x1c2530, 165);
    t.degrade_alfa(x0, my + 1, u(MWR) - 1, mh - 2, mistura(acc, 0x10151c, 150), mistura(acc, 0x05080c, 200), 170); t.rect(x0, my + 1, 1, mh - 2, mistura(acc, 0xffffff, 60));
    t.texto(x0 + 16, my + 16, "live", 0xffffff); t.texto(x0 + 17, my + 16, "live", 0xffffff); t.rect(x0 + 12, my + 44, u(MWR) - 24, 1, 0x4a5260);
    let rs = r_item(t, n + 3); t.rect(x0 + 12, u(rs.y) - 6, u(MWR) - 24, 1, 0x4a5260);
    if est.sub { let r = r_item(t, n + 7); t.degrade_alfa(u(r.x) - 4, u(r.y) - 4, 144, 66, acc, acc, 200); t.degrade_alfa(u(r.x) - 3, u(r.y) - 3, 142, 64, 0x2a3544, 0x1c2530, 190) }
    for k in 0..nitens(est) {
        let r = r_item(t, k); let (x, y, w, h) = (u(r.x), u(r.y), u(r.w), u(r.h)); let sel = est.msel == k;
        if k < n { if sel { realce(t, r, acc) } let e = menu_ap()[k]; t.icone(e.icone, 32, x + 6, y + (h - 32) / 2); t.texto(x + 48, y + (h - 16) / 2, e.nome(), 0xffffff) }
        else if k < n + 5 {
            if sel { realce(t, r, acc) } let j = k - n; t.texto(x + 8, y + 6, ["Pasta pessoal", "Imagens", "Lixeira", "Ajustes", "Tema:"][j], 0xffffff);
            if j == 4 { t.texto(x + 8 + 8 * 6, y + 6, TEMAS[est.tema].0, mistura(acc, 0xffffff, 170)) }
        } else {
            if sel { realce(t, r, acc) } else { t.degrade_alfa(x, y, w, h, 0x4a5260, 0x2e343e, 150); let c = 0x6a7280; t.rect(x, y, w, 1, c); t.rect(x, y + h - 1, w, 1, c); t.rect(x, y, 1, h, c); t.rect(x + w - 1, y, 1, h, c) }
            let s = if k == n + 5 { "Desligar" } else if k == n + 6 { ">" } else { ["Reiniciar", "Sair do rdesk"][k - n - 7] };
            t.texto(x + (w - s.len() * 8) / 2, y + (h - 16) / 2, s, 0xffffff);
        }
    }
}

fn seletor(t: &mut Tela, wm: &Wm, sel: usize, est: &Est) { // Alt+Tab
    let mut c = [0usize; MAX]; let n = wm.candidatos(&mut c);
    let (bw, bh) = (280usize.min(t.w), 20 * n + 16); let (bx, by) = ((t.w - bw) / 2, (t.h - PH).saturating_sub(bh) / 2);
    t.rect(bx - 1, by - 1, bw + 2, bh + 2, est.acc); t.rect(bx, by, bw, bh, 0x222c3a);
    for k in 0..n { let yy = by + 8 + 20 * k; if k == sel { t.rect(bx + 6, yy, bw - 12, 20, est.acc) } t.texto(bx + 14, yy + 2, wm.w[c[k]].titulo(), 0xffffff) }
}

fn desenhar(t: &mut Tela, wm: &Wm, est: &Est) {
    let (w, h) = (t.w, t.h);
    let pp = PAPEIS[est.pap % PAPEIS.len()]; let (pa, pb) = (pp.1, pp.2);
    if unsafe { FUNDO_OK } && !pp.3.is_empty() { t.blit(0, 0, w, h, unsafe { FUNDO }) } else if est.solido { t.rect(0, 0, w, h, mistura(pa, pb, 100)) } else { t.degrade(0, 0, w, h, pa, pb) }
    if !est.inst { icones(t, est); selecao(t, est) } // modo instalador: so o wallpaper + a janela
    for &i in wm.ordem() { if wm.visivel(i) { janela(t, i, wm, est) } }
    if !est.inst { painel(t, wm, est) } tb_popup(t);
    if est.menu && !est.inst { menu(t, est); popup(t, est) }
    if let Some(s) = est.tab { seletor(t, wm, s, est) }
}

/// Redesenha so `d` (no back buffer, com recorte), copia so `d` para o fb e refaz o cursor (apagando o antigo em ox,oy).
fn refazer(t: &mut Tela, wm: &Wm, est: &Est, d: Rect, (ox, oy): (usize, usize), (mx, my): (usize, usize)) {
    let c = [u(d.x), u(d.y), u(d.x + d.w), u(d.y + d.h)]; t.recorte(c); desenhar(t, wm, est);
    let c = t.clip(); t.recorte([0, 0, t.w, t.h]); t.mostrar(c[0], c[1], c[2].saturating_sub(c[0]), c[3].saturating_sub(c[1]));
    t.apagar_cursor(ox, oy); t.cursor(mx, my);
}

// ---------------------------------------------------------------- entrada
/// Todos os eventos de `fd`: `f(tipo, codigo, valor)` (struct input_event i386: sec, usec, tipo u16, codigo u16, valor i32).
fn eventos(fd: i32, mut f: impl FnMut(u16, u16, i32)) {
    if fd < 0 { return }
    let mut b = [0u8; 16 * 16];
    let n = sys::read(fd as u32, &mut b);
    let mut o = 0;
    while n > 0 && o + 16 <= n as usize {
        f(u16::from_le_bytes([b[o + 8], b[o + 9]]), u16::from_le_bytes([b[o + 10], b[o + 11]]), i32::from_le_bytes([b[o + 12], b[o + 13], b[o + 14], b[o + 15]]));
        o += 16;
    }
}

// ---------------------------------------------------------------- apps: abrir, teclas, cliques
/// 0 Terminal, 1 Arquivos, 2 Notas, 3 Calculadora, 4 Ajustes.
fn novo_app(tipo: usize, arquivo: Option<&[u8]>, est: &Est) -> App {
    match tipo {
        10 => App::Web(app_web::Web::novo()),
        0 => App::Term(Terminal::novo()),
        1 => App::Arq(Arquivos::novo()),
        2 => App::Notas(Notas::abrir(arquivo.unwrap_or(NOTAS_ARQ))),
        3 => App::Calc(Calculadora::nova()),
        5 => App::Arq(Arquivos::em("/home/live/.Trash")),
        6 => match arquivo { Some(c) => App::Foto(Fotos::abrir(c)), None => App::Foto(Fotos::novo()) },
        7 => App::Inst(Instalador::novo()),
        8 => App::Gba(JanelaGba::novo()),
        9 => { let mut j = JanelaJ2me::novo(); if let Some(c) = arquivo { j.abrir(c) } App::J2me(j) }
        _ => App::Ajustes(Ajustes::novo(est.pap, est.solido, est.tema)),
    }
}
fn abrir_app(wm: &mut Wm, est: &Est, tipo: usize, arquivo: Option<&[u8]>) { abrir_app_i(wm, est, tipo, arquivo); }
fn abrir_app_i(wm: &mut Wm, est: &Est, tipo: usize, arquivo: Option<&[u8]>) -> Option<usize> {
    let app = novo_app(tipo, arquivo, est);
    let ap = app.r()?;
    let (tit, (w, h)) = (ap.titulo(), ap.tamanho());
    let n = (wm.ordem().len() % 8) as i32; let a = wm.area; let (w, h) = (w.min(a.w), h.min(a.h));
    let r = rr((40 + 28 * n).min(a.w - w).max(0), (30 + 24 * n).min(a.h - h).max(0), w, h);
    let i = wm.abrir(tit, r)?;
    apps()[i] = app; Some(i)
}
/// `.jar`: roda dentro de uma janela J2ME (reaproveita a ja aberta); o processo `j2me -w` desenha em /tmp/j2me.fb e le as teclas de /tmp/j2me.keys.
#[allow(dead_code)] // .jar agora roda em tela cheia como o GBA (a janela copiava o quadro por arquivo em /tmp: lento no HP 2133)
fn abrir_jar(wm: &mut Wm, est: &Est, p: &[u8; 128]) {
    let n = p.iter().position(|&c| c == 0).unwrap_or(127) + 1;
    match (0..MAX).find(|&j| wm.w[j].vivo && matches!(&apps()[j], App::J2me(_))) {
        Some(j) => { if let App::J2me(a) = &mut apps()[j] { a.abrir(&p[..n]) } wm.focar(j) }
        None => { abrir_app(wm, est, 9, Some(&p[..n])); }
    }
}
fn fechar(wm: &mut Wm, i: usize) { wm.fechar(i); apps()[i] = App::Nada }
fn gravar_papel(est: &Est) { sys::gravar(PAPEL_ARQ, &[b'0' + est.pap as u8, b'0' + est.solido as u8], 0x241); }
/// Aplica o que o app pediu ao desktop (abrir outro app, trocar o fundo) e marca a regiao a redesenhar.
/// Modo instalador: some tudo (icones, painel, menu, outras janelas) e deixa so o wallpaper com a janela do instalador no centro.
fn entrar_inst(wm: &mut Wm, est: &mut Est, t: &Tela) {
    for i in 0..MAX { if wm.w[i].vivo { fechar(wm, i) } }
    est.inst = true; est.menu = false; est.sel = 0; wm.area = rr(0, 0, t.w as i32, t.h as i32);
    if let Some(i) = abrir_app_i(wm, est, 7, None) { let r = wm.w[i].r; wm.w[i].r = rr((t.w as i32 - r.w) / 2, (t.h as i32 - r.h) / 2, r.w, r.h) }
}
fn sair_inst(wm: &mut Wm, est: &mut Est, t: &Tela, i: usize, suj: &mut Option<Rect>) {
    if apps()[i].r().map_or(false, |a| a.ativo()) { return } // nao fecha no meio da copia
    fechar(wm, i); est.inst = false; wm.area = rr(0, 0, t.w as i32, (t.h - PH) as i32); marca(suj, cheia(t))
}
fn aplicar(ef: Efeito, wm: &mut Wm, est: &mut Est, t: &Tela, i: usize, suj: &mut Option<Rect>) {
    match ef {
        Efeito::Nada => {}
        Efeito::Mudou => marca(suj, wm.w[i].r),
        Efeito::AbrirNotas(p) => { let n = p.iter().position(|&c| c == 0).unwrap_or(127) + 1; abrir_app(wm, est, 2, Some(&p[..n])); marca(suj, cheia(t)) }
        Efeito::AbrirFoto(p) => { let n = p.iter().position(|&c| c == 0).unwrap_or(127) + 1;
            let vazio = (0..MAX).find(|&j| wm.w[j].vivo && matches!(&apps()[j], App::Foto(f) if f.esta_vazio())); // Fotos aberto sem imagem: carrega nele
            if let Some(j) = vazio { apps()[j] = novo_app(6, Some(&p[..n]), est); wm.focar(j) } else { abrir_app(wm, est, 6, Some(&p[..n])); } marca(suj, cheia(t)) }
        Efeito::AbrirRom(p) => { // roda `gba CAMINHO` (.gba) ou `j2me CAMINHO` (.jar) em tela cheia (o shell espera ate sair); depois redesenha tudo e descarta as teclas do jogo
            let n = p.iter().position(|&c| c == 0).unwrap_or(127).min(122); let jar = n > 4 && p[n - 4..n].eq_ignore_ascii_case(b".jar");
            let pre: &[u8] = if jar { b"j2me " } else { b"gba " }; let k = pre.len(); let mut l = [0u8; 136]; l[..k].copy_from_slice(pre); l[k] = b'"'; l[k + 1..k + 1 + n].copy_from_slice(&p[..n]); l[k + 1 + n] = b'"'; // entre aspas: nomes com espacos (o shell separa por espacos)
            let mut o = [0u8; 64]; unsafe { DRENAR = true } sys::shell(&l[..k + n + 2], &mut o); marca(suj, cheia(t)) }
        Efeito::AbrirCom(a, p) => match a { // "Abrir com" do Arquivos: 0 Notas, 1 Fotos, 2 GBA, 3 J2ME (emuladores rodam em tela cheia como no AbrirRom)
            0 => aplicar(Efeito::AbrirNotas(p), wm, est, t, i, suj),
            1 => aplicar(Efeito::AbrirFoto(p), wm, est, t, i, suj),
            _ => { let n = p.iter().position(|&c| c == 0).unwrap_or(127).min(122);
                let pre: &[u8] = if a == 2 { b"gba " } else { b"j2me " }; let k = pre.len(); let mut l = [0u8; 136]; l[..k].copy_from_slice(pre); l[k] = b'"'; l[k + 1..k + 1 + n].copy_from_slice(&p[..n]); l[k + 1 + n] = b'"'; // entre aspas: nomes com espacos (o shell separa por espacos)
                let mut o = [0u8; 64]; unsafe { DRENAR = true } sys::shell(&l[..k + n + 2], &mut o); marca(suj, cheia(t)) } },
        Efeito::AbrirArquivos => { abrir_app(wm, est, 1, None); marca(suj, cheia(t)) }
        Efeito::Papel(k) => { est.pap = k; carregar_fundo(t, k); gravar_papel(est); marca(suj, cheia(t)) }
        Efeito::Solido(v) => { est.solido = v; gravar_papel(est); marca(suj, cheia(t)) }
        Efeito::Tema(n) => { set_tema(est, n); sys::gravar(TEMA_ARQ, &[b'0' + est.tema as u8], 0x241); est.pap = TEMAS[est.tema].2; carregar_fundo(t, est.pap); gravar_papel(est); marca(suj, cheia(t)) } // tema = cor do sistema + papel de parede
        Efeito::Cor(n) => { set_tema(est, n); sys::gravar(TEMA_ARQ, &[b'0' + est.tema as u8], 0x241); marca(suj, cheia(t)) }
        Efeito::Resolucao(w, h) => { if let Some(fb) = sys::Fb::abrir() { if fb.trocar(w, h) { sys::reexec(b"/bin/rdesk\0") } } } // novo modo: o rdesk se recarrega para remapear a tela (janelas abertas se perdem; papel e estilo ficam gravados)
        Efeito::Reiniciar => sys::reboot(0x0123_4567),
        Efeito::Sair => sair_inst(wm, est, t, i, suj),
    }
}
fn evento_app(i: usize, f: impl FnOnce(&mut dyn Aplicativo) -> Efeito) -> Efeito { match apps()[i].m() { Some(a) => f(a), None => Efeito::Nada } }

fn bandeja(bj: &mut Bandeja) -> bool {
    let ant = *bj; let mut b = [0u8; 512];
    let n = sys::ler(b"/proc/wifi\0", &mut b); bj.ler_wifi(&b[..n]);
    let n = sys::ler(b"/proc/volume\0", &mut b); bj.ler_vol(&b[..n]); *bj != ant
}

fn acao(k: usize, wm: &mut Wm, est: &mut Est, t: &Tela, suj: &mut Option<Rect>) {
    let (n, ant) = (menu_n(), est.sub); est.sub = false;
    if k < n {
        let e = menu_ap()[k];
        match dk::app_de_exec(e.exec()) { Some(7) => entrar_inst(wm, est, t), Some(ti) => { abrir_app(wm, est, ti, None); } None => { let mut o = [0u8; 64]; sys::shell(e.exec(), &mut o); } }
    } else { match k - n {
        0 => { abrir_app(wm, est, 1, None); }
        1 => { abrir_app(wm, est, 6, None); }
        2 => { abrir_app(wm, est, 5, None); }
        3 => { abrir_app(wm, est, 4, None); }
        4 => { let q = est.tema + 1; set_tema(est, q); sys::gravar(TEMA_ARQ, &[b'0' + est.tema as u8], 0x241); }
        5 => sys::reboot(0x4321_FEDC),
        6 => { est.sub = !ant; est.menu = true } // seta: abre/fecha Reiniciar e Sair
        7 => sys::reboot(0x0123_4567),
        8 => sys::exit(0),
        _ => {}
    } }
    marca(suj, cheia(t));
}

/// argv[0] termina em "instalador" (binario do pkg instalador, patch 6).
unsafe fn nome_instalador(a: *const u8) -> bool { if a.is_null() { return false } let mut n = 0; while *a.add(n) != 0 { n += 1 } n >= 10 && core::slice::from_raw_parts(a.add(n - 10), 10) == b"instalador" }

static mut SOM_PID: i32 = 0; // processo filho `rdesk -s` tocando o som de inicializacao (0 = nenhum)
/// `rdesk -s`: toca o som de abertura (/home/live/abertura.raw: PCM s16le estereo 48 kHz, semeado por tools/semente) em /dev/dsp e sai. Roda como processo proprio para nao travar a GUI; sem arquivo ou sem /dev/dsp sai calado.
fn som_inicio() {
    let f = sys::open(b"/home/live/abertura.raw\0", 0); if f < 0 { return }
    let fd = sys::open(b"/dev/dsp\0", 1); if fd < 0 { sys::close(f as u32); return }
    let mut buf = [0u8; 4096];
    loop {
        let n = sys::read(f as u32, &mut buf); if n <= 0 { break }
        let (mut o, len) = (0usize, (n as usize) & !3);
        if len == 0 { break }
        while o < len { let r = sys::write_n(fd as u32, &buf[o..len]); if r < 0 { sys::close(f as u32); sys::close(fd as u32); return } if r > 0 { o += r as usize } if o < len { sys::dormir_ms(10) } }
    }
    sys::close(f as u32); sys::dormir_ms(1000); sys::close(fd as u32); // close pausa o DMA: espera o anel esvaziar
}
#[no_mangle]
unsafe extern "C" fn inicio(sp: *const usize) -> ! {
    if *sp >= 2 && { let a = *sp.add(2) as *const u8; !a.is_null() && *a == b'-' && *a.add(1) == b's' } { som_inicio(); sys::exit(0) }
    let inst_arg = (*sp >= 2 && { let a = *sp.add(2) as *const u8; !a.is_null() && *a == b'-' && *a.add(1) == b'i' }) || nome_instalador(*sp.add(1) as *const u8); // rdesk -i, ou o binario `instalador` (pkg separado): abre direto no modo instalador
    let Some(mut t) = Tela::abrir() else { sys::exit(2) };
    let Some(mem) = sys::mmap_anon(core::mem::size_of::<[App; MAX]>()) else { sys::exit(3) };
    let ap = mem as *mut App; for k in 0..MAX { ap.add(k).write(App::Nada) } APPS = ap;
    let (ke, me) = (sys::open(b"/dev/input/event0\0", 0), sys::open(b"/dev/input/event1\0", 0));
    let mut p = [PollFd { fd: ke, ev: 1, rev: 0 }, PollFd { fd: me, ev: 1, rev: 0 }];
    let mut wm = Wm::novo(Rect { x: 0, y: 0, w: t.w as i32, h: (t.h - PH) as i32 });
    let mut est = Est { ctx: None, acc: 0, claro: 0, tema: 0, menu: false, msel: NADA, hi: false, hover: Alvo::Nada, tab: None, bj: Bandeja::nova(), agora: sys::time(), ult_bj: 0, sel: 0, ult: NADA, dt: 0, rb: None, dr: None, gh: (0, 0), pap: 0, solido: false, inst: false, sub: false };
    let mut tb = [0u8; 1]; set_tema(&mut est, if sys::ler(TEMA_ARQ, &mut tb) == 1 && tb[0] >= b'0' { (tb[0] - b'0') as usize } else { 4 });
    let mut pb = [0u8; 2]; if sys::ler(PAPEL_ARQ, &mut pb) == 2 && pb[0] >= b'0' { est.pap = (pb[0] - b'0') as usize % PAPEIS.len(); est.solido = pb[1] == b'1' }
    carregar_fundo(&t, est.pap); carregar_desktop(); carregar_menu(); carregar_pins();
    bandeja(&mut est.bj); est.ult_bj = est.agora;
    // som de inicializacao: 1x por boot (marca em /tmp evita repetir quando o rdesk se recarrega por troca de resolucao)
    if !inst_arg && sys::tamanho(b"/tmp/startup.ok\0") == 0 { sys::gravar(b"/tmp/startup.ok\0", b"1", 0x241); SOM_PID = sys::spawn(&[b"/bin/rdesk\0", b"-s\0"]) }
    if inst_arg { entrar_inst(&mut wm, &mut est, &t) }
    let (mut mx, mut my) = (t.w / 2, t.h * 3 / 4);
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    let mut suj = Some(cheia(&t));
    loop {
        let (ox, oy) = (mx, my);
        let rapido = (0..MAX).any(|i| wm.w[i].vivo && apps()[i].r().map_or(false, |a| a.ativo()));
        sys::poll(&mut p, if rapido { 5 } else { 250 });
        for i in 0..MAX { if wm.w[i].vivo { let ef = evento_app(i, |a| a.tick()); aplicar(ef, &mut wm, &mut est, &t, i, &mut suj) } } // tick dos apps (instalador)
        // relogio e bandeja
        if SOM_PID > 0 && sys::terminou(SOM_PID).is_some() { SOM_PID = 0 } // colhe o filho do som
        let ag = sys::time();
        if ag / 60 != est.agora / 60 { marca(&mut suj, r_relogio(&t)) }
        est.agora = ag;
        if ag >= est.ult_bj + 2 { est.ult_bj = ag; if bandeja(&mut est.bj) { marca(&mut suj, r_painel(&t)) } }
        // teclado
        if p[0].rev & 1 != 0 {
            let (mut ev, mut ne) = ([(0u16, 0i32); 16], 0usize);
            eventos(ke, |ty, cd, v| if ty == 1 && ne < 16 { ev[ne] = (cd, v); ne += 1 });
            if unsafe { DRENAR } { unsafe { DRENAR = false } ne = 0 }
            for &(cd, v) in &ev[..ne] {
                match cd {
                    29 | 97 => { ctrl = v != 0; continue }
                    42 | 54 => { shift = v != 0; continue }
                    56 | 100 => {
                        alt = v != 0;
                        if v == 0 { if let Some(s) = est.tab.take() { // soltou o Alt: confirma o Alt+Tab
                            let mut c = [0usize; MAX]; let n = wm.candidatos(&mut c); if s < n { wm.focar(c[s]) } marca(&mut suj, cheia(&t));
                        } }
                        continue
                    }
                    _ => {}
                }
                if v == 0 { if let Some(f) = wm.foco() { evento_app(f, |a| { a.tecla_solta(cd); Efeito::Nada }); } continue }
                let nova = v == 1; // v == 2 e repeticao (so vale para digitar)
                if cd == 14 && ctrl && alt { sys::exit(0) } // Ctrl+Alt+Backspace
                if est.inst { if nova { if let Some(f) = wm.foco() { let ef = evento_app(f, |a| a.tecla(cd, shift, ctrl)); aplicar(ef, &mut wm, &mut est, &t, f, &mut suj) } } continue } // modo instalador: sem atalhos do desktop
                if nova && (cd == 125 || cd == 126 || (cd == 59 && alt)) { est.menu = !est.menu; est.msel = 0; est.sub = false; marca(&mut suj, r_menu(&t)); marca(&mut suj, r_iniciar(&t)); continue }
                if est.menu {
                    if !nova { continue }
                    let n = nitens(&est);
                    match cd {
                        1 => { est.menu = false; marca(&mut suj, r_menu(&t)); marca(&mut suj, r_iniciar(&t)) }
                        103 => { est.msel = if est.msel >= n { n - 1 } else { (est.msel + n - 1) % n }; marca(&mut suj, r_menu(&t)) }
                        108 => { est.msel = if est.msel >= n { 0 } else { (est.msel + 1) % n }; marca(&mut suj, r_menu(&t)) }
                        28 => { let k = est.msel; est.menu = false; if k < n { acao(k, &mut wm, &mut est, &t, &mut suj) } marca(&mut suj, cheia(&t)) }
                        _ => {}
                    }
                    continue
                }
                if ctrl && alt {
                    if nova { match cd {
                        2..=5 => { wm.ir_para((cd - 2) as u8); marca(&mut suj, cheia(&t)) }
                        48 => { abrir_app(&mut wm, &est, 10, None); marca(&mut suj, cheia(&t)) }
                        20 => { abrir_app(&mut wm, &est, 0, None); marca(&mut suj, cheia(&t)) }
                        33 => { abrir_app(&mut wm, &est, 1, None); marca(&mut suj, cheia(&t)) }
                        49 => { abrir_app(&mut wm, &est, 2, None); marca(&mut suj, cheia(&t)) }
                        46 => { abrir_app(&mut wm, &est, 3, None); marca(&mut suj, cheia(&t)) }
                        25 => { abrir_app(&mut wm, &est, 6, None); marca(&mut suj, cheia(&t)) }
                        30 => { abrir_app(&mut wm, &est, 4, None); marca(&mut suj, cheia(&t)) }
                        _ => {}
                    } }
                    continue
                }
                if alt {
                    if !nova { continue }
                    match cd {
                        15 => { // Alt+Tab (com Shift volta)
                            let mut c = [0usize; MAX]; let n = wm.candidatos(&mut c);
                            if n >= 2 {
                                let pos = est.tab.unwrap_or_else(|| wm.foco().and_then(|f| c[..n].iter().position(|&i| i == f)).unwrap_or(0));
                                est.tab = Some(if shift { (pos + n - 1) % n } else { (pos + 1) % n }); marca(&mut suj, cheia(&t));
                            }
                        }
                        62 => { if let Some(f) = wm.foco() { fechar(&mut wm, f); marca(&mut suj, cheia(&t)) } } // Alt+F4
                        2..=5 if shift => { if let Some(f) = wm.foco() { wm.mandar_para(f, (cd - 2) as u8); marca(&mut suj, cheia(&t)) } } // Alt+Shift+1..4
                        _ => {}
                    }
                    continue
                }
                if nova && est.sel != 0 && (cd == 111 || cd == 19) { // Delete: joga na lixeira / esvazia; R na lixeira: restaura tudo
                    if est.sel & bit(LIX) != 0 { limpar_lixeira(cd == 19) } else if cd == 111 { jogar_fora(est.sel) }
                    est.sel = 0; marca(&mut suj, cheia(&t)); continue
                }
                if cd == 1 && !wm.foco().map_or(false, |f| matches!(apps()[f], App::Arq(_))) { continue } // Esc nao sai do rdesk; so o Arquivos o recebe (cancela renomear/menu)
                if let Some(f) = wm.foco() { let ef = evento_app(f, |a| a.tecla(cd, shift, ctrl)); aplicar(ef, &mut wm, &mut est, &t, f, &mut suj) }
            }
        }
        // mouse
        if p[1].rev & 1 != 0 {
            let (mut dx, mut dy, mut ax, mut ay, mut press, mut solta, mut roda, mut dpress) = (0i32, 0i32, -1i32, -1i32, false, false, 0i32, false);
            eventos(me, |ty, cd, v| match (ty, cd) {
                (2, 0) => dx += v, (2, 1) => dy += v, (2, 8) => roda += v,
                (3, 0) => ax = v, (3, 1) => ay = v, // mouse absoluto (QEMU): 0..65535
                (1, 0x110) => if v == 1 { press = true } else if v == 0 { solta = true },
                (1, 0x111) => if v == 1 { dpress = true },
                _ => {}
            });
            if ax >= 0 { mx = (ax as usize * (t.w - 1) / 65535).min(t.w - 1) }
            if ay >= 0 { my = (ay as usize * (t.h - 1) / 65535).min(t.h - 1) }
            mx = (mx as i32 + dx).clamp(0, t.w as i32 - 1) as usize;
            my = (my as i32 + dy).clamp(0, t.h as i32 - 1) as usize;
            let (cx, cy) = (mx as i32, my as i32);
            let area_y = (t.h - PH) as i32;
            // arrasto em andamento: so o retangulo velho + novo da janela
            let (arr, antes) = (wm.arrastado(), wm.arrastado().map(|i| wm.w[i].r));
            if wm.mover(cx, cy) { if let (Some(i), Some(a)) = (arr, antes) { marca(&mut suj, a); marca(&mut suj, wm.w[i].r) } }
            let tbh = press && tb_clique(&t, cx, cy, &mut suj);
            if press && !tbh {
                if est.inst {
                    match wm.alvo(cx, cy) {
                        Alvo::Fechar(i) => sair_inst(&mut wm, &mut est, &t, i, &mut suj),
                        Alvo::Min(_) | Alvo::Max(_) | Alvo::Borda(..) | Alvo::Nada => {}
                        _ => if let Alvo::Corpo(i) = wm.apertar(cx, cy) {
                            let r = wm.w[i].r; let (cw, ch) = (r.w - 4, r.h - TH - 2);
                            let ef = evento_app(i, |a| a.clique(cx - r.x - 2, cy - r.y - TH, cw, ch)); aplicar(ef, &mut wm, &mut est, &t, i, &mut suj); marca(&mut suj, cheia(&t))
                        },
                    }
                } else if est.menu && est.ctx.is_some() { // popup aberto: clicar nele envia; clicar fora so fecha o popup
                    let k = est.ctx.map_or(0, |c| c.0); let dentro = r_popup(&est).map_or(false, |r| r.tem(cx, cy)); est.ctx = None;
                    if dentro { est.menu = false; enviar_desktop(k) } marca(&mut suj, cheia(&t))
                } else if est.menu {
                    let k = item_em(&t, &est, cx, cy); est.menu = false; marca(&mut suj, r_menu(&t)); marca(&mut suj, r_iniciar(&t));
                    if let Some(k) = k { acao(k, &mut wm, &mut est, &t, &mut suj) }
                } else if iniciar_em(&t, cx, cy) { est.menu = true; est.ctx = None; est.msel = NADA; est.sub = false; marca(&mut suj, r_menu(&t)); marca(&mut suj, r_iniciar(&t)) }
                else if let Some((p, wi)) = slot_em(&t, &wm, cx, cy) { // lista do painel: foca; clicar na que ja tem foco minimiza; fixado fechado: abre
                    match wi { Some(i) => { if wm.foco() == Some(i) { wm.minimizar(i) } else { wm.focar(i) } } None => { if let Some(e) = p.and_then(pin_entrada) { lancar(e, &mut wm, &mut est, &t) } } } marca(&mut suj, cheia(&t))
                }
                else if r_mostrar(&t).tem(cx, cy) { mostrar_desktop(&mut wm); marca(&mut suj, cheia(&t)) }
                else if r_vol(&t).tem(cx, cy) { sys::gravar(b"/proc/volume\0", b"toggle\n", 1); if bandeja(&mut est.bj) { marca(&mut suj, r_painel(&t)) } }
                else if cy < area_y {
                    let al = wm.apertar(cx, cy);
                    if al != Alvo::Nada && est.sel != 0 { est.sel = 0; marca(&mut suj, cheia(&t)) }
                    match al {
                        Alvo::Nada => {
                            let ag = sys::time(); let k = ic_em(&t, cx, cy);
                            match k {
                                Some(k) if k == est.ult && ag.wrapping_sub(est.dt) <= 1 => { est.dt = 0; ativar(k, &mut wm, &est); marca(&mut suj, cheia(&t)) }
                                Some(k) => { if est.sel & bit(k) == 0 { est.sel = bit(k); marca(&mut suj, cheia(&t)) } est.ult = k; est.dt = ag; if k != LIX { est.dr = Some((k, cx, cy, false)); est.gh = (cx, cy) } }
                                None => { if est.sel != 0 { est.sel = 0; marca(&mut suj, cheia(&t)) } est.rb = Some((cx, cy, cx, cy)); est.ult = NADA }
                            }
                        }
                        Alvo::Fechar(i) => { apps()[i] = App::Nada; marca(&mut suj, cheia(&t)) }
                        Alvo::Corpo(i) => {
                            let r = wm.w[i].r; let (cw, ch) = (r.w - 4, r.h - TH - 2);
                            let ef = evento_app(i, |a| a.clique_mod(cx - r.x - 2, cy - r.y - TH, cw, ch, shift, ctrl)); aplicar(ef, &mut wm, &mut est, &t, i, &mut suj);
                            marca(&mut suj, cheia(&t))
                        }
                        _ => marca(&mut suj, cheia(&t)),
                    }
                }
            }
            if (mx, my) != (ox, oy) {
                if let Some((ax, ay, bx, by)) = est.rb { // retangulo de selecao: so a area velha + nova, e os icones que mudaram
                    let (v, n) = (dk::entre(ax, ay, bx, by), dk::entre(ax, ay, cx, cy)); est.rb = Some((ax, ay, cx, cy));
                    marca(&mut suj, rr(v.0, v.1, v.2, v.3)); marca(&mut suj, rr(n.0, n.1, n.2, n.3));
                    let mut m = 0u32; for k in (0..desk().len()).chain(core::iter::once(LIX)) { let r = r_ic(&t, k); if dk::cruza(n, (r.x, r.y, r.w, r.h)) { m |= bit(k) } }
                    if m != est.sel { for k in (0..desk().len()).chain(core::iter::once(LIX)) { if (m ^ est.sel) & bit(k) != 0 { marca(&mut suj, r_ic(&t, k)) } } est.sel = m }
                }
                if let Some((k, x0, y0, at)) = est.dr { let at = at || (cx - x0).abs() + (cy - y0).abs() > 6;
                    if at { marca(&mut suj, r_fantasma(est.gh)); est.gh = (cx, cy); marca(&mut suj, r_fantasma(est.gh)); marca(&mut suj, r_ic(&t, LIX)) } est.dr = Some((k, x0, y0, at)) }
            }
            if solta {
                wm.soltar();
                if est.rb.take().is_some() { marca(&mut suj, cheia(&t)) }
                if let Some((_, _, _, true)) = est.dr.take() { // soltou um icone arrastado: se foi sobre a Lixeira, joga fora
                    if r_ic(&t, LIX).tem(cx, cy) { jogar_fora(est.sel & !bit(LIX)); est.sel = 0 } marca(&mut suj, cheia(&t))
                }
            }
            if dpress { // botao direito: num app do menu Iniciar abre "Enviar para a area de trabalho"; em qualquer outro lugar fecha o popup
                unsafe { TBC = None } if !est.menu { if let Some((p, wi)) = slot_em(&t, &wm, cx, cy) { if p.is_some() || wi.map_or(false, |i| pin_possivel(tipo_n(i))) { unsafe { TBC = Some((p, wi, cx.min(t.w as i32 - PW))) } marca(&mut suj, cheia(&t)) } } }
                if est.menu { match item_em(&t, &est, cx, cy) { Some(k) if k < menu_n() => { est.ctx = Some((k, cx.min(t.w as i32 - PW), cy.min((t.h - PH) as i32 - PHH))) } _ => est.ctx = None } marca(&mut suj, cheia(&t)) }
                if !est.menu { if let Alvo::Corpo(i) = wm.alvo(cx, cy) { // botao direito no corpo de um app: menu de contexto do app (Arquivos > Abrir com)
                    wm.focar(i); let r = wm.w[i].r; let (cw, ch) = (r.w - 4, r.h - TH - 2);
                    let ef = evento_app(i, |a| a.clique_direito(cx - r.x - 2, cy - r.y - TH, cw, ch)); aplicar(ef, &mut wm, &mut est, &t, i, &mut suj); marca(&mut suj, cheia(&t)) } }
            }
            if roda != 0 {
                if r_vol(&t).tem(cx, cy) { sys::gravar(b"/proc/volume\0", if roda > 0 { b"up\n" } else { b"down\n" }, 1); if bandeja(&mut est.bj) { marca(&mut suj, r_painel(&t)) } }
                else if let Alvo::Corpo(i) = wm.alvo(cx, cy) {
                    let ef = evento_app(i, |a| a.roda(roda > 0)); aplicar(ef, &mut wm, &mut est, &t, i, &mut suj)
                }
            }
            // realces: botao Iniciar, item do menu, botao fechar
            let ni = iniciar_em(&t, cx, cy);
            if ni != est.hi { est.hi = ni; marca(&mut suj, r_iniciar(&t)) }
            if est.menu && (mx, my) != (ox, oy) { let k = item_em(&t, &est, cx, cy).unwrap_or(NADA); if k != est.msel { est.msel = k; marca(&mut suj, r_menu(&t)) } }
            let nh = if cy < area_y && !est.menu { hov(wm.alvo(cx, cy)) } else { Alvo::Nada };
            if nh != est.hover { marca(&mut suj, r_alvo(&wm, est.hover)); marca(&mut suj, r_alvo(&wm, nh)); est.hover = nh }
        }
        if let Some(d) = suj.take() { refazer(&mut t, &wm, &est, d, (ox, oy), (mx, my)) }
        else if (mx, my) != (ox, oy) { t.apagar_cursor(ox, oy); t.cursor(mx, my) }
        else if est.inst { t.cursor(mx, my) } // instalando: refaz a seta a cada volta (idempotente), nunca fica sem cursor
    }
}
