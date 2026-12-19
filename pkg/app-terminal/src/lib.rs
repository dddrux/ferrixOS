//! App terminal: logica pura (testavel no PC) + interface `Aplicativo` para o rdesk.
//! Editor de linha como o do tty: setas, Home/End/Del, historico (cima/baixo), Tab, Ctrl+A/E/U/K/W/L/C; PgUp/PgDn e roda rolam o historico.
#![cfg_attr(not(test), no_std)]
use core::cell::Cell;

// ---------------------------------------------------------------- Terminal (linhas do shell do kernel)
pub const TC: usize = 112; pub const TL: usize = 96; pub const EM: usize = 127; const HN: usize = 16; const PM: usize = 64;
/// Comandos do shell do kernel (copia de `shell::COMMANDS`) para o Tab da 1a palavra.
pub const COMANDOS: &[&str] = &["accel", "acpi", "browse", "cat", "cd", "clear", "cp", "date", "dhcp", "diag", "dmesg", "echo", "epe", "exit", "f3dbench", "fpk", "free", "halt", "help", "history", "hostname", "id", "ifconfig", "init", "loadkeys", "log", "logout", "ls", "lscpu", "lshw", "lsmod", "lspci", "mkdir", "mv", "neofetch", "nslookup", "ntp", "ping", "pkg", "poweroff", "ps", "pwd", "reboot", "rm", "runlevel", "shutdown", "sleep", "somteste", "startx", "sudo", "telinit", "top", "touch", "tty", "uname", "uptime", "usertest", "ventoinha", "version", "view", "wallpaper", "whoami", "wifi"];
const LAT: &[u8; 64] = b"AAAAAAACEEEEIIIIDNOOOOOxOUUUUYTsaaaaaaaceeeeiiiidnooooo/ouuuuyty"; // U+00C0..U+00FF sem acento
/// Glifos internos (bytes < 32 nunca vem do shell): bloco cheio, meio bloco de cima, meio bloco de baixo.
pub const G_CHEIO: u8 = 1; pub const G_CIMA: u8 = 2; pub const G_BAIXO: u8 = 3;
/// Paleta ANSI (0-7 normal, 8-15 brilhante). Atributo de celula: 0 = cor padrao, 1..=16 = `PAL[atributo - 1]`.
pub const PAL: [u32; 16] = [0x3b4252, 0xcc4b4b, 0x5fbf6a, 0xd7b84a, 0x5b8de0, 0xb877d6, 0x4ec5c5, 0xc8d4e0,
    0x6b7a8c, 0xff6b6b, 0x7fe08f, 0xffe066, 0x7fa8ff, 0xd79bf0, 0x7fe8e8, 0xffffff];
