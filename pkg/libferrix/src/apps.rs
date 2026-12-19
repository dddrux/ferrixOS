//! Logica dos apps do rdesk (pura, testavel no PC): teclado, hora, bandeja, Calculadora, Notas, Terminal, Arquivos.

const L1: &[u8] = b"1234567890-="; const L1S: &[u8] = b"!@#$%^&*()_+"; // codigos 2..=13
const L2: &[u8] = b"qwertyuiop[]"; const L2S: &[u8] = b"QWERTYUIOP{}"; // 16..=27
const L3: &[u8] = b"asdfghjkl;'`"; const L3S: &[u8] = b"ASDFGHJKL:\"~"; // 30..=41
const L4: &[u8] = b"\\zxcvbnm,./"; const L4S: &[u8] = b"|ZXCVBNM<>?"; // 43..=53

/// Tecla evdev (layout US) -> ASCII. 8 = backspace, 9 = tab, 10 = enter, 27 = esc. Teclado numerico incluido.
pub fn tecla(cd: u16, shift: bool) -> Option<u8> {
    let t = |base: u16, n: &[u8], s: &[u8]| -> Option<u8> { let k = (cd - base) as usize; Some(if shift { s[k] } else { n[k] }) };
    match cd {
        2..=13 => t(2, L1, L1S), 16..=27 => t(16, L2, L2S), 30..=41 => t(30, L3, L3S), 43..=53 => t(43, L4, L4S),
        57 => Some(b' '), 28 | 96 => Some(10), 14 => Some(8), 15 => Some(9), 1 => Some(27),
        71..=73 => Some(b"789"[(cd - 71) as usize]), 75..=77 => Some(b"456"[(cd - 75) as usize]), 79..=81 => Some(b"123"[(cd - 79) as usize]),
        82 => Some(b'0'), 83 => Some(b'.'), 74 => Some(b'-'), 78 => Some(b'+'), 55 => Some(b'*'), 98 => Some(b'/'),
        _ => None,
    }
}

