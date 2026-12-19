//! Seletor de boot no estilo GNU GRUB 2.04 (texto 80x25): menu, submenu, editor (`e`), linha de comando (`c`) e contagem regressiva.
use crate::{arch, console, keyboard, kprintln, pci, pit};
use alloc::{string::{String, ToString}, vec, vec::Vec};
use kcore::scancode::Key;

const TIMEOUT_S: u32 = 5;
const NORM: u8 = 0x07;
const INV: u8 = 0x70;

/// O que o kernel faz depois do menu, lido da linha de comando (`linux ... quiet single init=diag kbd=us`).
#[derive(Clone, Default)]
pub struct Opts { pub cmdline: String, pub quiet: bool, pub single: bool, pub diag: bool, pub us: bool, pub nofb: bool, pub install: bool }
impl Opts {
    pub fn parse(cmd: &str) -> Opts {
        let mut o = Opts { cmdline: cmd.trim().to_string(), ..Default::default() };
        for t in cmd.split_whitespace() { match t { "quiet" => o.quiet = true, "verbose" => o.quiet = false, "single" | "recovery" | "1" => o.single = true, "install" => o.install = true, "init=diag" => o.diag = true, "kbd=us" => o.us = true, "nofb" => o.nofb = true, _ => {} } }
        o
    }
}