const ZEROS: [u8; PM + EM + 1] = [0; PM + EM + 1];
pub struct Term {
    l: [[u8; TC]; TL], a: [[u8; TC]; TL], ll: [u8; TL], n: usize, esc: u8, utf: u8, lead: u8, mid: u8,
    par: [u16; 8], np: usize, acc: u16, fg: u8, brilho: bool, neg: bool, atr: u8,
    pub ent: [u8; EM + 1], pub el: usize, pub cur: usize,
    hist: [[u8; EM + 1]; HN], hl: [u8; HN], hn: usize, hp: usize, salvo: [u8; EM + 1], sl: usize,
    pub prompt: [u8; PM], pub pl: usize, pub pu: usize,
    rol: usize, maxrol: Cell<usize>, pag: Cell<usize>,
}
impl Term {
    pub fn novo() -> Term {
        let mut t = Term { l: [[0; TC]; TL], a: [[0; TC]; TL], ll: [0; TL], n: 0, esc: 0, utf: 0, lead: 0, mid: 0, par: [0; 8], np: 0, acc: 0, fg: 0, brilho: false, neg: false, atr: 0, ent: [0; EM + 1], el: 0, cur: 0, hist: [[0; EM + 1]; HN], hl: [0; HN], hn: 0, hp: 0, salvo: [0; EM + 1], sl: 0,
            prompt: [0; PM], pl: 0, pu: 0, rol: 0, maxrol: Cell::new(0), pag: Cell::new(10) };
        t.def_prompt(false, b"/home/live"); t
    }
    /// Prompt como o do tty: `usuario@ferrix:caminho$ ` (`#` para root); `pu` = fim de `usuario@ferrix`, o caminho vai de `pu + 1` a `pl - 2`.
    pub fn def_prompt(&mut self, root: bool, cwd: &[u8]) {
        let home: &[u8] = if root { b"/root" } else { b"/home/live" };
        let mut p = [0u8; PM]; let mut n = 0usize;
        let poe = |p: &mut [u8; PM], n: &mut usize, s: &[u8]| { for &c in s { if *n < PM - 3 { p[*n] = c; *n += 1 } } };
        poe(&mut p, &mut n, if root { b"root@ferrix" } else { b"live@ferrix" }); let pu = n; poe(&mut p, &mut n, b":");
        if cwd == home { poe(&mut p, &mut n, b"~") }
        else if cwd.len() > home.len() && cwd.starts_with(home) && cwd[home.len()] == b'/' { poe(&mut p, &mut n, b"~"); poe(&mut p, &mut n, &cwd[home.len()..]) }
        else if cwd.is_empty() { poe(&mut p, &mut n, b"/") } else if cwd.len() > 36 { poe(&mut p, &mut n, b"..."); poe(&mut p, &mut n, &cwd[cwd.len() - 33..]) } else { poe(&mut p, &mut n, cwd) }
        p[n] = if root { b'#' } else { b'$' }; p[n + 1] = b' '; self.prompt = p; self.pl = n + 2; self.pu = pu;
    }
    fn nl(&mut self) { self.n += 1; self.ll[self.n % TL] = 0 }
    fn poe(&mut self, c: u8) {
        if self.ll[self.n % TL] as usize >= TC { self.nl() }
        let (i, k) = (self.n % TL, self.ll[self.n % TL] as usize); self.l[i][k] = c; self.a[i][k] = self.atr; self.ll[i] += 1;
    }
    /// Volta a cor padrao (`ESC[0m`).
    pub fn sgr_zera(&mut self) { self.fg = 0; self.brilho = false; self.neg = false; self.atr = 0; self.esc = 0; self.utf = 0 }
    fn sgr_atr(&mut self) {
        self.atr = if self.fg == 0 { if self.brilho { 16 } else { 0 } } else if self.fg <= 8 && self.brilho { self.fg + 8 } else { self.fg };
    }
    /// Aplica os parametros de `ESC[...m`: 0 reset, 1 negrito (= brilhante), 22 normal, 30-37/90-97 cor, 39 cor padrao.
    fn sgr(&mut self) {
        let n = if self.np == 0 { 1 } else { self.np.min(8) };
        for k in 0..n { match self.par[k] {
            0 => { self.fg = 0; self.brilho = false } 1 => self.brilho = true, 22 => self.brilho = false,
            c @ 30..=37 => self.fg = (c - 30) as u8 + 1, c @ 90..=97 => self.fg = (c - 90) as u8 + 9, 39 => self.fg = 0, _ => {} } }
        self.sgr_atr();
    }
    /// Caractere UTF-8 de 3 bytes (`E2 mid c`): blocos viram glifos, tracos de caixa viram `-` `|` `+`.
    fn utf3(&mut self, mid: u8, c: u8) {
        let g = match mid { 0x96 => match c { 0x80 => G_CIMA, 0x84 => G_BAIXO, 0x81..=0x83 | 0x85..=0x87 => G_BAIXO, _ => G_CHEIO },
            0x94 | 0x95 => match (mid, c) { (0x94, 0x80 | 0x81) | (0x95, 0x90) => b'-', (0x94, 0x82 | 0x83) | (0x95, 0x91) => b'|', _ => b'+' }, _ => b'?' };
        self.poe(g)
    }
    /// Saida do shell: guarda linhas logicas (a quebra pela largura da janela e feita ao desenhar); descarta ESC[...x e controles; UTF-8 vira ASCII sem acento.
    pub fn escrever(&mut self, d: &[u8]) {
        for &c in d {
            if self.utf > 0 {
                if (0x80..0xC0).contains(&c) {
                    self.utf -= 1;
                    if self.lead >= 0xE0 && self.lead < 0xF0 && self.utf == 1 { self.mid = c }
                    if self.utf == 0 { match self.lead { 0xC3 => self.poe(LAT[(c - 0x80) as usize]), 0xE2 => self.utf3(self.mid, c), _ => self.poe(b'?') } }
                    continue
                }
                self.utf = 0; self.poe(b'?') // sequencia interrompida
            }
            match (self.esc, c) {
                (0, 27) => self.esc = 1, (1, b'[') => { self.esc = 2; self.np = 0; self.acc = 0; self.par = [0; 8] } (1, _) => self.esc = 0,
                (2, b'0'..=b'9') => self.acc = (self.acc * 10 + (c - b'0') as u16).min(999),
                (2, b';') => { if self.np < 8 { self.par[self.np] = self.acc } self.np += 1; self.acc = 0 }
                (2, 0x40..=0x7e) => { self.esc = 0; if c == b'm' { if self.np < 8 { self.par[self.np] = self.acc } self.np += 1; self.sgr() } } (2, _) => {}
                (_, 10) => self.nl(), (_, 13) => {}
                (_, 0xC2..=0xF4) => { self.lead = c; self.mid = 0; self.utf = if c < 0xE0 { 1 } else if c < 0xF0 { 2 } else { 3 } }
                _ => { let c = if (32..=126).contains(&c) { c } else if c == 9 { b' ' } else if c < 32 { continue } else { b'?' }; self.poe(c) }
            }
        }
    }
    pub fn limpar(&mut self) { self.n = 0; self.ll[0] = 0; self.rol = 0 }
    // ---- edicao da linha
    pub fn ins(&mut self, c: u8) { self.rol = 0; if self.el < EM { self.ent.copy_within(self.cur..self.el, self.cur + 1); self.ent[self.cur] = c; self.el += 1; self.cur += 1 } }
    pub fn bs(&mut self) { self.rol = 0; if self.cur > 0 { self.ent.copy_within(self.cur..self.el, self.cur - 1); self.cur -= 1; self.el -= 1 } }
    pub fn del(&mut self) { self.rol = 0; if self.cur < self.el { self.ent.copy_within(self.cur + 1..self.el, self.cur); self.el -= 1 } }
    pub fn esq(&mut self) { self.cur = self.cur.saturating_sub(1) }
    pub fn dir(&mut self) { if self.cur < self.el { self.cur += 1 } }
    pub fn home(&mut self) { self.cur = 0 }
    pub fn fim(&mut self) { self.cur = self.el }
    /// Ctrl+U: apaga do inicio ate o cursor.
    pub fn apaga_ini(&mut self) { self.ent.copy_within(self.cur..self.el, 0); self.el -= self.cur; self.cur = 0 }
    /// Ctrl+K: apaga do cursor ate o fim.
    pub fn apaga_fim(&mut self) { self.el = self.cur }
    /// Ctrl+W: apaga a palavra antes do cursor.
    pub fn apaga_palavra(&mut self) {
        let mut i = self.cur; while i > 0 && self.ent[i - 1] == b' ' { i -= 1 } while i > 0 && self.ent[i - 1] != b' ' { i -= 1 }
        self.ent.copy_within(self.cur..self.el, i); self.el -= self.cur - i; self.cur = i;
    }
    fn carrega(&mut self, i: usize) { let (h, l) = (self.hist[i % HN], self.hl[i % HN] as usize); self.ent[..l].copy_from_slice(&h[..l]); self.el = l; self.cur = l }
    pub fn cima(&mut self) {
        self.rol = 0; if self.hp > self.hn.saturating_sub(HN) {
            if self.hp == self.hn { self.salvo = self.ent; self.sl = self.el }
            self.hp -= 1; self.carrega(self.hp)
        }
    }
    pub fn baixo(&mut self) {
        self.rol = 0; if self.hp < self.hn { self.hp += 1;
            if self.hp == self.hn { let (s, l) = (self.salvo, self.sl); self.ent[..l].copy_from_slice(&s[..l]); self.el = l; self.cur = l } else { self.carrega(self.hp) } }
    }
    fn guarda(&mut self) {
        if self.el == 0 { return }
        if self.hn > 0 { let u = (self.hn - 1) % HN; if self.hl[u] as usize == self.el && self.hist[u][..self.el] == self.ent[..self.el] { return } }
        let i = self.hn % HN; let (e, l) = (self.ent, self.el); self.hist[i][..l].copy_from_slice(&e[..l]); self.hl[i] = l as u8; self.hn += 1;
    }
    fn ecoa(&mut self, sufixo: &[u8]) {
        if self.ll[self.n % TL] != 0 { self.nl() } self.sgr_zera();
        let (p, pl, e, el) = (self.prompt, self.pl, self.ent, self.el);
        self.escrever(&p[..pl]); self.escrever(&e[..el]); self.escrever(sufixo); self.nl(); self.el = 0; self.cur = 0; self.rol = 0; self.hp = self.hn;
    }
    /// Enter: poe `prompt + linha` no historico, guarda a linha no historico de comandos e devolve a linha.
    pub fn enviar(&mut self) -> ([u8; EM + 1], usize) { let r = (self.ent, self.el); self.guarda(); self.ecoa(b""); r }
    /// Ctrl+C: abandona a linha (mostra `^C`).
    pub fn cancelar(&mut self) { self.ecoa(b"^C") }
    // ---- Tab
    /// Palavra antes do cursor: (inicio, e_a_primeira_palavra).
    pub fn palavra(&self) -> (usize, bool) { let mut i = self.cur; while i > 0 && self.ent[i - 1] != b' ' { i -= 1 } (i, self.ent[..i].iter().all(|&c| c == b' ')) }
    /// `c` = substituicoes completas da palavra (de `ini` ate o cursor). 1 opcao: completa; varias: prefixo comum ou lista (como o tty).
    pub fn completa(&mut self, ini: usize, c: &[&[u8]]) {
        if c.is_empty() { return }
        let mut com = c[0].len(); for x in c { let mut k = 0; while k < com && k < x.len() && x[k] == c[0][k] { k += 1 } com = k }
        let atual = self.cur - ini;
        if c.len() == 1 || com > atual {
            let (mut novo, mut n) = ([0u8; EM + 1], 0usize); for &b in &c[0][..com] { if n < EM { novo[n] = b; n += 1 } }
            let (cauda, cl) = (self.ent, self.el); let resto = &cauda[self.cur..cl]; let tem_esp = resto.first() == Some(&b' ');
            let mut extra = 0; if c.len() == 1 && n < EM && novo[n.saturating_sub(1)] != b'/' { if tem_esp { extra = 1 } else { novo[n] = b' '; n += 1 } }
            let tot = (ini + n + resto.len()).min(EM); let mut buf = [0u8; EM + 1]; buf[..ini].copy_from_slice(&cauda[..ini]);
            for (k, &b) in novo[..n].iter().chain(resto.iter()).enumerate() { if ini + k < tot { buf[ini + k] = b } }
            self.ent = buf; self.el = tot; self.cur = (ini + n + extra).min(tot);
        } else {
            if self.ll[self.n % TL] != 0 { self.nl() } self.sgr_zera();
            let (p, pl, e, el) = (self.prompt, self.pl, self.ent, self.el); self.escrever(&p[..pl]); self.escrever(&e[..el]); self.nl();
            for x in c { let b = if let Some(i) = x[..x.len().saturating_sub(1)].iter().rposition(|&q| q == b'/') { &x[i + 1..] } else { x }; self.escrever(b); self.escrever(b"  ") } self.nl();
        }
    }
    // ---- rolagem e desenho
    pub fn rolar(&mut self, d: isize) { self.rol = (self.rol as isize + d).clamp(0, self.maxrol.get() as isize) as usize }
    pub fn pagina(&self) -> usize { self.pag.get() }
    /// Chama `f(texto, cores, tipo)` (`cores` = atributo por caractere, ver `PAL`) para cada linha visual da janela (de cima para baixo; tipo 0 = saida, 1 = 1a linha da entrada, 2 = continuacao), quebrando em `cols`
    /// colunas, com `rows` linhas e rolada `rol` linhas para cima. Devolve a posicao (linha, coluna) do cursor se estiver visivel.
    pub fn janela(&self, cols: usize, rows: usize, mut f: impl FnMut(&[u8], &[u8], u8)) -> Option<(usize, usize)> {
        let (cols, rows) = (cols.max(8), rows.max(1)); self.pag.set(rows.saturating_sub(1).max(1));
        let fim = if self.ll[self.n % TL] == 0 { self.n } else { self.n + 1 }; let ini = fim.saturating_sub(TL);
        let (mut buf, el) = ([0u8; PM + EM + 1], self.pl + self.el); buf[..self.pl].copy_from_slice(&self.prompt[..self.pl]); buf[self.pl..el].copy_from_slice(&self.ent[..self.el]);
        let vr = |len: usize| if len == 0 { 1 } else { (len + cols - 1) / cols };
        let er = vr(el + 1); let mut total = er; for k in ini..fim { total += vr(self.ll[k % TL] as usize) }
        let max = total.saturating_sub(rows); self.maxrol.set(max); let rol = self.rol.min(max);
        let (ini_v, fim_v) = (total.saturating_sub(rows + rol), total.saturating_sub(rol));
        let mut g = 0usize;
        for k in ini..fim { let (i, len) = (k % TL, self.ll[k % TL] as usize);
            for r in 0..vr(len) { if g >= ini_v && g < fim_v { let (p, q) = ((r * cols).min(len), ((r + 1) * cols).min(len)); f(&self.l[i][p..q], &self.a[i][p..q], 0) } g += 1 } }
        let base = g;
        for r in 0..er { if g >= ini_v && g < fim_v { let (p, q) = ((r * cols).min(el), ((r + 1) * cols).min(el)); f(&buf[p..q], &ZEROS[..q - p], if r == 0 { 1 } else { 2 }) } g += 1 }
        let ci = self.pl + self.cur; let cr = base + ci / cols;
        if cr >= ini_v && cr < fim_v { Some((cr - ini_v, ci % cols)) } else { None }
    }
}