/// (hora, minuto, segundo) de um instante em segundos desde 1970 (a hora que o RTC do Ferrix informa).
/// (dia, mes, ano) de um instante em segundos desde 1970 (algoritmo civil_from_days).
pub fn data(epoch: u32) -> (u32, u32, u32) {
    let z = (epoch / 86400) as i64 + 719468; let era = z / 146097; let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let d = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (d as u32, m as u32, (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as u32)
}
pub fn hora(epoch: u32) -> (u32, u32, u32) { let s = epoch % 86400; (s / 3600, s % 3600 / 60, s % 60) }
pub fn hhmm(epoch: u32, o: &mut [u8; 5]) {
    let (h, m, _) = hora(epoch);
    *o = [b'0' + (h / 10) as u8, b'0' + (h % 10) as u8, b':', b'0' + (m / 10) as u8, b'0' + (m % 10) as u8];
}

/// Dados do painel: Wi-Fi (/proc/wifi) e volume (/proc/volume).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bandeja { pub wifi: u8, pub ssid: [u8; 16], pub sl: usize, pub vol: u8, pub mudo: bool } // wifi: 0 sem conexao, 1 conectando, 2 conectado
impl Bandeja {
    pub const fn nova() -> Bandeja { Bandeja { wifi: 0, ssid: [0; 16], sl: 0, vol: 0, mudo: false } }
    /// `b` = conteudo de /proc/wifi ("state up\nssid X\nip ...").
    pub fn ler_wifi(&mut self, b: &[u8]) {
        self.wifi = 0; self.sl = 0;
        for l in b.split(|&c| c == b'\n') {
            if let Some(v) = l.strip_prefix(b"state ") { self.wifi = match v { b"up" => 2, b"conn" | b"scan" => 1, _ => 0 } }
            else if let Some(v) = l.strip_prefix(b"ssid ") {
                let n = v.len().min(16); self.sl = n;
                for k in 0..n { self.ssid[k] = if v[k].is_ascii_graphic() || v[k] == b' ' { v[k] } else { b'?' } }
            }
        }
    }
    /// `b` = conteudo de /proc/volume ("vol 70\nmute 0").
    pub fn ler_vol(&mut self, b: &[u8]) {
        for l in b.split(|&c| c == b'\n') {
            if let Some(v) = l.strip_prefix(b"vol ") { let mut n = 0u32; for &c in v { if c.is_ascii_digit() { n = (n * 10 + (c - b'0') as u32).min(100) } } self.vol = n as u8 }
            else if let Some(v) = l.strip_prefix(b"mute ") { self.mudo = v.first() == Some(&b'1') }
        }
    }
    pub fn wifi_txt(&self, o: &mut [u8; 20]) -> usize {
        let (a, b): (&[u8], &[u8]) = match self.wifi { 2 => (b"Wi-Fi: ", &self.ssid[..self.sl.min(8)]), 1 => (b"Wi-Fi: ...", b""), _ => (b"Wi-Fi: off", b"") };
        o[..a.len()].copy_from_slice(a); o[a.len()..a.len() + b.len()].copy_from_slice(b); a.len() + b.len()
    }
    pub fn vol_txt(&self, o: &mut [u8; 10]) -> usize {
        if self.mudo { o[..8].copy_from_slice(b"Vol mudo"); return 8 }
        o[..4].copy_from_slice(b"Vol "); let (mut n, v) = (4, self.vol as u32);
        if v >= 100 { o[n..n + 3].copy_from_slice(b"100"); n += 3 } else { if v >= 10 { o[n] = b'0' + (v / 10) as u8; n += 1 } o[n] = b'0' + (v % 10) as u8; n += 1 }
        o[n] = b'%'; n + 1
    }
}

// ---------------------------------------------------------------- Calculadora (ponto fixo, 3 casas)
pub const CALC: [[u8; 4]; 5] = [*b"C</*", *b"789-", *b"456+", *b"123=", *b"0.  "];
/// Tecla sob (x,y), relativos a area cliente de tamanho w x h (visor de 36 px no topo); a grade so existe se h >= 130.
pub fn calc_cell(x: i32, y: i32, w: i32, h: i32) -> Option<u8> {
    if h < 130 || x < 0 || y < 36 || x >= w || y >= h { return None }
    let (cw, ch) = (w / 4, (h - 36) / 5); if cw == 0 || ch == 0 { return None }
    let (c, r) = ((x / cw) as usize, ((y - 36) / ch) as usize);
    if c < 4 && r < 5 && CALC[r][c] != b' ' { Some(CALC[r][c]) } else { None }
}
#[derive(Clone, Copy)]
pub struct Calc { acc: i64, ent: i64, dec: i8, op: u8, novo: bool, erro: bool } // valores x1000; dec = casas digitadas (-1 sem ponto)
impl Calc {
    pub const fn nova() -> Calc { Calc { acc: 0, ent: 0, dec: -1, op: 0, novo: true, erro: false } }
    fn aplicar(&mut self) {
        let (a, b) = (self.acc, self.ent);
        let r = match self.op { b'+' => a.checked_add(b), b'-' => a.checked_sub(b), b'*' => a.checked_mul(b).map(|v| v / 1000), b'/' if b != 0 => a.checked_mul(1000).map(|v| v / b), b'/' => None, _ => Some(b) };
        match r { Some(v) => self.acc = v, None => { self.erro = true; self.acc = 0 } }
    }
    pub fn tecla(&mut self, c: u8) {
        if self.erro && c != b'c' && c != b'C' { return }
        match c {
            b'0'..=b'9' => {
                let d = (c - b'0') as i64;
                if self.novo { self.ent = 0; self.dec = -1; self.novo = false }
                if self.dec < 0 { if self.ent < 1_000_000_000 { self.ent = self.ent * 10 + d * 1000 } }
                else if self.dec < 3 { self.ent += d * [100, 10, 1][self.dec as usize]; self.dec += 1 }
            }
            b'.' | b',' => { if self.novo { self.ent = 0; self.novo = false; self.dec = -1 } if self.dec < 0 { self.dec = 0 } }
            b'+' | b'-' | b'*' | b'/' => { if self.op == 0 { self.acc = self.ent } else if !self.novo { self.aplicar() } self.ent = self.acc; self.op = c; self.novo = true }
            b'=' | 10 => { if self.op != 0 && !self.novo { self.aplicar() } else if self.op == 0 { self.acc = self.ent } self.ent = self.acc; self.op = 0; self.novo = true }
            8 | b'<' => if !self.novo {
                if self.dec < 0 { self.ent = self.ent / 10 / 1000 * 1000 }
                else if self.dec == 0 { self.dec = -1 }
                else { let u = [100, 10, 1][self.dec as usize - 1] * 10; self.ent = self.ent / u * u; self.dec -= 1 }
            },
            b'c' | b'C' => *self = Calc::nova(),
            _ => {}
        }
    }
    /// Texto do visor; devolve o tamanho.
    pub fn visor(&self, o: &mut [u8; 24]) -> usize {
        if self.erro { o[..4].copy_from_slice(b"Erro"); return 4 }
        let v = self.ent; let (mut n, a) = (0, v.unsigned_abs());
        if v < 0 { o[0] = b'-'; n = 1 }
        let mut t = [0u8; 20]; let (mut k, mut q) = (0, a / 1000);
        loop { t[k] = b'0' + (q % 10) as u8; q /= 10; k += 1; if q == 0 { break } }
        while k > 0 { k -= 1; o[n] = t[k]; n += 1 }
        let fr = (a % 1000) as usize; let f = [b'0' + (fr / 100) as u8, b'0' + (fr / 10 % 10) as u8, b'0' + (fr % 10) as u8];
        let casas = if !self.novo && self.dec >= 0 { Some(self.dec as usize) } else if fr != 0 { Some(if fr % 10 != 0 { 3 } else if fr % 100 != 0 { 2 } else { 1 }) } else { None };
        if let Some(c) = casas { o[n] = b'.'; n += 1; o[n..n + c].copy_from_slice(&f[..c]); n += c }
        n
    }
}

// ---------------------------------------------------------------- Notas
pub const NMAX: usize = 4096;
pub struct Editor { pub b: [u8; NMAX], pub n: usize, pub sujo: bool }
impl Editor {
    pub const fn novo() -> Editor { Editor { b: [0; NMAX], n: 0, sujo: false } }
    pub fn texto(&self) -> &[u8] { &self.b[..self.n] }
    pub fn tecla(&mut self, c: u8) {
        match c {
            8 => if self.n > 0 { self.n -= 1; self.sujo = true },
            9 => for _ in 0..4 { self.por(b' ') },
            10 | 32..=126 => self.por(c),
            _ => {}
        }
    }
    fn por(&mut self, c: u8) { if self.n + 1 < NMAX { self.b[self.n] = c; self.n += 1; self.sujo = true } }
    /// Carrega um arquivo: tudo vira ASCII (o resto vira '?'), sem '\r'.
    pub fn carregar(&mut self, d: &[u8]) {
        self.n = 0;
        for &c in d { if self.n + 1 >= NMAX { break } match c { b'\r' => {} b'\n' => self.por(b'\n'), b'\t' => self.por(b' '), 32..=126 => self.por(c), _ => self.por(b'?') } }
        self.sujo = false;
    }
    /// Chama `f` para cada linha de tela (quebra em `cols` colunas). A ultima linha e a do cursor.
    pub fn quebrar(&self, cols: usize, mut f: impl FnMut(&str)) {
        let cols = cols.max(1);
        for seg in self.texto().split(|&c| c == b'\n') {
            if seg.is_empty() { f(""); continue }
            for p in seg.chunks(cols) { f(core::str::from_utf8(p).unwrap_or("?")) }
        }
    }
}

// ---------------------------------------------------------------- Terminal (linhas do shell do kernel)
pub const PROMPT: &str = "live@ferrix:~$ ";
pub const TC: usize = 96; pub const TL: usize = 48;
pub struct Term { l: [[u8; TC]; TL], ll: [u8; TL], n: usize, esc: u8, pub ent: [u8; 80], pub el: usize }
impl Term {
    pub const fn novo() -> Term { Term { l: [[0; TC]; TL], ll: [0; TL], n: 0, esc: 0, ent: [0; 80], el: 0 } }
    fn nl(&mut self) { self.n += 1; self.ll[self.n % TL] = 0 }
    /// Saida do shell: quebra linha em TC colunas e descarta ESC[...x e controles.
    pub fn escrever(&mut self, d: &[u8]) {
        for &c in d {
            match (self.esc, c) {
                (0, 27) => self.esc = 1, (1, b'[') => self.esc = 2, (1, _) => self.esc = 0,
                (2, 0x40..=0x7e) => self.esc = 0, (2, _) => {}
                (_, 10) => self.nl(), (_, 13) => {}
                _ => {
                    let c = if (32..=126).contains(&c) { c } else if c == 9 { b' ' } else if c < 32 { continue } else { b'?' };
                    if self.ll[self.n % TL] as usize >= TC { self.nl() }
                    let (i, k) = (self.n % TL, self.ll[self.n % TL] as usize); self.l[i][k] = c; self.ll[i] += 1;
                }
            }
        }
    }
    pub fn limpar(&mut self) { self.n = 0; self.ll[0] = 0 }
    /// Teclou `c`; `true` se foi Enter (a linha esta em `ent[..el]`).
    pub fn tecla(&mut self, c: u8) -> bool {
        match c { 10 => return true, 8 => self.el = self.el.saturating_sub(1), 32..=126 => if self.el < 80 { self.ent[self.el] = c; self.el += 1 }, _ => {} }
        false
    }
    /// Passa a linha digitada para o historico (com o prompt) e limpa a entrada.
    pub fn enviar(&mut self) {
        if self.ll[self.n % TL] != 0 { self.nl() }
        let (ent, el) = (self.ent, self.el);
        self.escrever(PROMPT.as_bytes()); self.escrever(&ent[..el]); self.nl(); self.el = 0;
    }
    /// Ultimas `max` linhas do historico, da mais antiga para a mais nova (a linha corrente so se tiver texto).
    pub fn ultimas(&self, max: usize, mut f: impl FnMut(&str)) {
        let fim = if self.ll[self.n % TL] == 0 { self.n } else { self.n + 1 }; // exclusivo
        let tot = fim.min(TL).min(max); if tot == 0 { return }
        for k in fim - tot..fim { let i = k % TL; f(core::str::from_utf8(&self.l[i][..self.ll[i] as usize]).unwrap_or("?")) }
    }
}

// ---------------------------------------------------------------- Arquivos
pub const AN: usize = 64;
pub struct Arq { p: [u8; 96], pl: usize, nome: [[u8; 28]; AN], nl: [u8; AN], pub dir: [bool; AN], pub n: usize, pub topo: usize }
impl Arq {
    pub const fn vazio() -> Arq { Arq { p: [0; 96], pl: 0, nome: [[0; 28]; AN], nl: [0; AN], dir: [false; AN], n: 0, topo: 0 } }
    pub fn ir(&mut self, c: &str) { let l = c.len().min(95); self.p[..l].copy_from_slice(&c.as_bytes()[..l]); self.pl = l; self.limpar() }
    pub fn caminho(&self) -> &str { core::str::from_utf8(&self.p[..self.pl]).unwrap_or("/") }
    pub fn limpar(&mut self) { self.n = 0; self.topo = 0 }
    pub fn subir(&mut self) { let l = self.p[..self.pl].iter().rposition(|&c| c == b'/').unwrap_or(0); self.pl = l.max(1); self.limpar() }
    pub fn adicionar(&mut self, nome: &[u8], dir: bool) {
        if self.n >= AN || nome == b"." || nome == b".." { return }
        let l = nome.len().min(28); self.nome[self.n][..l].copy_from_slice(&nome[..l]); self.nl[self.n] = l as u8; self.dir[self.n] = dir; self.n += 1;
    }
    pub fn nome(&self, j: usize) -> &str { core::str::from_utf8(&self.nome[j][..self.nl[j] as usize]).unwrap_or("?") }
    /// Escreve "caminho/nome\0" de `j` em `o`; devolve o tamanho com o 0, ou 0 se nao couber.
    pub fn caminho_de(&self, j: usize, o: &mut [u8; 128]) -> usize {
        let (a, b) = (&self.p[..self.pl], &self.nome[j][..self.nl[j] as usize]);
        let barra = if a == b"/" { 0 } else { 1 };
        if a.len() + barra + b.len() + 1 > 128 { return 0 }
        o[..a.len()].copy_from_slice(a); if barra == 1 { o[a.len()] = b'/' }
        o[a.len() + barra..a.len() + barra + b.len()].copy_from_slice(b); o[a.len() + barra + b.len()] = 0; a.len() + barra + b.len() + 1
    }
    /// Entra na pasta `j`; `false` se o caminho ficaria longo demais.
    pub fn entrar(&mut self, j: usize) -> bool {
        let mut o = [0u8; 128]; let n = self.caminho_de(j, &mut o);
        if n == 0 || n - 1 > 95 { return false }
        self.p[..n - 1].copy_from_slice(&o[..n - 1]); self.pl = n - 1; self.limpar(); true
    }
}

#[cfg(test)]
mod t {
    use super::*;
    fn calc(s: &str) -> Calc { let mut c = Calc::nova(); for b in s.bytes() { c.tecla(b) } c }
    fn vis(c: &Calc) -> String { let mut o = [0u8; 24]; let n = c.visor(&mut o); String::from_utf8(o[..n].to_vec()).unwrap() }
    #[test] fn teclas() {
        assert_eq!(tecla(30, false), Some(b'a')); assert_eq!(tecla(30, true), Some(b'A')); assert_eq!(tecla(2, true), Some(b'!'));
        assert_eq!(tecla(53, false), Some(b'/')); assert_eq!(tecla(43, false), Some(b'\\')); assert_eq!(tecla(41, true), Some(b'~'));
        assert_eq!(tecla(28, false), Some(10)); assert_eq!(tecla(82, false), Some(b'0')); assert_eq!(tecla(81, false), Some(b'3')); assert_eq!(tecla(60, false), None);
        for cd in 0..=255u16 { let _ = tecla(cd, true); let _ = tecla(cd, false); } // nunca entra em panico
    }
    #[test] fn relogio() { let mut o = [0u8; 5]; hhmm(86400 + 13 * 3600 + 5 * 60 + 9, &mut o); assert_eq!(&o, b"13:05"); assert_eq!(hora(59), (0, 0, 59)); }
    #[test] fn bandeja() {
        let mut b = Bandeja::nova(); b.ler_wifi(b"state up\nssid Casa\nip 192.168.0.5\nap 3 1 Outra\n"); b.ler_vol(b"vol 70\nmute 0\n");
        let (mut w, mut v) = ([0u8; 20], [0u8; 10]); let (nw, nv) = (b.wifi_txt(&mut w), b.vol_txt(&mut v));
        assert_eq!(&w[..nw], b"Wi-Fi: Casa"); assert_eq!(&v[..nv], b"Vol 70%");
        b.ler_wifi(b"state down\nssid \n"); b.ler_vol(b"vol 100\nmute 1\n");
        let (nw, nv) = (b.wifi_txt(&mut w), b.vol_txt(&mut v)); assert_eq!(&w[..nw], b"Wi-Fi: off"); assert_eq!(&v[..nv], b"Vol mudo");
        b.ler_vol(b"vol 100\nmute 0\n"); let nv = b.vol_txt(&mut v); assert_eq!(&v[..nv], b"Vol 100%");
        b.ler_wifi(b"state up\nssid longonomedarede12345\n"); let nw = b.wifi_txt(&mut w); assert_eq!(&w[..nw], b"Wi-Fi: longonom");
    }
    #[test] fn calculadora() {
        assert_eq!(vis(&calc("12+30=")), "42"); assert_eq!(vis(&calc("1/3=")), "0.333"); assert_eq!(vis(&calc("7/0=")), "Erro");
        assert_eq!(vis(&calc("1.5*2=")), "3"); assert_eq!(vis(&calc("5-8=")), "-3"); assert_eq!(vis(&calc("2+3*4=")), "20"); // esquerda para a direita
        assert_eq!(vis(&calc("5.")), "5."); assert_eq!(vis(&calc("5.25")), "5.25"); assert_eq!(vis(&calc("123<<")), "1");
        assert_eq!(vis(&calc("1.25<")), "1.2"); assert_eq!(vis(&calc("9*9=C")), "0"); assert_eq!(vis(&calc("5+=")), "5"); assert_eq!(vis(&calc("2+2=+3=")), "7");
        assert_eq!(vis(&calc("7/0=C8")), "8");
        let mut c = Calc::nova(); for _ in 0..30 { c.tecla(b'9') } for _ in 0..5 { c.tecla(b'*'); c.tecla(b'9') } c.tecla(b'='); let _ = vis(&c); // estouro nao da panico
        assert_eq!(calc_cell(5, 40, 200, 200), Some(b'C')); assert_eq!(calc_cell(195, 40, 200, 200), Some(b'*')); assert_eq!(calc_cell(5, 10, 200, 200), None);
        assert_eq!(calc_cell(150, 195, 200, 200), None); assert_eq!(calc_cell(5, 40, 200, 100), None);
    }
    #[test] fn notas() {
        let mut e = Editor::novo(); for c in b"ola\nmundo" { e.tecla(*c) } e.tecla(8); assert_eq!(e.texto(), b"ola\nmund");
        let mut v = Vec::new(); e.quebrar(3, |s| v.push(s.to_string())); assert_eq!(v, ["ola", "mun", "d"]);
        e.carregar(b"a\r\n\xc3\xa9\tb\n"); assert_eq!(e.texto(), b"a\n?? b\n"); let mut n = 0; e.quebrar(10, |_| n += 1); assert_eq!(n, 3);
        for _ in 0..NMAX * 2 { e.tecla(b'x') } assert!(e.n < NMAX);
    }
    #[test] fn terminal() {
        let mut m = Term::novo(); for c in b"ls" { assert!(!m.tecla(*c)) } assert!(m.tecla(10)); m.enviar();
        m.escrever(b"\x1b[31mvermelho\x1b[0m\nB"); m.enviar();
        let mut v = Vec::new(); m.ultimas(10, |s| v.push(s.to_string()));
        assert_eq!(v, ["live@ferrix:~$ ls", "vermelho", "B", "live@ferrix:~$ "]);
        m.escrever(&[b'x'; 200]); let mut n = 0; m.ultimas(100, |_| n += 1); assert!(n >= 3);
        for _ in 0..500 { m.escrever(b"linha\n") } let mut n = 0; m.ultimas(100, |_| n += 1); assert_eq!(n, TL);
        m.limpar(); let mut n = 0; m.ultimas(5, |_| n += 1); assert_eq!(n, 0);
    }
    #[test] fn arquivos() {
        let mut a = Arq::vazio(); a.ir("/home/live"); a.adicionar(b".", true); a.adicionar(b"docs", true); a.adicionar(b"x.txt", false);
        assert_eq!(a.n, 2); assert_eq!(a.nome(0), "docs"); let mut o = [0u8; 128]; let n = a.caminho_de(1, &mut o); assert_eq!(&o[..n], b"/home/live/x.txt\0");
        assert!(a.entrar(0)); assert_eq!(a.caminho(), "/home/live/docs"); assert_eq!(a.n, 0);
        a.subir(); assert_eq!(a.caminho(), "/home/live"); a.subir(); a.subir(); assert_eq!(a.caminho(), "/"); a.subir(); assert_eq!(a.caminho(), "/");
        a.adicionar(b"bin", true); assert!(a.entrar(0)); assert_eq!(a.caminho(), "/bin");
    }
}