enum Act { Boot(&'static str), Sub(&'static [Entry]) }
struct Entry { title: &'static str, act: Act }
static ADV: [Entry; 4] = [
    Entry { title: "Ferrix Live (verbose boot)", act: Act::Boot("verbose") },
    Entry { title: "Ferrix Live (recovery mode)", act: Act::Boot("single verbose nofb") },
    Entry { title: "Ferrix Live (US keyboard layout)", act: Act::Boot("verbose kbd=us") },
    Entry { title: "Ferrix Live (USB nativo - teste do adaptador Wi-Fi)", act: Act::Boot("verbose usbnativo") },
];
static MAIN: [Entry; 4] = [
    Entry { title: "Testar Ferrix", act: Act::Boot("verbose") },
    Entry { title: "Instalar Ferrix", act: Act::Boot("quiet install") },
    Entry { title: "Advanced options for Ferrix Live", act: Act::Sub(&ADV) },
    Entry { title: "Hardware diagnostics (video, sound, PCI, ACPI)", act: Act::Boot("quiet init=diag nofb") },
];

fn put(row: usize, col: usize, s: &str, attr: u8) { for (i, c) in s.chars().enumerate() { console::cell(row, col + i, console::cp437(c), attr) } }
fn fill(row: usize, c0: usize, c1: usize, attr: u8) { for c in c0..=c1 { console::cell(row, c, b' ', attr) } }
fn cols() -> usize { console::cols() }
fn rows() -> usize { console::rows() }
/// Linha da borda inferior da caixa do menu (19 em 80x25).
fn bot() -> usize { rows() - 6 }
fn wipe() { for r in 0..rows() { fill(r, 0, cols() - 1, NORM) } }
fn frame() {
    wipe(); let (cw, b) = (cols(), bot()); put(0, (cw - 22) / 2, "GNU GRUB  version 2.04", NORM);
    console::cell(2, 1, 0xDA, NORM); console::cell(2, cw - 2, 0xBF, NORM); console::cell(b, 1, 0xC0, NORM); console::cell(b, cw - 2, 0xD9, NORM);
    for c in 2..cw - 2 { console::cell(2, c, 0xC4, NORM); console::cell(b, c, 0xC4, NORM) }
    for r in 3..b { console::cell(r, 1, 0xB3, NORM); console::cell(r, cw - 2, 0xB3, NORM) }
}
fn draw(list: &[Entry], sel: usize, sub: bool) {
    frame();
    for (i, e) in list.iter().enumerate().take(bot() - 3) {
        let r = 3 + i;
        if i == sel { fill(r, 2, cols() - 3, INV); put(r, 2, "*", INV); put(r, 3, e.title, INV) } else { put(r, 3, e.title, NORM) }
    }
    put(bot() + 2, 5, "Use the \u{2191} and \u{2193} keys to select which entry is highlighted.", NORM);
    put(bot() + 3, 5, "Press enter to boot the selected OS, `e' to edit the commands", NORM);
    put(bot() + 4, 5, if sub { "before booting or `c' for a command-line. ESC to return previous menu." } else { "before booting or `c' for a command-line." }, NORM);
}
fn countdown(left: u32) { let r = rows() - 1; fill(r, 0, cols() - 1, NORM); if left > 0 { put(r, 5, &alloc::format!("The highlighted entry will be executed automatically in {}s.", left), NORM) } }

/// Espera uma tecla; com `deadline` mostra a contagem e devolve `Ok(None)` quando acaba. Qualquer tecla cancela a contagem.
fn next_key(deadline: &mut Option<u32>) -> Option<Key> {
    let mut shown = 0;
    loop {
        if let Some(k) = keyboard::read_key() { if deadline.take().is_some() { countdown(0) } return Some(k) }
        if let Some(d) = *deadline {
            let now = pit::ticks();
            if (now.wrapping_sub(d) as i32) >= 0 { return None }
            let left = (d.wrapping_sub(now) + pit::HZ - 1) / pit::HZ;
            if left != shown { shown = left; countdown(left) }
        }
        arch::hlt()
    }
}

fn entry_lines(title: &str, cmd: &str) -> Vec<String> {
    vec![alloc::format!("setparams '{}'", title), String::new(), "        insmod part_msdos".into(), "        insmod fat".into(), "        set root='hd0,msdos1'".into(),
         alloc::format!("        linux   /boot/ferrix.bin {}", cmd), "        initrd  /boot/modules.pack".into()]
}
/// Editor de tela do GRUB (so as teclas basicas de edicao). `Some(cmd)` = bootar com a linha `linux` editada; `None` = descartar.
fn editor(title: &str, cmd: &str, goto_cli: &mut bool) -> Option<String> {
    let mut l = entry_lines(title, cmd); let (mut r, mut c) = (5usize, l[5].len());
    loop {
        frame(); for (i, t) in l.iter().enumerate().take(bot() - 3) { put(3 + i, 3, t, NORM) }
        put(bot() + 2, 5, "Minimum Emacs-like screen editing is supported. TAB lists", NORM);
        put(bot() + 3, 5, "completions. Press Ctrl-x or F10 to boot, Ctrl-c or F12 for a", NORM);
        put(bot() + 4, 5, "command-line or ESC to discard edits and return to the GRUB menu.", NORM);
        console::set_pos(3 + r, 3 + c); console::show_cursor(true);
        match keyboard::wait_key() {
            Key::Char('\x1b') => { console::show_cursor(false); return None }
            Key::Char('\x18') | Key::F(10) => {
                console::show_cursor(false);
                let ln = l.iter().find(|x| x.trim_start().starts_with("linux")).cloned().unwrap_or_default();
                return Some(ln.split_whitespace().skip(2).collect::<Vec<_>>().join(" "));
            }
            Key::Char('\x03') | Key::F(12) => { console::show_cursor(false); *goto_cli = true; return None }
            Key::Up => { if r > 0 { r -= 1; c = c.min(l[r].len()) } }
            Key::Down => { if r + 1 < l.len() { r += 1; c = c.min(l[r].len()) } }
            Key::Left => c = c.saturating_sub(1),
            Key::Right => c = (c + 1).min(l[r].len()),
            Key::Home => c = 0, Key::End => c = l[r].len(),
            Key::Delete => { if c < l[r].len() { l[r].remove(c); } else if r + 1 < l.len() { let n = l.remove(r + 1); l[r].push_str(&n) } }
            Key::Char('\x08') => { if c > 0 { c -= 1; l[r].remove(c); } else if r > 0 { let t = l.remove(r); r -= 1; c = l[r].len(); l[r].push_str(&t) } }
            Key::Char('\n') => { let t = l[r].split_off(c); l.insert(r + 1, t); r += 1; c = 0 }
            Key::Char(ch) if (' '..='~').contains(&ch) && l[r].len() < 72 => { l[r].insert(c, ch); c += 1 }
            _ => {}
        }
    }
}

/// Linha de comando `grub>`. `Some(opts)` = `boot`; `None` = volta ao menu (ESC / `normal`).
fn cli(cmd: &str) -> Option<Opts> {
    let mut cmd = cmd.to_string(); wipe(); console::set_pos(0, 0); console::set_attr(7, 0); console::show_cursor(true);
    console::vga_str("                             GNU GRUB  version 2.04\n\n Minimal BASH-like line editing is supported. For the first word, TAB\n lists possible command completions. Anywhere else TAB lists possible\n device or file completions. ESC at any time exits.\n\n");
    loop {
        console::vga_str("grub> "); let mut line = String::new();
        loop {
            match keyboard::wait_key() {
                Key::Char('\x1b') => { console::show_cursor(false); return None }
                Key::Char('\n') => { console::vga_str("\n"); break }
                Key::Char('\x08') => { if line.pop().is_some() { console::vga_str("\x08") } }
                Key::Char(ch) if (' '..='~').contains(&ch) || ch == 'ç' => { line.push(ch); let mut b = [0u8; 4]; console::vga_str(ch.encode_utf8(&mut b)) }
                _ => {}
            }
        }
        let mut w = line.split_whitespace(); let c = w.next().unwrap_or("");
        match c {
            "" => {}
            "help" => console::vga_str("boot  linux PATH [ARGS]  initrd PATH  ls  lspci  set  echo  version\nclear  reboot  halt  normal\n"),
            "boot" => { console::show_cursor(false); return Some(Opts::parse(&cmd)) }
            "linux" | "linux16" => { cmd = w.skip(1).collect::<Vec<_>>().join(" ") }
            "initrd" | "insmod" | "terminal_output" | "terminal_input" | "search" => {}
            "ls" => console::vga_str("(hd0) (hd0,msdos1)\n"),
            "lspci" => for d in pci::all() { console::vga_str(&alloc::format!("{:02x}:{:02x}.{} {:04x}:{:04x} {:04x}\n", d.bus, d.dev, d.func, d.vendor, d.device, d.class >> 8)) },
            "set" => console::vga_str(&alloc::format!("root=hd0,msdos1\nprefix=(hd0,msdos1)/boot/grub\ncmdline={}\n", cmd)),
            "echo" => { console::vga_str(&w.collect::<Vec<_>>().join(" ")); console::vga_str("\n") }
            "version" => console::vga_str("GNU GRUB  version 2.04\n"),
            "clear" => { wipe(); console::set_pos(0, 0) }
            "reboot" => arch::reboot(),
            "halt" | "poweroff" => arch::poweroff(),
            "normal" | "exit" => { console::show_cursor(false); return None }
            other => console::vga_str(&alloc::format!("error: can't find command `{}'.\n", other)),
        }
    }
}

/// Mostra o menu e so volta quando o usuario escolhe (ou o tempo acaba). Deve rodar com IRQs ligadas (teclado + PIT).
pub fn run() -> Opts {
    console::show_cursor(false);
    let (mut list, mut sel, mut top_sel, mut sub): (&'static [Entry], usize, usize, bool) = (&MAIN, 0, 0, false);
    let mut deadline = Some(pit::ticks().wrapping_add(TIMEOUT_S * pit::HZ));
    draw(list, sel, sub);
    loop {
        let k = next_key(&mut deadline);
        let e = &list[sel];
        let base = if let Act::Boot(c) = e.act { c } else { "verbose" };
        match k {
            None | Some(Key::Char('\n')) | Some(Key::Right) => match e.act {
                Act::Boot(c) => return finish(Opts::parse(c), e.title),
                Act::Sub(l) if k.is_some() => { top_sel = sel; list = l; sel = 0; sub = true; draw(list, sel, sub) }
                Act::Sub(l) => { if let Act::Boot(c) = l[0].act { return finish(Opts::parse(c), l[0].title) } }
            },
            Some(Key::Up) => { sel = (sel + list.len() - 1) % list.len(); draw(list, sel, sub) }
            Some(Key::Down) => { sel = (sel + 1) % list.len(); draw(list, sel, sub) }
            Some(Key::Home) => { sel = 0; draw(list, sel, sub) }
            Some(Key::End) => { sel = list.len() - 1; draw(list, sel, sub) }
            Some(Key::Char('\x1b')) | Some(Key::Left) if sub => { list = &MAIN; sel = top_sel; sub = false; draw(list, sel, sub) }
            Some(Key::Char('e')) => {
                let mut to_cli = false;
                if let Some(c) = editor(e.title, base, &mut to_cli) { return finish(Opts::parse(&c), e.title) }
                if to_cli { if let Some(o) = cli(base) { return finish(o, e.title) } }
                draw(list, sel, sub)
            }
            Some(Key::Char('c')) => { if let Some(o) = cli(base) { return finish(o, e.title) } draw(list, sel, sub) }
            _ => {}
        }
    }
}
fn finish(o: Opts, title: &str) -> Opts {
    wipe(); console::set_attr(7, 0); console::set_pos(0, 0); console::show_cursor(true);
    kprintln!("Loading {} ...", title); kprintln!("Loading initial modules ...");
    o
}