// ---------------------------------------------------------------- interface grafica (so no Ferrix, nao entra nos testes do PC)
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, sys, tela::Tela};
#[cfg(target_arch = "x86")]
static mut SAIDA: [u8; 32768] = [0; 32768]; // saida do ultimo comando (o kernel captura ate 64 KiB)
#[cfg(target_arch = "x86")]
pub struct Terminal { m: Term, ant: [u8; 128], al: usize }
#[cfg(target_arch = "x86")]
impl Terminal {
    pub fn novo() -> Self { let mut t = Terminal { m: Term::novo(), ant: [0; 128], al: 0 }; t.m.escrever(b"Terminal do Ferrix - Tab completa, setas = historico, PgUp/PgDn rolam\n"); t.atualizar(); t }
    fn cwd() -> ([u8; 128], usize) { let mut b = [0u8; 128]; let n = sys::getcwd(&mut b); (b, n) }
    fn root() -> bool { sys::getuid() == 0 }
    fn atualizar(&mut self) { let (b, n) = Self::cwd(); self.m.def_prompt(Self::root(), &b[..n]) }
    /// `cd` (sem argumento ou `~` = home, `~/x`, `-` = pasta anterior); vale para o processo, entao as proximas linhas herdam a pasta.
    fn cd(&mut self, arg: &str) {
        let arg = arg.trim().trim_matches(|c| c == '"' || c == '\'');
        let home: &str = if Self::root() { "/root" } else { "/home/live" }; let mut b = [0u8; 128]; let mut n = 0usize;
        let (a, resto): (&str, &str) = if arg.is_empty() || arg == "~" { (home, "") } else if let Some(r) = arg.strip_prefix("~/") { (home, r) } else { (arg, "") };
        if arg == "-" { if self.al == 0 { self.m.escrever(b"cd: pasta anterior nao definida\n"); return } b[..self.al].copy_from_slice(&self.ant[..self.al]); n = self.al }
        else { for &c in a.as_bytes() { if n < 126 { b[n] = c; n += 1 } } if !resto.is_empty() { b[n] = b'/'; n += 1; for &c in resto.as_bytes() { if n < 127 { b[n] = c; n += 1 } } } }
        let (velho, vl) = Self::cwd();
        if sys::chdir(core::str::from_utf8(&b[..n]).unwrap_or("/")) < 0 { self.m.escrever(b"cd: pasta invalida: "); self.m.escrever(&b[..n]); self.m.escrever(b"\n") } else { self.ant = velho; self.al = vl }
    }
    fn rodar(&mut self, s: &str) {
        let s = s.trim(); if s.is_empty() { return }
        if s == "clear" { self.m.limpar(); return }
        let (cmd, arg) = match s.split_once(' ') { Some((c, a)) => (c, a), None => (s, "") };
        if cmd == "cd" { self.cd(arg); return }
        if cmd == "exit" || cmd == "logout" { self.m.escrever(b"Feche a janela para sair do terminal.\n"); return }
        let o = unsafe { &mut *core::ptr::addr_of_mut!(SAIDA) }; let n = sys::shell(s.as_bytes(), o); self.m.escrever(&o[..n]); self.m.sgr_zera();
    }
    /// Tab: 1a palavra = comandos; resto (ou com `/`) = arquivos e pastas.
    fn tab(&mut self) {
        let (ini, primeira) = self.m.palavra(); let mut w = [0u8; 128]; let wl = self.m.cur - ini; w[..wl].copy_from_slice(&self.m.ent[ini..self.m.cur]); let w = &w[..wl];
        let mut cand: [&[u8]; 64] = [&[]; 64]; let mut nc = 0usize;
        if primeira && !w.contains(&b'/') { for c in COMANDOS { if c.as_bytes().starts_with(w) && nc < 64 { cand[nc] = c.as_bytes(); nc += 1 } } self.m.completa(ini, &cand[..nc]); return }
        let (dir, base) = match w.iter().rposition(|&c| c == b'/') { Some(i) => (&w[..=i], &w[i + 1..]), None => (&w[..0], w) };
        let (mut arm, mut tam) = ([[0u8; 80]; 32], [0usize; 32]); let mut k = 0usize;
        let mut d = [0u8; 100]; let dl = dir.len().min(96); if dl == 0 { d[0] = b'.'; d[1] = 0 } else { d[..dl].copy_from_slice(&dir[..dl]); d[dl] = 0 }
        let dn = if dl == 0 { 2 } else { dl + 1 };
        sys::listar(&d[..dn], |nm, pasta| {
            if nm == b"." || nm == b".." || !nm.starts_with(base) || (!base.starts_with(b".") && nm.starts_with(b".")) || k >= 32 { return }
            let (mut l, e) = (0usize, &mut arm[k]); for &c in dir.iter().chain(nm.iter()).chain(if pasta { b"/".iter() } else { b"".iter() }) { if l < 80 { e[l] = c; l += 1 } } tam[k] = l; k += 1 });
        for i in 0..k { nc = nc.min(63); if nc < 32 { cand[nc] = &arm[i][..tam[i]]; nc += 1 } }
        for a in 1..nc { let mut b = a; while b > 0 && cand[b - 1] > cand[b] { cand.swap(b - 1, b); b -= 1 } }
        self.m.completa(ini, &cand[..nc]);
    }
}
#[cfg(target_arch = "x86")]
impl Aplicativo for Terminal {
    fn titulo(&self) -> &'static str { "Terminal" }
    fn tamanho(&self) -> (i32, i32) { (840, 420) } // 103 colunas: cabe o neofetch (logo 42 + info) sem quebrar
    fn desenhar(&self, t: &mut Tela, a: Area, _c: &Ctx) {
        let Area { x, y, w, h } = a; t.rect(x, y, w, h, 0x0b1017);
        let (cols, rows) = (w.saturating_sub(12) / 8, h.saturating_sub(8) / 16); if cols < 8 || rows < 1 { return }
        let (pu, pl) = (self.m.pu, self.m.pl); let mut k = 0usize;
        let cur = self.m.janela(cols, rows, |s, at, tipo| {
            let yy = y + 4 + 16 * k; k += 1;
            if tipo == 1 {
                let (bs, cs) = ([0, pu, pu + 1, pl.saturating_sub(2), pl, s.len()], [0x7fd08f, 0xc8d4e0, 0x6fa8ff, 0xc8d4e0, 0xffffff]);
                for g in 0..5 { let (p, q) = (bs[g].min(s.len()), bs[g + 1].min(s.len())); if p < q { t.texto(x + 6 + 8 * p, yy, core::str::from_utf8(&s[p..q]).unwrap_or("?"), cs[g]) } }
            } else if tipo == 2 { t.texto(x + 6, yy, core::str::from_utf8(s).unwrap_or("?"), 0xffffff) }
            else {
                // saida: trechos de mesma cor; glifos de bloco viram retangulos
                let cor = |a: u8| if a == 0 { 0xc8d4e0 } else { PAL[(a - 1) as usize & 15] };
                let mut i = 0usize;
                while i < s.len() {
                    let gx = x + 6 + 8 * i;
                    match s[i] {
                        G_CHEIO => { t.rect(gx, yy, 8, 16, cor(at[i])); i += 1 }
                        G_CIMA => { t.rect(gx, yy, 8, 8, cor(at[i])); i += 1 }
                        G_BAIXO => { t.rect(gx, yy + 8, 8, 8, cor(at[i])); i += 1 }
                        _ => { let j0 = i; while i < s.len() && at[i] == at[j0] && s[i] > 3 { i += 1 } t.texto(x + 6 + 8 * j0, yy, core::str::from_utf8(&s[j0..i]).unwrap_or("?"), cor(at[j0])) }
                    }
                }
            }
        });
        if let Some((r, c)) = cur { t.rect(x + 6 + 8 * c, y + 4 + 16 * r + 13, 8, 2, 0xffffff) }
    }
    fn tecla(&mut self, cd: u16, shift: bool, ctrl: bool) -> Efeito {
        let pag = self.m.pagina() as isize;
        match cd {
            105 => self.m.esq(), 106 => self.m.dir(), 102 => self.m.home(), 107 => self.m.fim(), 111 => self.m.del(), 103 => self.m.cima(), 108 => self.m.baixo(),
            104 => self.m.rolar(pag), 109 => self.m.rolar(-pag),
            _ => {
                let Some(k) = libferrix::apps::tecla(cd, shift) else { return Efeito::Nada };
                if ctrl { match k.to_ascii_lowercase() { b'a' => self.m.home(), b'e' => self.m.fim(), b'u' => self.m.apaga_ini(), b'k' => self.m.apaga_fim(), b'w' => self.m.apaga_palavra(),
                    b'l' => self.m.limpar(), b'c' => { self.m.cancelar(); self.atualizar() } _ => {} } return Efeito::Mudou }
                match k { 10 => { let (ln, l) = self.m.enviar(); self.rodar(core::str::from_utf8(&ln[..l]).unwrap_or("")); self.atualizar() }
                    8 => self.m.bs(), 9 => self.tab(), 32..=126 => self.m.ins(k), _ => return Efeito::Nada }
            }
        }
        Efeito::Mudou
    }
    fn roda(&mut self, sobe: bool) -> Efeito { self.m.rolar(if sobe { 3 } else { -3 }); Efeito::Mudou }
}

