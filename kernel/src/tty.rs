//! Terminais virtuais (tty1..tty6, Ctrl+Alt+F1..F6; tty7 = login grafico, ver dm.rs), login no estilo Linux e editor de linha (historico, setas, Tab, Ctrl+C/D/L/U).
use crate::{console, dm, fb, grub::Opts, keyboard, shell::{self, Flow, Session}, tprint, tprintln, vfs};
use alloc::{format, string::{String, ToString}, vec, vec::Vec};
use kcore::scancode::Key;

const N: usize = 6;
fn cw() -> usize { console::cols() }
fn chh() -> usize { console::rows() }

static FAILS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
struct User { name: &'static str, uid: u32, salt: &'static [u8], hash: [u8; 32], home: &'static str }
const USERS: [User; 2] = [
    User { name: "root", uid: 0, salt: b"fx$r00t#7", hash: [0xda, 0x62, 0x40, 0x08, 0x19, 0x7a, 0xa3, 0xe1, 0x83, 0x35, 0x15, 0xf0, 0x8b, 0xda, 0xa9, 0x46, 0x27, 0xbe, 0x50, 0x3b, 0x57, 0xc7, 0x41, 0x71, 0xd6, 0x34, 0x23, 0xf0, 0x8b, 0x7f, 0xb0, 0x6b], home: "/root" },
    User { name: "live", uid: 1000, salt: b"fx$l1ve#3", hash: [0x40, 0xb1, 0x13, 0x81, 0x0b, 0xac, 0x72, 0xcb, 0x13, 0xc4, 0xe3, 0xb7, 0xae, 0x96, 0x4b, 0x5c, 0xe3, 0xb1, 0x04, 0xea, 0xe9, 0x67, 0x1b, 0x41, 0x25, 0x6c, 0xc1, 0x77, 0x5c, 0x8e, 0xc4, 0x2d], home: "/home/live" },
];

/// Indice do root em USERS (sessao do instalador).
fn root_idx() -> usize { USERS.iter().position(|u| u.uid == 0).unwrap_or(0) }
pub fn user(i: usize) -> (u32, &'static str) { (USERS[i].uid, USERS[i].home) }
/// Confere a senha (TTY e greeter); a cada falha a espera cresce.
pub fn auth(name: &str, pass: &str) -> Option<usize> {
    use core::sync::atomic::Ordering::Relaxed;
    let found = USERS.iter().position(|u| u.name == name);
    let u = &USERS[found.unwrap_or(0)];
    let h = kcore::sha256::salted(u.salt, pass.as_bytes());
    if found.is_some() && kcore::sha256::ct_eq(&h, &u.hash) { FAILS.store(0, Relaxed); crate::klog::event("login", format_args!("ok uid={}", u.uid)); return found }
    crate::klog::event("login", format_args!("senha ou usuario incorreto"));
    let n = FAILS.fetch_add(1, Relaxed).min(4) + 1; keyboard::sleep_ms(2000 * n);
    None
}

static LEVEL: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(3);
static GOTO_DM: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
pub fn runlevel() -> u8 { LEVEL.load(core::sync::atomic::Ordering::Relaxed) }
/// Runlevel 3 (so texto) ou 5 (login grafico). Recusa com o desktop aberto ou sem framebuffer.
pub fn set_runlevel(graphical: bool) -> bool {
    use core::sync::atomic::Ordering::Relaxed;
    if dm::active() || (graphical && !fb::active()) { return false }
    LEVEL.store(if graphical { 5 } else { 3 }, Relaxed); GOTO_DM.store(graphical, Relaxed); true
}

enum St { Fresh, Login, Pass(String), Shell }
struct Tty {
    id: usize, st: St, started: bool,
    scr: Vec<u16>, row: usize, col: usize,
    line: Vec<char>, cur: usize, sr: usize, sc: usize, hpos: usize, saved: String,
    sess: Session,
}
impl Tty {
    fn new(id: usize) -> Tty {
        Tty { id, st: St::Fresh, started: false, scr: vec![0x0720; cw() * chh()], row: 0, col: 0, line: Vec::new(), cur: 0, sr: 0, sc: 0, hpos: 0, saved: String::new(),
              sess: Session { uid: 1000, user: "live".to_string(), home: "/home/live".to_string(), cwd: "/home/live".to_string(), tty: id, hist: Vec::new() } }
    }
    fn mark(&mut self) { let (r, c) = console::pos(); self.sr = r; self.sc = c.min(cw() - 1); self.line.clear(); self.cur = 0; self.hpos = self.sess.hist.len(); self.saved.clear() }
    fn echo(&self) -> bool { !matches!(self.st, St::Pass(_)) }

    /// Tela de entrada, como o getty: banner do /etc/issue + "host login:".
    fn issue(&mut self) {
        console::set_attr(7, 0); console::clear();
        tprintln!("Ferrix {} Live (i686) - tty{}\n", crate::VERSION, self.id + 1);
        self.login_prompt();
    }
    fn login_prompt(&mut self) { self.st = St::Login; tprint!("ferrix login: "); self.mark() }
    fn start(&mut self, recovery: bool) {
        self.started = true;
        if recovery {
            self.login_as(0);
            console::set_color(14); tprintln!("Recovery mode: root shell without password. Type 'exit' to go to the login prompt.\n"); console::set_color(7);
            self.shell_prompt();
        } else { self.issue() }
    }
    fn login_as(&mut self, i: usize) {
        let u = &USERS[i];
        self.sess = Session { uid: u.uid, user: u.name.to_string(), home: u.home.to_string(), cwd: u.home.to_string(), tty: self.id, hist: Vec::new() };
        self.st = St::Shell;
    }
    fn welcome(&mut self) {
        tprintln!("\nWelcome to Ferrix {} Live (i686)\n\n * Live session: nothing is saved to disk.\n * Type 'help' to list the commands, 'diag' for the hardware tests.\n", crate::VERSION);
        self.shell_prompt();
    }
    fn shell_prompt(&mut self) {
        let (uh, rest) = shell::prompt(&self.sess);
        let (path, sym) = rest[1..].split_at(rest.len() - 3);
        console::set_color(10); tprint!("{}", uh); console::set_color(7); tprint!(":"); console::set_color(9); tprint!("{}", path); console::set_color(7); tprint!("{}", sym);
        self.mark();
    }

    fn redraw(&mut self) {
        let n = self.line.len();
        let (w, rows) = (cw(), chh());
        let last = self.sr + (self.sc + n) / w;
        if last > rows - 1 { let d = last - (rows - 1); console::set_pos(rows - 1, 0); for _ in 0..d { console::vga_str("\n") } self.sr = self.sr.saturating_sub(d) }
        console::set_pos(self.sr, self.sc);
        let s: String = self.line.iter().collect(); console::vga_str(&s); console::vga_str(" ");
        let i = self.sc + self.cur; console::set_pos(self.sr + i / w, i % w);
    }
    fn end_line(&mut self) {
        if self.echo() { let i = self.sc + self.line.len(); console::set_pos(self.sr + i / cw(), i % cw()) }
        console::tty_str("\n");
    }
    fn set_line(&mut self, s: &str) { self.line = s.chars().collect(); self.cur = self.line.len(); self.redraw() }

    fn key(&mut self, k: Key) {
        let shell = matches!(self.st, St::Shell);
        match k {
            Key::Char('\n') => { self.end_line(); let l: String = self.line.iter().collect(); self.submit(l) }
            Key::Char('\x08') => { if self.cur > 0 { self.cur -= 1; self.line.remove(self.cur); self.redraw() } }
            Key::Delete => { if self.echo() && self.cur < self.line.len() { self.line.remove(self.cur); self.redraw() } }
            Key::Left => { if self.echo() && self.cur > 0 { self.cur -= 1; self.redraw() } }
            Key::Right => { if self.echo() && self.cur < self.line.len() { self.cur += 1; self.redraw() } }
            Key::Home | Key::Char('\x01') => { if self.echo() { self.cur = 0; self.redraw() } }
            Key::End | Key::Char('\x05') => { if self.echo() { self.cur = self.line.len(); self.redraw() } }
            Key::Up if shell => {
                if self.hpos == self.sess.hist.len() { self.saved = self.line.iter().collect() }
                if self.hpos > 0 { self.hpos -= 1; let h = self.sess.hist[self.hpos].clone(); self.set_line(&h) }
            }
            Key::Down if shell => {
                if self.hpos < self.sess.hist.len() { self.hpos += 1; let h = if self.hpos == self.sess.hist.len() { self.saved.clone() } else { self.sess.hist[self.hpos].clone() }; self.set_line(&h) }
            }
            Key::Char('\x03') => { // Ctrl+C
                if self.echo() { let i = self.sc + self.line.len(); console::set_pos(self.sr + i / cw(), i % cw()) }
                tprintln!("^C");
                match self.st { St::Shell => self.shell_prompt(), _ => self.login_prompt() }
            }
            Key::Char('\x04') if shell && self.line.is_empty() => { tprintln!("logout"); self.logout() }
            Key::Char('\x0c') if shell => { console::clear(); let l = core::mem::take(&mut self.line); let c = self.cur; self.shell_prompt(); self.line = l; self.cur = c; self.redraw() }
            Key::Char('\x15') => { if self.echo() { self.line.drain(..self.cur); self.cur = 0; self.redraw() } else { self.line.clear(); self.cur = 0 } }
            Key::Char('\t') if shell => self.complete(),
            Key::Char(c) if !c.is_control() && self.line.len() < 200 => {
                self.line.insert(self.cur, c); self.cur += 1;
                if self.echo() { self.redraw() }
            }
            _ => {}
        }
    }

    fn submit(&mut self, l: String) {
        match core::mem::replace(&mut self.st, St::Fresh) {
            St::Login => {
                if l.trim().is_empty() { self.login_prompt(); return }
                self.st = St::Pass(l.trim().to_string()); tprint!("Password: "); self.mark()
            }
            St::Pass(name) => {
                match auth(&name, &l) { Some(i) => { self.login_as(i); self.welcome() } None => { tprintln!("Login incorrect\n"); self.login_prompt() } }
            }
            St::Shell => {
                self.st = St::Shell;
                let t = l.trim().to_string();
                if !t.is_empty() {
                    if self.sess.hist.last() != Some(&t) { self.sess.hist.push(t.clone()) }
                    if shell::exec(&mut self.sess, &t) == Flow::Logout { self.logout(); return }
                }
                self.shell_prompt()
            }
            St::Fresh => {}
        }
    }
    fn logout(&mut self) { self.issue() }

    /// Tab: completa comando (1a palavra) ou caminho; com varias opcoes, completa o prefixo comum ou lista.
    fn complete(&mut self) {
        let s: String = self.line[..self.cur].iter().collect();
        let (head, word) = match s.rfind(' ') { Some(i) => (s[..=i].to_string(), s[i + 1..].to_string()), None => (String::new(), s.clone()) };
        let first = head.trim().is_empty();
        let mut c: Vec<String> = if first { shell::COMMANDS.iter().filter(|x| x.starts_with(word.as_str())).map(|x| x.to_string()).collect() } else {
            let (dir, base) = match word.rfind('/') { Some(i) => (word[..=i].to_string(), word[i + 1..].to_string()), None => (String::new(), word.clone()) };
            let d = vfs::norm(&self.sess.cwd, if dir.is_empty() { "." } else { &dir });
            vfs::list(&d).unwrap_or_default().into_iter().filter(|(n, _)| n.starts_with(base.as_str()) && (base.starts_with('.') || !n.starts_with('.')))
                .map(|(n, k)| format!("{}{}{}", dir, n, if k == vfs::Kind::Dir { "/" } else { "" })).collect()
        };
        c.sort();
        if c.is_empty() { return }
        let mut common = c[0].clone();
        for x in &c { while !x.starts_with(common.as_str()) { common.pop(); } }
        let tail: String = self.line[self.cur..].iter().collect();
        if c.len() == 1 || common.len() > word.len() {
            let ins = if c.len() == 1 && !common.ends_with('/') { format!("{} ", common) } else { common };
            let newl = format!("{}{}", head, ins);
            self.line = format!("{}{}", newl, tail).chars().collect(); self.cur = newl.chars().count(); self.redraw();
        } else {
            let i = self.sc + self.line.len(); console::set_pos(self.sr + i / cw(), i % cw()); tprintln!();
            tprintln!("{}", c.iter().map(|x| x.rsplit_terminator('/').next().map_or(x.clone(), |b| if x.ends_with('/') { format!("{}/", b) } else { b.to_string() })).collect::<Vec<_>>().join("  "));
            let (l, cu) = (core::mem::take(&mut self.line), self.cur); self.shell_prompt(); self.line = l; self.cur = cu; self.redraw();
        }
    }
}

/// Loop principal: nunca volta. Boot grafico abre o greeter (tty7); `Ctrl+Alt+F1..F6` (ou Alt+Fn no texto) troca de terminal
/// e `Ctrl+Alt+F7` volta ao greeter ou a sessao aberta. `single`, `text`, `3` ou sem framebuffer = so texto, como antes.
pub fn run(opts: &Opts) -> ! {
    vfs::init();
    console::set_quiet(false); console::set_attr(7, 0); console::show_cursor(true);
    let mut t: Vec<Tty> = (0..N).map(Tty::new).collect();
    let mut cur = 0;
    let graphical = fb::active() && !opts.single && !opts.cmdline.split_whitespace().any(|a| a == "text" || a == "3");
    let mut greeter = graphical;
    let mut instalar = graphical && opts.install; // "Instalar Ferrix": 1a sessao entra sem login, no instalador
    if graphical { LEVEL.store(5, core::sync::atomic::Ordering::Relaxed) }
    if !graphical { t[0].start(opts.single) }
    let mut msg = String::new();
    let mut gui: Option<dm::Session> = None;
    loop {
        crate::klog::poll();
        if greeter {
            let mut next = None;
            match gui.as_mut() {
                Some(g) => match g.front() { dm::Front::Tty(n) => next = Some(n), dm::Front::Ended(m) => { msg = m; gui = None } },
                None => match if instalar { instalar = false; dm::INSTALL.store(true, core::sync::atomic::Ordering::Relaxed); dm::Out::Login(root_idx()) } else { dm::greet(&msg) } {
                    dm::Out::Login(i) => match dm::start(i) { Ok(g) => { gui = Some(g); msg.clear() } Err(e) => msg = e },
                    dm::Out::Tty(n) => next = Some(n),
                },
            }
            if let Some(n) = next {
                greeter = false; cur = n; msg.clear();
                console::set_quiet(false); console::set_attr(7, 0); console::show_cursor(true);
                if t[cur].started { console::restore(&t[cur].scr, t[cur].row, t[cur].col); fb::redraw() }
                else { console::clear(); fb::redraw(); t[cur].start(false) }
            }
            continue;
        }
        match keyboard::wait_key() {
            Key::AltF(7) | Key::CtrlAltF(7) if fb::active() && runlevel() == 5 => { let (r, c) = console::save(&mut t[cur].scr); t[cur].row = r; t[cur].col = c; greeter = true }
            Key::AltF(n) | Key::CtrlAltF(n) if (1..=N as u8).contains(&n) => {
                if n as usize - 1 == cur { continue }
                let (r, c) = console::save(&mut t[cur].scr); t[cur].row = r; t[cur].col = c;
                cur = n as usize - 1; console::set_attr(7, 0);
                if t[cur].started { console::restore(&t[cur].scr, t[cur].row, t[cur].col) } else { t[cur].start(false) }
            }
            k => {
                t[cur].key(k);
                if GOTO_DM.swap(false, core::sync::atomic::Ordering::Relaxed) { let (r, c) = console::save(&mut t[cur].scr); t[cur].row = r; t[cur].col = c; greeter = true }
            }
        }
    }
}