#[cfg(test)]
mod t {
    use super::*;
    fn tudo(m: &Term, cols: usize, rows: usize) -> (Vec<String>, Option<(usize, usize)>) { let mut v = Vec::new(); let c = m.janela(cols, rows, |s, _, _| v.push(String::from_utf8_lossy(s).to_string())); (v, c) }
    fn digita(m: &mut Term, s: &str) { for c in s.bytes() { m.ins(c) } }
    #[test] fn terminal() {
        let mut m = Term::novo(); digita(&mut m, "ls"); let (l, n) = m.enviar(); assert_eq!(&l[..n], b"ls");
        m.escrever(b"\x1b[31mvermelho\x1b[0m\nB"); m.enviar();
        let (v, _) = tudo(&m, 80, 10); assert_eq!(&v[..4], ["live@ferrix:~$ ls", "vermelho", "B", "live@ferrix:~$ "]);
        for _ in 0..500 { m.escrever(b"linha\n") } let (v, _) = tudo(&m, 80, 200); assert!(v.len() <= TL + 1); m.limpar(); assert_eq!(tudo(&m, 80, 5).0.len(), 1);
    }
    #[test] fn cores_e_blocos() {
        let mut m = Term::novo();
        // neofetch: bold amarelo, normal amarelo, reset, paleta com blocos U+2588
        m.escrever("\x1b[1;33m##\x1b[22;33m/\x1b[0m x \x1b[90m\u{2588}\u{2588}\x1b[31m\u{2588}\x1b[0m\n".as_bytes());
        let mut got = Vec::new(); m.janela(80, 3, |s, a, t| if t == 0 { got.push((s.to_vec(), a.to_vec())) });
        let (s, a) = &got[0];
        assert_eq!(&s[..], &[b'#', b'#', b'/', b' ', b'x', b' ', G_CHEIO, G_CHEIO, G_CHEIO]);
        assert_eq!(&a[..], &[12, 12, 4, 0, 0, 0, 9, 9, 2]); // 12 = amarelo brilhante, 4 = amarelo, 9 = cinza (bright black), 2 = vermelho
        assert_eq!(PAL[11], 0xffe066);
        // sem reset no fim: o prompt/entrada nao herda a cor
        m.escrever(b"\x1b[32mverde\n"); m.enviar(); let mut a2 = Vec::new(); m.janela(80, 9, |s, a, _| a2.push((s.to_vec(), a.to_vec())));
        assert!(a2.iter().all(|(s, a)| s.len() == a.len()) && a2.last().unwrap().1.iter().all(|&x| x == 0));
        // sequencias desconhecidas e 256 cores nao viram lixo
        let mut m = Term::novo(); m.escrever(b"a\x1b[2Kb\x1b[38;5;200mc\x1b[1;1Hd\n"); assert_eq!(tudo(&m, 80, 2).0[0], "abcd");
        // caixa e meio-bloco
        let mut m = Term::novo(); m.escrever("\u{250c}\u{2500}\u{2510}\u{2502}\u{2580}\u{2584}\n".as_bytes()); assert_eq!(&tudo(&m, 80, 2).0[0].as_bytes()[..4], b"+-+|");
    }
    #[test] fn neofetch_cabe() {
        // linha mais larga do neofetch (logo 42 + 2 + info) cabe nas colunas da janela padrao (840 px)
        assert!((840 - 12) / 8 >= 42 + 2 + 52);
    }
    #[test] fn edicao() {
        let mut m = Term::novo(); digita(&mut m, "abcd"); m.esq(); m.esq(); m.ins(b'X'); assert_eq!(&m.ent[..m.el], b"abXcd"); assert_eq!(m.cur, 3);
        m.bs(); assert_eq!(&m.ent[..m.el], b"abcd"); m.del(); assert_eq!(&m.ent[..m.el], b"abd"); m.home(); m.del(); assert_eq!(&m.ent[..m.el], b"bd");
        m.fim(); digita(&mut m, " um dois"); m.apaga_palavra(); assert_eq!(&m.ent[..m.el], b"bd um "); m.apaga_palavra(); assert_eq!(&m.ent[..m.el], b"bd ");
        m.esq(); m.apaga_ini(); assert_eq!(&m.ent[..m.el], b" "); assert_eq!(m.cur, 0); digita(&mut m, "oi"); m.apaga_fim(); assert_eq!(&m.ent[..m.el], b"oi");
        for _ in 0..300 { m.ins(b'z') } assert_eq!(m.el, EM); m.fim(); m.bs(); assert_eq!(m.el, EM - 1);
    }
    #[test] fn historico() {
        let mut m = Term::novo(); for c in ["um", "dois", "tres"] { digita(&mut m, c); m.enviar(); }
        digita(&mut m, "novo"); m.cima(); assert_eq!(&m.ent[..m.el], b"tres"); m.cima(); m.cima(); assert_eq!(&m.ent[..m.el], b"um"); m.cima(); assert_eq!(&m.ent[..m.el], b"um");
        m.baixo(); assert_eq!(&m.ent[..m.el], b"dois"); m.baixo(); m.baixo(); assert_eq!(&m.ent[..m.el], b"novo"); m.baixo(); assert_eq!(&m.ent[..m.el], b"novo");
        digita(&mut m, "x"); m.enviar(); digita(&mut m, "novox"); m.enviar(); m.cima(); m.cima(); assert_eq!(&m.ent[..m.el], b"tres"); // repetido seguido nao duplica: novox so 1 vez
        let mut m = Term::novo(); for k in 0..40 { digita(&mut m, &format!("c{k}")); m.enviar(); } for _ in 0..30 { m.cima() } assert_eq!(&m.ent[..m.el], b"c24");
    }
    #[test] fn quebra_e_rolagem() {
        let mut m = Term::novo(); m.escrever(&[b'x'; 100]); m.escrever(b"\n"); for k in 0..30 { m.escrever(format!("L{k}\n").as_bytes()) }
        let (v, c) = tudo(&m, 40, 8); assert_eq!(v.len(), 8); assert_eq!(v[7], "live@ferrix:~$ "); assert_eq!(c, Some((7, 15)));
        m.rolar(5); let (v2, c2) = tudo(&m, 40, 8); assert_eq!(v2.len(), 8); assert_eq!(v2[7], "L25"); assert_eq!(c2, None);
        m.rolar(10_000); let (v3, _) = tudo(&m, 40, 8); assert_eq!(v3[0].len(), 40); assert_eq!(m.rol, m.maxrol.get()); // topo: 100 x quebrado em 40+40+20
        m.rolar(-10_000); assert_eq!(m.rol, 0);
        let (v, _) = tudo(&m, 200, 100); assert_eq!(v[0].len(), TC.min(100)); // janela larga: sem quebra
        // entrada longa quebra e o cursor acompanha
        let mut m = Term::novo(); digita(&mut m, &"a".repeat(60)); let (v, c) = tudo(&m, 40, 5); assert_eq!(v.len(), 2); assert_eq!(c, Some((1, 35)));
    }
    #[test] fn utf8_e_prompt() {
        let mut m = Term::novo(); m.escrever("a\u{e7}\u{e3}o \u{c9}\u{1f600}x\n".as_bytes()); assert_eq!(tudo(&m, 80, 3).0[0], "acao E?x"); assert_eq!(LAT.len(), 64);
        m.def_prompt(true, b"/root/src"); assert_eq!(&m.prompt[..m.pl], b"root@ferrix:~/src# "); assert_eq!(&m.prompt[..m.pu], b"root@ferrix");
        m.def_prompt(false, b"/etc"); assert_eq!(&m.prompt[..m.pl], b"live@ferrix:/etc$ "); m.def_prompt(false, b"/home/live"); assert_eq!(&m.prompt[..m.pl], b"live@ferrix:~$ ");
        m.def_prompt(false, b"/mnt/um/dois/tres/quatro/cinco/seis/sete/oito/nove"); assert!(m.pl <= PM && m.prompt[..m.pl].starts_with(b"live@ferrix:..."));
    }
    #[test] fn tab() {
        let mut m = Term::novo(); digita(&mut m, "ca"); let (i, p) = m.palavra(); assert_eq!((i, p), (0, true));
        m.completa(i, &[b"cat"]); assert_eq!(&m.ent[..m.el], b"cat "); m.fim(); digita(&mut m, "/et"); let (i, p) = m.palavra(); assert_eq!((i, p), (4, false));
        m.completa(i, &[b"/etc/"]); assert_eq!(&m.ent[..m.el], b"cat /etc/"); // pasta: sem espaco
        let mut m = Term::novo(); digita(&mut m, "ec x"); m.home(); m.dir(); m.dir(); let (i, _) = m.palavra(); m.completa(i, &[b"echo"]); assert_eq!(&m.ent[..m.el], b"echo x"); assert_eq!(m.cur, 5);
        let mut m = Term::novo(); digita(&mut m, "p"); m.completa(0, &[b"ping", b"pkg", b"ps"]); assert_eq!(&m.ent[..m.el], b"p"); // sem prefixo comum maior: lista
        let (v, _) = tudo(&m, 80, 6); assert!(v.iter().any(|l| l.contains("ping  pkg  ps"))); digita(&mut m, "i"); m.completa(0, &[b"ping", b"pingx"]); assert_eq!(&m.ent[..m.el], b"ping");
        assert!(COMANDOS.contains(&"cd") && COMANDOS.contains(&"ls") || COMANDOS.contains(&"cd"));
    }
}
