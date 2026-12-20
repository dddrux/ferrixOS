//! App Arquivos (estilo Nautilus). Logica pura e operacoes de arquivo (trait `Io`) testaveis no PC; interface `Aplicativo` do rdesk so em x86.
//! Mouse: clique seleciona (Ctrl alterna, Shift faixa), DUPLO clique abre, botao direito = menu de contexto.
//! Teclas: Enter abre, F2 renomeia, Del lixeira, Shift+Del apaga, Ctrl+C/X/V/A/H/L/Shift+N, Ctrl+1/2 grade/lista, Ctrl+Setas historico, F5 atualiza.
#![cfg_attr(not(test), no_std)]
use core::cmp::Ordering;

pub const AN: usize = 256; // itens por pasta
pub const NM: usize = 64; // bytes de um nome
pub const LIXO: &[u8] = b"/home/live/.Trash";

// ---------------------------------------------------------------- lista da pasta atual
pub struct Arq { p: [u8; 96], pl: usize, nome: [[u8; NM]; AN], nl: [u8; AN], pub dir: [bool; AN], pub tam: [u32; AN], pub sel: [bool; AN], pub n: usize, pub topo: usize }
impl Arq {
    pub const fn vazio() -> Arq { Arq { p: [0; 96], pl: 0, nome: [[0; NM]; AN], nl: [0; AN], dir: [false; AN], tam: [0; AN], sel: [false; AN], n: 0, topo: 0 } }
    pub fn ir(&mut self, c: &str) { let l = c.len().min(95); self.p[..l].copy_from_slice(&c.as_bytes()[..l]); if l == 0 { self.p[0] = b'/'; self.pl = 1 } else { self.pl = l } self.limpar() }
    pub fn caminho(&self) -> &str { core::str::from_utf8(&self.p[..self.pl]).unwrap_or("/") }
    pub fn limpar(&mut self) { self.n = 0; self.topo = 0 }
    pub fn subir(&mut self) { let l = self.p[..self.pl].iter().rposition(|&c| c == b'/').unwrap_or(0); self.pl = l.max(1); self.limpar() }
    pub fn adicionar(&mut self, nome: &[u8], dir: bool) { self.adicionar_t(nome, dir, 0) }
    pub fn adicionar_t(&mut self, nome: &[u8], dir: bool, tam: u32) {
        if self.n >= AN || nome.is_empty() || nome.len() > NM || nome == b"." || nome == b".." { return }
        let n = self.n; self.nome[n][..nome.len()].copy_from_slice(nome); self.nl[n] = nome.len() as u8; self.dir[n] = dir; self.tam[n] = tam; self.sel[n] = false; self.n += 1;
    }
    pub fn nome_b(&self, j: usize) -> &[u8] { &self.nome[j][..self.nl[j] as usize] }
    pub fn nome(&self, j: usize) -> &str { core::str::from_utf8(self.nome_b(j)).unwrap_or("?") }
    /// Escreve "caminho/nome\0" de `j` em `o`; devolve o tamanho com o 0, ou 0 se nao couber.
    pub fn caminho_de(&self, j: usize, o: &mut [u8; 128]) -> usize { juntar(&self.p[..self.pl], self.nome_b(j), o) }
    /// Entra na pasta `j`; `false` se o caminho ficaria longo demais.
    pub fn entrar(&mut self, j: usize) -> bool {
        let mut o = [0u8; 128]; let n = self.caminho_de(j, &mut o);
        if n == 0 || n - 1 > 95 { return false }
        self.p[..n - 1].copy_from_slice(&o[..n - 1]); self.pl = n - 1; self.limpar(); true
    }
    /// Pastas primeiro, depois por nome sem diferenciar maiusculas.
    pub fn ordenar(&mut self) {
        for i in 1..self.n { let mut j = i; while j > 0 && self.antes(j, j - 1) { self.troca(j, j - 1); j -= 1 } }
    }
    fn antes(&self, a: usize, b: usize) -> bool { if self.dir[a] != self.dir[b] { self.dir[a] } else { cmp_nome(self.nome_b(a), self.nome_b(b)) == Ordering::Less } }
    fn troca(&mut self, a: usize, b: usize) { self.nome.swap(a, b); self.nl.swap(a, b); self.dir.swap(a, b); self.tam.swap(a, b); self.sel.swap(a, b) }
    pub fn n_sel(&self) -> usize { self.sel[..self.n].iter().filter(|&&s| s).count() }
    pub fn soma_sel(&self) -> u32 { (0..self.n).filter(|&j| self.sel[j] && !self.dir[j]).fold(0u32, |a, j| a.saturating_add(self.tam[j])) }
    pub fn primeiro(&self) -> Option<usize> { (0..self.n).find(|&j| self.sel[j]) }
    pub fn so(&mut self, i: usize) { for j in 0..self.n { self.sel[j] = j == i } }
    pub fn nenhum(&mut self) { for j in 0..self.n { self.sel[j] = false } }
    pub fn tudo(&mut self) { for j in 0..self.n { self.sel[j] = true } }
    pub fn faixa(&mut self, a: usize, b: usize) { let (a, b) = (a.min(b), a.max(b)); for j in 0..self.n { self.sel[j] = j >= a && j <= b } }
    pub fn achar(&self, nome: &[u8]) -> Option<usize> { (0..self.n).find(|&j| self.nome_b(j) == nome) }
    /// Proximo item (depois de `de`, dando a volta) cujo nome comeca com `c`.
    pub fn comeca(&self, de: usize, c: u8) -> Option<usize> { (1..=self.n).map(|k| (de + k) % self.n).find(|&j| self.nome_b(j).first().map_or(false, |x| x.eq_ignore_ascii_case(&c))) }
}
pub fn cmp_nome(a: &[u8], b: &[u8]) -> Ordering {
    for (x, y) in a.iter().zip(b) { let (x, y) = (x.to_ascii_lowercase(), y.to_ascii_lowercase()); if x != y { return x.cmp(&y) } }
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

// ---------------------------------------------------------------- caminhos e textos
pub fn sem_nul(p: &[u8]) -> &[u8] { match p.iter().position(|&c| c == 0) { Some(i) => &p[..i], None => p } }
/// "dir/nome\0" em `o` (dir sem 0 final); devolve o tamanho com o 0, ou 0 se nao couber em 128.
pub fn juntar(dir: &[u8], nome: &[u8], o: &mut [u8; 128]) -> usize {
    let barra = if dir == b"/" { 0 } else { 1 };
    if dir.len() + barra + nome.len() + 1 > 128 { return 0 }
    o[..dir.len()].copy_from_slice(dir); if barra == 1 { o[dir.len()] = b'/' }
    let k = dir.len() + barra; o[k..k + nome.len()].copy_from_slice(nome); o[k + nome.len()] = 0; k + nome.len() + 1
}
pub fn base(p: &[u8]) -> &[u8] { let p = sem_nul(p); match p.iter().rposition(|&c| c == b'/') { Some(i) => &p[i + 1..], None => p } }
pub fn pai(p: &[u8]) -> &[u8] { let p = sem_nul(p); match p.iter().rposition(|&c| c == b'/') { Some(0) => &p[..1], Some(i) => &p[..i], None => p } }
/// `para` e a propria `de` ou esta dentro dela (usado para nao copiar uma pasta para dentro de si mesma).
pub fn dentro(de: &[u8], para: &[u8]) -> bool { let (de, para) = (sem_nul(de), sem_nul(para)); para.starts_with(de) && (para.len() == de.len() || de == b"/" || para[de.len()] == b'/') }
/// Tamanho do trecho do caminho `p` que termina no segmento que contem a coluna `col` (migalhas clicaveis).
pub fn prefixo(p: &[u8], col: usize) -> usize { let col = col.min(p.len()); match p[col..].iter().position(|&c| c == b'/') { Some(k) => (col + k).max(1), None => p.len() } }
fn poe(o: &mut [u8], l: &mut usize, s: &[u8]) { for &c in s { if *l < o.len() { o[*l] = c; *l += 1 } } }
fn num(o: &mut [u8], l: &mut usize, mut v: u32) { let mut t = [0u8; 10]; let mut k = 0; loop { t[k] = b'0' + (v % 10) as u8; k += 1; v /= 10; if v == 0 { break } } while k > 0 { k -= 1; poe(o, l, &t[k..k + 1]) } }
/// "foto.png" -> "foto (copia).png"; k >= 2 -> "foto (copia 2).png". Ponto inicial (".rc") nao e extensao.
pub fn nome_copia(nome: &[u8], k: u32, o: &mut [u8; NM]) -> usize {
    let pt = nome.iter().rposition(|&c| c == b'.').filter(|&i| i > 0).unwrap_or(nome.len()); let (b, e) = nome.split_at(pt);
    let mut suf = [0u8; 16]; let mut sl = 0; poe(&mut suf, &mut sl, b" (copia"); if k >= 2 { poe(&mut suf, &mut sl, b" "); num(&mut suf, &mut sl, k) } poe(&mut suf, &mut sl, b")");
    let e = &e[..e.len().min(NM / 2)]; let bl = b.len().min(NM - sl - e.len());
    let mut l = 0; poe(o, &mut l, &b[..bl]); poe(o, &mut l, &suf[..sl]); poe(o, &mut l, e); l
}
/// "512 B", "4.5 KB", "1.2 MB", "3.0 GB".
pub fn fmt_tam(n: u32, o: &mut [u8; 12]) -> usize {
    let mut l = 0;
    if n < 1024 { num(o, &mut l, n); poe(o, &mut l, b" B"); return l }
    let (v, un, sh): (u32, &[u8], u32) = if n < 1 << 20 { (n >> 10, b" KB", 10) } else if n < 1 << 30 { (n >> 20, b" MB", 20) } else { (n >> 30, b" GB", 30) };
    let d = ((n & ((1u32 << sh) - 1)) as u64 * 10 >> sh) as u32; num(o, &mut l, v); poe(o, &mut l, b"."); num(o, &mut l, d); poe(o, &mut l, un); l
}
/// "12 itens, 2 selecionados (3.4 KB)".
pub fn resumo(n: usize, ns: usize, soma: u32, o: &mut [u8; 64]) -> usize {
    let mut l = 0; num(o, &mut l, n as u32); poe(o, &mut l, if n == 1 { &b" item"[..] } else { &b" itens"[..] });
    if ns > 0 {
        poe(o, &mut l, b", "); num(o, &mut l, ns as u32); poe(o, &mut l, if ns == 1 { &b" selecionado"[..] } else { &b" selecionados"[..] });
        if soma > 0 { let mut f = [0u8; 12]; let k = fmt_tam(soma, &mut f); poe(o, &mut l, b" ("); poe(o, &mut l, &f[..k]); poe(o, &mut l, b")") }
    }
    l
}
fn ext(n: &[u8]) -> &[u8] { match n.iter().rposition(|&c| c == b'.') { Some(i) if i > 0 => &n[i + 1..], _ => &[] } }
pub fn tipo(n: &[u8], dir: bool) -> &'static str {
    if dir { return "Pasta" } let e = ext(n); let eq = |s: &str| e.eq_ignore_ascii_case(s.as_bytes());
    if eq("gba") { "ROM GBA" } else if eq("jar") { "Java ME" } else if libferrix::imagem::eh_imagem(n) { "Imagem" } else if eq("epe") { "Pacote" } else if eq("desktop") { "Atalho" }
    else if ["txt", "md", "c", "h", "rs", "sh", "toml", "conf", "log", "ini"].iter().any(|x| eq(x)) { "Texto" } else { "Arquivo" }
}
pub fn icone_de(n: &[u8], dir: bool) -> u8 {
    use libferrix::oxygen_ids as o;
    match tipo(n, dir) { "Pasta" => o::PASTA, "ROM GBA" => o::GBA, "Java ME" => o::J2ME, "Imagem" => o::FOTOS, "Texto" => o::NOTAS, "Atalho" => o::APP, _ => o::ARQUIVO }
}
/// Duplo clique: mesmo item em ate 600 ms.
pub fn duplo(ult: (usize, u32), i: usize, agora: u32) -> bool { ult.0 == i && agora.wrapping_sub(ult.1) <= 600 }

// ---------------------------------------------------------------- geometria (area cliente da janela)
pub const TB: i32 = 30; // barra de ferramentas
pub const SB: i32 = 140; // barra lateral
pub const ST: i32 = 18; // status
pub const HL: i32 = 18; // cabecalho da lista
pub const GW: i32 = 88; pub const GH: i32 = 76; pub const LH: i32 = 20; // celulas: grade (largura, altura) e altura da linha da lista
/// (colunas, largura, altura) da celula; `w` = largura da area de itens.
pub fn celula(grade: bool, w: i32) -> (usize, i32, i32) { if grade { ((w / GW).max(1) as usize, GW, GH) } else { (1, w.max(1), LH) } }
/// Item sob (x, y), relativos ao canto da area de itens (abaixo do cabecalho); `topo` = 1a linha visivel.
pub fn item_em(grade: bool, w: i32, topo: usize, n: usize, x: i32, y: i32) -> Option<usize> {
    if x < 0 || y < 0 { return None } let (c, cw, ch) = celula(grade, w); let col = (x / cw) as usize; if col >= c { return None }
    let i = (topo + (y / ch) as usize) * c + col; if i < n { Some(i) } else { None }
}
pub fn linhas(grade: bool, w: i32, n: usize) -> usize { let c = celula(grade, w).0; (n + c - 1) / c }
pub fn topo_ok(topo: usize, lin: usize, vis: usize) -> usize { topo.min(lin.saturating_sub(vis)) }
/// Menor rolagem que deixa a linha do item `i` visivel.
pub fn mostrar(topo: usize, i: usize, c: usize, vis: usize) -> usize { let l = i / c.max(1); if l < topo { l } else if vis > 0 && l >= topo + vis { l + 1 - vis } else { topo } }
/// Linha (relativa ao topo da barra lateral) de cada entrada: 0..8 lugares, 8 = "/", 9.. = dispositivos em /mnt.
pub fn lat_y(k: usize) -> i32 { if k < 8 { 22 + 20 * k as i32 } else { 206 + 20 * (k as i32 - 8) } }
pub fn lat_em(y: i32, nd: usize) -> Option<usize> { (0..9 + nd).find(|&k| y >= lat_y(k) && y < lat_y(k) + 20) }

// ---------------------------------------------------------------- historico e edicao de texto
pub struct Pilha { v: [[u8; 96]; 8], l: [u8; 8], n: usize }
impl Pilha {
    pub const fn nova() -> Pilha { Pilha { v: [[0; 96]; 8], l: [0; 8], n: 0 } }
    pub fn vazia(&self) -> bool { self.n == 0 }
    pub fn limpar(&mut self) { self.n = 0 }
    pub fn por(&mut self, c: &str) {
        if self.n == 8 { for k in 1..8 { self.v[k - 1] = self.v[k]; self.l[k - 1] = self.l[k] } self.n = 7 }
        let l = c.len().min(95); self.v[self.n][..l].copy_from_slice(&c.as_bytes()[..l]); self.l[self.n] = l as u8; self.n += 1
    }
    pub fn tirar(&mut self, o: &mut [u8; 96]) -> usize { if self.n == 0 { return 0 } self.n -= 1; *o = self.v[self.n]; self.l[self.n] as usize }
}
#[derive(Clone, Copy)]
pub struct Ed { b: [u8; 96], pub l: usize, pub c: usize, max: usize }
impl Ed {
    pub fn com(t: &[u8], max: usize) -> Ed { let mut e = Ed { b: [0; 96], l: 0, c: 0, max: max.min(95) }; let n = t.len().min(e.max); e.b[..n].copy_from_slice(&t[..n]); e.l = n; e.c = n; e }
    pub fn txt(&self) -> &[u8] { &self.b[..self.l] }
    pub fn inserir(&mut self, ch: u8) -> bool { if self.l >= self.max { return false } let c = self.c; self.b.copy_within(c..self.l, c + 1); self.b[c] = ch; self.l += 1; self.c += 1; true }
    pub fn backspace(&mut self) { if self.c == 0 { return } let c = self.c; self.b.copy_within(c..self.l, c - 1); self.l -= 1; self.c -= 1 }
    pub fn delete(&mut self) { if self.c >= self.l { return } let c = self.c; self.b.copy_within(c + 1..self.l, c); self.l -= 1 }
    pub fn esq(&mut self) { self.c = self.c.saturating_sub(1) }
    pub fn dir(&mut self) { self.c = (self.c + 1).min(self.l) }
    pub fn inicio(&mut self) { self.c = 0 }
    pub fn fim(&mut self) { self.c = self.l }
}

// ---------------------------------------------------------------- menu de contexto (logica pura)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ac { Abrir, Com, ComN(u8), Recortar, Copiar, Colar, Renomear, Lixeira, Apagar, NovaPasta, NovoArq, Tudo, Ocultos, Atualizar, Esvaziar }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mk { Item, Fundo, Com }
pub struct Cx { pub nsel: usize, pub arq1: bool, pub lixo: bool, pub clip: bool }
pub const MW: i32 = 236; pub const MIH: i32 = 20;
/// Preenche os itens (acao, habilitado) do menu `k`; devolve quantos.
pub fn menu_itens(k: Mk, c: &Cx, o: &mut [(Ac, bool); 10]) -> usize {
    let mut n = 0; let mut p = |a: Ac, on: bool| { o[n] = (a, on); n += 1 };
    match k {
        Mk::Item => { p(Ac::Abrir, true); if c.arq1 { p(Ac::Com, true) } p(Ac::Recortar, true); p(Ac::Copiar, true); p(Ac::Renomear, c.nsel == 1); if !c.lixo { p(Ac::Lixeira, true) } p(Ac::Apagar, true) }
        Mk::Fundo => { p(Ac::NovaPasta, true); p(Ac::NovoArq, true); p(Ac::Colar, c.clip); p(Ac::Tudo, true); p(Ac::Ocultos, true); p(Ac::Atualizar, true); if c.lixo { p(Ac::Esvaziar, true) } }
        Mk::Com => for i in 0..4 { p(Ac::ComN(i), true) },
    }
    n
}
/// (texto, atalho)
pub fn rotulo(a: Ac) -> (&'static str, &'static str) {
    match a {
        Ac::Abrir => ("Abrir", "Enter"), Ac::Com => ("Abrir com...", ">"), Ac::Recortar => ("Recortar", "Ctrl+X"), Ac::Copiar => ("Copiar", "Ctrl+C"), Ac::Colar => ("Colar", "Ctrl+V"),
        Ac::Renomear => ("Renomear", "F2"), Ac::Lixeira => ("Mover p/ Lixeira", "Del"), Ac::Apagar => ("Apagar de vez", "Shift+Del"), Ac::NovaPasta => ("Nova pasta", "Ctrl+Shift+N"),
        Ac::NovoArq => ("Novo arquivo de texto", ""), Ac::Tudo => ("Selecionar tudo", "Ctrl+A"), Ac::Ocultos => ("Mostrar ocultos", "Ctrl+H"), Ac::Atualizar => ("Atualizar", "F5"),
        Ac::Esvaziar => ("Esvaziar Lixeira", ""), Ac::ComN(k) => (["Notas (texto)", "Fotos", "GBA", "J2ME"][(k & 3) as usize], ""),
    }
}
/// Posicao do menu com `n` itens aberto por clique em (rx, ry): sempre dentro de cw x ch.
pub fn menu_pos(rx: i32, ry: i32, n: usize, cw: i32, ch: i32) -> (i32, i32) { (rx.min(cw - MW).max(0), ry.min(ch - (n as i32 * MIH + 4)).max(0)) }
/// Item do menu (aberto em mx, my, com `n` itens) sob (rx, ry); `None` = fora.
pub fn menu_acerto(mx: i32, my: i32, n: usize, rx: i32, ry: i32) -> Option<usize> {
    if rx < mx || rx >= mx + MW || ry < my + 2 || ry >= my + 2 + n as i32 * MIH { None } else { Some(((ry - my - 2) / MIH) as usize) }
}

// ---------------------------------------------------------------- operacoes de arquivo (genericas: Ferrix usa syscalls, os testes usam std::fs). Caminhos terminam em 0.
pub trait Io {
    fn listar(&self, p: &[u8], f: &mut dyn FnMut(&[u8], bool));
    fn existe(&self, p: &[u8]) -> bool;
    fn tamanho(&self, p: &[u8]) -> u32;
    fn copiar_arq(&self, de: &[u8], para: &[u8]) -> bool;
    fn criar(&self, p: &[u8]) -> bool;
    fn mkdir(&self, p: &[u8]) -> bool;
    fn renomear(&self, de: &[u8], para: &[u8]) -> bool;
    fn apagar(&self, p: &[u8]) -> bool;
    fn rmdir(&self, p: &[u8]) -> bool;
    /// Pasta = a listagem devolve alguma entrada (`.` e `..` contam).
    fn eh_dir(&self, p: &[u8]) -> bool { let mut r = false; self.listar(p, &mut |_, _| r = true); r }
}
pub const PROF: u32 = 12;
pub fn copiar_rec<I: Io>(io: &I, de: &[u8], para: &[u8], dir: bool, prof: u32) -> bool {
    if !dir { return io.copiar_arq(de, para) }
    if prof >= PROF || dentro(de, para) || !(io.mkdir(para) || io.eh_dir(para)) { return false }
    let (d0, p0) = (sem_nul(de), sem_nul(para)); let mut ok = true;
    io.listar(de, &mut |n, d| {
        if n == b"." || n == b".." { return }
        let (mut a, mut b) = ([0u8; 128], [0u8; 128]); let (la, lb) = (juntar(d0, n, &mut a), juntar(p0, n, &mut b));
        if la == 0 || lb == 0 || !copiar_rec(io, &a[..la], &b[..lb], d, prof + 1) { ok = false }
    });
    ok
}
pub fn apagar_rec<I: Io>(io: &I, p: &[u8], dir: bool, prof: u32) -> bool {
    if !dir { return io.apagar(p) }
    if prof >= PROF { return false }
    let p0 = sem_nul(p);
    for _ in 0..3 { // lista e apaga; repete se algo sobrou (FAT pode pular entradas ao apagar durante a leitura)
        let (mut resta, mut feito) = (false, false);
        io.listar(p, &mut |n, d| {
            if n == b"." || n == b".." { return } resta = true;
            let mut a = [0u8; 128]; let la = juntar(p0, n, &mut a); if la != 0 && apagar_rec(io, &a[..la], d, prof + 1) { feito = true }
        });
        if !resta || !feito { break }
    }
    io.rmdir(p)
}
/// Move (renomear); entre volumes diferentes cai em copiar + conferir + apagar a origem.
pub fn mover<I: Io>(io: &I, de: &[u8], para: &[u8], dir: bool) -> bool {
    if dentro(de, para) { return false }
    if io.renomear(de, para) { return true }
    if copiar_rec(io, de, para, dir, 0) { apagar_rec(io, de, dir, 0) } else { apagar_rec(io, para, dir, 0); false }
}
/// Caminho livre em `dir` para `nome` ("nome", "nome (copia)", ...) em `o`; tamanho com o 0, ou 0 se nao deu.
pub fn livre<I: Io>(io: &I, dir: &[u8], nome: &[u8], o: &mut [u8; 128]) -> usize {
    let mut n = juntar(dir, nome, o); if n == 0 { return 0 } if !io.existe(&o[..n]) { return n }
    for k in 1..100 { let mut nb = [0u8; NM]; let l = nome_copia(nome, k, &mut nb); n = juntar(dir, &nb[..l], o); if n == 0 { return 0 } if !io.existe(&o[..n]) { return n } }
    0
}
pub const CN: usize = 24;
pub struct Clip { it: [[u8; 128]; CN], il: [u8; CN], pub dir: [bool; CN], pub n: usize, pub corte: bool }
impl Clip {
    pub const fn vazio() -> Clip { Clip { it: [[0; 128]; CN], il: [0; CN], dir: [false; CN], n: 0, corte: false } }
    pub fn limpar(&mut self) { self.n = 0 }
    pub fn por(&mut self, p: &[u8], dir: bool) -> bool { let p = sem_nul(p); if self.n >= CN || p.len() > 127 { return false } let k = self.n; self.it[k][..p.len()].copy_from_slice(p); self.il[k] = p.len() as u8; self.dir[k] = dir; self.n += 1; true }
    pub fn get(&self, k: usize) -> &[u8] { &self.it[k][..self.il[k] as usize] }
}
/// Cola a area de transferencia em `dest` (sem 0). Nome ja existe -> "nome (copia)". Devolve (ok, falhas); `ult` = nome do ultimo item colado.
pub fn colar<I: Io>(io: &I, c: &Clip, dest: &[u8], ult: &mut [u8; NM]) -> (usize, usize) {
    let (mut ok, mut mal) = (0, 0);
    for k in 0..c.n {
        let (src, dir) = (c.get(k), c.dir[k]);
        if c.corte && pai(src) == dest { ok += 1; continue }
        if dir && dentro(src, dest) { mal += 1; continue }
        let (mut z, mut d) = ([0u8; 128], [0u8; 128]); z[..src.len()].copy_from_slice(src);
        let n = livre(io, dest, base(src), &mut d); if n == 0 { mal += 1; continue }
        let r = if c.corte { mover(io, &z[..src.len() + 1], &d[..n], dir) } else { copiar_rec(io, &z[..src.len() + 1], &d[..n], dir, 0) };
        if r { ok += 1; let b = base(&d[..n]); let l = b.len().min(NM); ult[..l].copy_from_slice(&b[..l]); if l < NM { ult[l] = 0 } } else { mal += 1 }
    }
    (ok, mal)
}
/// Manda `src` (com 0) para a Lixeira, sem sobrescrever nada.
pub fn lixeira<I: Io>(io: &I, src: &[u8], dir: bool) -> bool {
    io.mkdir(b"/home/live/.Trash\0"); let mut d = [0u8; 128]; let n = livre(io, LIXO, base(src), &mut d); n != 0 && mover(io, src, &d[..n], dir)
}
/// Cria pasta ou arquivo vazio com nome livre; devolve o tamanho do caminho (com 0) em `o`, ou 0.
pub fn criar_novo<I: Io>(io: &I, dir: &[u8], nome: &[u8], pasta: bool, o: &mut [u8; 128]) -> usize {
    let n = livre(io, dir, nome, o); if n == 0 { return 0 }
    if if pasta { io.mkdir(&o[..n]) } else { io.criar(&o[..n]) } { n } else { 0 }
}
pub fn renomear<I: Io>(io: &I, dir: &[u8], ant: &[u8], novo: &[u8]) -> Result<(), &'static str> {
    if novo.is_empty() || novo == b"." || novo == b".." || novo.contains(&b'/') { return Err("Nome invalido") }
    if novo == ant { return Ok(()) }
    let (mut a, mut b) = ([0u8; 128], [0u8; 128]); let (la, lb) = (juntar(dir, ant, &mut a), juntar(dir, novo, &mut b));
    if la == 0 || lb == 0 { return Err("Nome longo demais") }
    if io.existe(&b[..lb]) { return Err("Ja existe um item com esse nome") }
    if io.renomear(&a[..la], &b[..lb]) { Ok(()) } else { Err("Nao foi possivel renomear") }
}

// ---------------------------------------------------------------- interface grafica (so no Ferrix)
#[cfg(target_arch = "x86")]
pub use ui::Arquivos;
#[cfg(target_arch = "x86")]
mod ui {
    use super::*;
    use core::cell::Cell;
    use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, apps, icones::ids as ic, sys, tela::Tela};

    struct Sys;
    impl Io for Sys {
        fn listar(&self, p: &[u8], f: &mut dyn FnMut(&[u8], bool)) { sys::listar(p, |n, d| f(n, d)) }
        fn existe(&self, p: &[u8]) -> bool { let f = sys::open(p, 0); if f >= 0 { sys::close(f as u32); true } else { false } }
        fn tamanho(&self, p: &[u8]) -> u32 { sys::tamanho(p) }
        fn copiar_arq(&self, de: &[u8], para: &[u8]) -> bool { sys::copiar(de, para) }
        fn criar(&self, p: &[u8]) -> bool { sys::gravar(p, b"", 0x241) }
        fn mkdir(&self, p: &[u8]) -> bool { sys::mkdir(p) == 0 }
        fn renomear(&self, de: &[u8], para: &[u8]) -> bool { sys::renomear(de, para) == 0 }
        fn apagar(&self, p: &[u8]) -> bool { sys::apagar(p) == 0 }
        fn rmdir(&self, p: &[u8]) -> bool { sys::rmdir(p) == 0 }
    }
    static mut CLIP: Clip = Clip::vazio(); // compartilhada entre as janelas do Arquivos
    fn clip() -> &'static mut Clip { unsafe { &mut *core::ptr::addr_of_mut!(CLIP) } }

    const BG: u32 = 0x1b212a; const BAR: u32 = 0x14181e; const LAT: u32 = 0x151a21; const BTN: u32 = 0x222b36; const SEL: u32 = 0x2f4a6b; const TXT: u32 = 0xe0e8f0; const DIM: u32 = 0x8a95a3; const ESC: u32 = 0x0c1016;
    fn rc(t: &mut Tela, x: i32, y: i32, w: i32, h: i32, c: u32) { if w > 0 && h > 0 && x >= 0 && y >= 0 { t.rect(x as usize, y as usize, w as usize, h as usize, c) } }
    fn tx(t: &mut Tela, x: i32, y: i32, s: &str, c: u32) { if x >= 0 && y >= 0 { t.texto(x as usize, y as usize, s, c) } }
    fn ico(t: &mut Tela, id: u8, lado: i32, x: i32, y: i32) { if x >= 0 && y >= 0 { t.icone(id, lado as usize, x as usize, y as usize) } }
    fn st(b: &[u8]) -> &str { core::str::from_utf8(b).unwrap_or("?") }
    /// ate `max` bytes sem cortar um caractere UTF-8 no meio
    fn sn(b: &[u8], max: usize) -> &str { let mut n = b.len().min(max); while n > 0 && n < b.len() && (b[n] & 0xC0) == 0x80 { n -= 1 } st(&b[..n]) }
    fn veu(t: &mut Tela, x: i32, y: i32, w: i32, h: i32) { if w > 0 && h > 0 && x >= 0 && y >= 0 { t.degrade_alfa(x as usize, y as usize, w as usize, h as usize, BTN, BTN, 170) } }

    #[derive(Clone, Copy, PartialEq)]
    enum Modo { Nome, Caminho }
    pub struct Arquivos {
        a: Arq, grade: bool, oc: bool, vo: Pilha, ir: Pilha, ult: (usize, u32), anc: usize, foc: usize,
        menu: Option<(Mk, i32, i32, usize)>, ed: Option<(Modo, usize, Ed)>, conf: u8, msg: [u8; 40], ml: usize,
        dev: [[u8; 20]; 6], nd: usize, dim: Cell<(i32, i32)>,
    }
    impl Arquivos {
        pub fn em(c: &str) -> Self {
            let mut a = Arq::vazio(); a.ir(c);
            let mut s = Arquivos { a, grade: true, oc: false, vo: Pilha::nova(), ir: Pilha::nova(), ult: (usize::MAX, 0), anc: 0, foc: 0, menu: None, ed: None, conf: 0, msg: [0; 40], ml: 0, dev: [[0; 20]; 6], nd: 0, dim: Cell::new((640, 420)) };
            s.listar(); s
        }
        pub fn novo() -> Self { Self::em("/home/live") }
        /// Programa padrao por extensao: .gba/.jar = emulador, imagem = Fotos, o resto = Notas.
        fn padrao(p: [u8; 128]) -> Efeito {
            let n = p.iter().position(|&c| c == 0).unwrap_or(127);
            if n > 4 && (p[n - 4..n].eq_ignore_ascii_case(b".gba") || p[n - 4..n].eq_ignore_ascii_case(b".jar")) { Efeito::AbrirRom(p) }
            else if libferrix::imagem::eh_imagem(&p[..n]) { Efeito::AbrirFoto(p) } else { Efeito::AbrirNotas(p) }
        }
        fn listar(&mut self) {
            let mut p = [0u8; 100]; let c = self.a.caminho().as_bytes(); let l = c.len().min(96); p[..l].copy_from_slice(&c[..l]);
            let oc = self.oc; let a = &mut self.a; a.limpar();
            for quer in [true, false] { sys::listar(&p, |nome, dir| if dir == quer && (oc || nome.first() != Some(&b'.')) { a.adicionar(nome, dir) }); }
            for j in 0..a.n { if !a.dir[j] { let mut o = [0u8; 128]; let n = a.caminho_de(j, &mut o); if n > 0 { a.tam[j] = sys::tamanho(&o[..n]) } } }
            a.ordenar();
            let (dev, nd) = (&mut self.dev, &mut self.nd); *nd = 0;
            sys::listar(b"/mnt\0", |n, d| if d && n != b"." && n != b".." && *nd < 6 && n.len() < 19 { dev[*nd][0] = n.len() as u8; dev[*nd][1..1 + n.len()].copy_from_slice(n); *nd += 1 });
            self.menu = None; self.ed = None; self.conf = 0; self.anc = 0; self.foc = 0; self.fix_topo();
        }
        fn avisa(&mut self, m: &str) { let l = m.len().min(39); self.msg[..l].copy_from_slice(&m.as_bytes()[..l]); self.ml = l }
        fn avisa_n(&mut self, n: usize, suf: &str) { let mut l = 0; let mut b = [0u8; 40]; num(&mut b, &mut l, n as u32); poe(&mut b, &mut l, suf.as_bytes()); self.msg = b; self.ml = l }
        fn cab(&self) -> i32 { if self.grade { 0 } else { HL } }
        fn cols(&self) -> usize { celula(self.grade, self.dim.get().0 - SB).0 }
        fn vis(&self) -> usize { let (_, h) = self.dim.get(); let ch = celula(self.grade, 100).2; ((h - TB - ST - self.cab()) / ch).max(1) as usize }
        fn fix_topo(&mut self) { let lin = linhas(self.grade, self.dim.get().0 - SB, self.a.n); self.a.topo = topo_ok(self.a.topo, lin, self.vis()) }
        fn ver(&mut self, i: usize) { self.a.topo = mostrar(self.a.topo, i, self.cols(), self.vis()) }
        fn na_lixeira(&self) -> bool { dentro(LIXO, self.a.caminho().as_bytes()) }
        fn cx(&self) -> Cx { let ns = self.a.n_sel(); Cx { nsel: ns, arq1: ns == 1 && self.a.primeiro().map_or(false, |j| !self.a.dir[j]), lixo: self.na_lixeira(), clip: clip().n > 0 } }
        fn dir_buf(&self) -> ([u8; 96], usize) { let mut b = [0u8; 96]; let c = self.a.caminho().as_bytes(); b[..c.len()].copy_from_slice(c); (b, c.len()) }

        // ---- navegacao
        fn ir_para(&mut self, c: &str, hist: bool) {
            if hist { self.vo.por(self.a.caminho()); self.ir.limpar() }
            self.a.ir(c); self.ml = 0; self.listar()
        }
        fn subir(&mut self) {
            let (b, l) = self.dir_buf(); if &b[..l] == b"/" { return }
            let q = pai(&b[..l]); let mut o = [0u8; 96]; o[..q.len()].copy_from_slice(q); self.ir_para(st(&o[..q.len()]), true)
        }
        fn voltar(&mut self) { let mut o = [0u8; 96]; let l = self.vo.tirar(&mut o); if l == 0 { return } self.ir.por(self.a.caminho()); self.a.ir(st(&o[..l])); self.ml = 0; self.listar() }
        fn avancar(&mut self) { let mut o = [0u8; 96]; let l = self.ir.tirar(&mut o); if l == 0 { return } self.vo.por(self.a.caminho()); self.a.ir(st(&o[..l])); self.ml = 0; self.listar() }
        fn lat_alvo(&self, k: usize, o: &mut [u8; 96]) -> usize {
            const L: [&str; 8] = ["/home/live", "/home/live/Desktop", "/home/live/Documents", "/home/live/Downloads", "/home/live/Music", "/home/live/Pictures", "/home/live/Videos", "/home/live/.Trash"];
            let mut l = 0;
            if k < 8 { poe(o, &mut l, L[k].as_bytes()) } else if k == 8 { poe(o, &mut l, b"/") } else if k - 9 < self.nd { let d = &self.dev[k - 9]; poe(o, &mut l, b"/mnt/"); poe(o, &mut l, &d[1..1 + d[0] as usize]) }
            l
        }
        fn abrir(&mut self, j: usize) -> Efeito {
            let mut o = [0u8; 128]; let n = self.a.caminho_de(j, &mut o); if n == 0 { return Efeito::Nada }
            if self.a.dir[j] { self.ir_para(st(&o[..n - 1]), true); Efeito::Mudou } else { Self::padrao(o) }
        }

        // ---- comandos
        fn focar_nome(&mut self, nome: &[u8]) -> Option<usize> { let j = self.a.achar(nome)?; self.a.so(j); self.anc = j; self.foc = j; self.ver(j); Some(j) }
        fn iniciar_ren(&mut self, j: usize) { let e = Ed::com(self.a.nome_b(j), NM - 1); self.ed = Some((Modo::Nome, j, e)) }
        fn c_copiar(&mut self, corte: bool) {
            let c = clip(); c.limpar(); c.corte = corte; let mut o = [0u8; 128];
            for j in 0..self.a.n { if self.a.sel[j] { let n = self.a.caminho_de(j, &mut o); if n > 0 { c.por(&o[..n - 1], self.a.dir[j]); } } }
            let k = c.n; if k == 0 { self.avisa("Nada selecionado") } else { self.avisa_n(k, if corte { " item(ns) recortado(s)" } else { " item(ns) copiado(s)" }) }
        }
        fn c_colar(&mut self) {
            if clip().n == 0 { self.avisa("Area de transferencia vazia"); return }
            let (b, l) = self.dir_buf(); let mut ult = [0u8; NM];
            let (ok, mal) = colar(&Sys, clip(), &b[..l], &mut ult); if mal == 0 && clip().corte { clip().limpar() }
            self.listar(); self.focar_nome(sem_nul(&ult));
            if mal > 0 { self.avisa_n(mal, " item(ns) falharam") } else { self.avisa_n(ok, " item(ns) colado(s)") }
        }
        fn c_apagar_sel(&mut self, de_vez: bool) {
            if self.a.n_sel() == 0 { return }
            if de_vez || self.na_lixeira() { self.conf = 1; return }
            let (mut ok, mut mal) = (0, 0); let mut o = [0u8; 128];
            for j in 0..self.a.n { if self.a.sel[j] { let n = self.a.caminho_de(j, &mut o); if n > 0 && lixeira(&Sys, &o[..n], self.a.dir[j]) { ok += 1 } else { mal += 1 } } }
            self.listar(); if mal > 0 { self.avisa("Falha ao mover p/ a Lixeira") } else { self.avisa_n(ok, " item(ns) na Lixeira") }
        }
        fn confirmar(&mut self, k: u8) {
            let mut mal = 0;
            if k == 1 {
                let mut o = [0u8; 128];
                for j in 0..self.a.n { if self.a.sel[j] { let n = self.a.caminho_de(j, &mut o); if n == 0 || !apagar_rec(&Sys, &o[..n], self.a.dir[j], 0) { mal += 1 } } }
            } else {
                Sys.listar(b"/home/live/.Trash\0", &mut |n, d| { if n == b"." || n == b".." { return } let mut a = [0u8; 128]; let l = juntar(LIXO, n, &mut a); if l == 0 || !apagar_rec(&Sys, &a[..l], d, 0) { mal += 1 } });
            }
            self.listar(); if mal > 0 { self.avisa("Alguns itens nao foram apagados") } else { self.avisa("Apagado") }
        }
        fn c_novo(&mut self, pasta: bool) {
            let (b, l) = self.dir_buf(); let mut o = [0u8; 128];
            let n = criar_novo(&Sys, &b[..l], if pasta { b"Nova pasta" } else { b"Novo arquivo.txt" }, pasta, &mut o);
            if n == 0 { self.avisa("Nao foi possivel criar"); return }
            self.listar(); if let Some(j) = self.focar_nome(base(&o[..n])) { self.iniciar_ren(j) }
        }
        fn c_renomear(&mut self) { if self.a.n_sel() == 1 { if let Some(j) = self.a.primeiro() { self.iniciar_ren(j) } } }
        fn fim_ed(&mut self, ok: bool) {
            let Some((m, i, e)) = self.ed.take() else { return }; if !ok { return }
            match m {
                Modo::Nome => {
                    if i >= self.a.n { return }
                    let (b, l) = self.dir_buf(); let (mut ant, al) = ([0u8; NM], self.a.nome_b(i).len()); ant[..al].copy_from_slice(self.a.nome_b(i));
                    match renomear(&Sys, &b[..l], &ant[..al], e.txt()) { Ok(()) => { self.listar(); self.focar_nome(e.txt()); } Err(m) => self.avisa(m) }
                }
                Modo::Caminho => {
                    let t = e.txt(); if t.is_empty() { return } let mut o = [0u8; 128]; o[..t.len()].copy_from_slice(t);
                    if Sys.eh_dir(&o[..t.len() + 1]) { self.ir_para(st(t), true) } else { self.avisa("Pasta nao encontrada") }
                }
            }
        }
        fn acao(&mut self, ac: Ac, alvo: usize) -> Efeito {
            match ac {
                Ac::Abrir => if let Some(j) = self.a.primeiro() { return self.abrir(j) },
                Ac::ComN(k) => { let mut p = [0u8; 128]; if alvo < self.a.n && self.a.caminho_de(alvo, &mut p) > 0 { return Efeito::AbrirCom(k, p) } }
                Ac::Recortar => self.c_copiar(true), Ac::Copiar => self.c_copiar(false), Ac::Colar => self.c_colar(), Ac::Renomear => self.c_renomear(),
                Ac::Lixeira => self.c_apagar_sel(false), Ac::Apagar => self.c_apagar_sel(true), Ac::NovaPasta => self.c_novo(true), Ac::NovoArq => self.c_novo(false),
                Ac::Tudo => self.a.tudo(), Ac::Ocultos => { self.oc = !self.oc; self.listar() } Ac::Atualizar => self.listar(), Ac::Esvaziar => self.conf = 2, Ac::Com => {}
            }
            Efeito::Mudou
        }
        fn menu_clique(&mut self, m: (Mk, i32, i32, usize), rx: i32, ry: i32) -> Efeito {
            let (k, mx, my, alvo) = m; let cx = self.cx(); let mut it = [(Ac::Abrir, true); 10]; let n = menu_itens(k, &cx, &mut it);
            match menu_acerto(mx, my, n, rx, ry) {
                Some(i) => { let (ac, on) = it[i]; if !on { self.menu = Some(m); return Efeito::Nada } if ac == Ac::Com { self.menu = Some((Mk::Com, mx, my, alvo)); return Efeito::Mudou } self.acao(ac, alvo) }
                None => Efeito::Mudou,
            }
        }
        fn clique_barra(&mut self, rx: i32, cw: i32) -> Efeito {
            if rx >= 4 && rx < 88 { if (rx - 4) % 28 < 26 { match (rx - 4) / 28 { 0 => self.voltar(), 1 => self.avancar(), _ => self.subir() } } return Efeito::Mudou }
            if rx >= cw - 62 { if rx < cw - 36 { self.grade = true; self.fix_topo() } else if rx >= cw - 32 && rx < cw - 6 { self.grade = false; self.fix_topo() } return Efeito::Mudou }
            if rx < 92 { return Efeito::Nada }
            let (b, l) = self.dir_buf(); let maxc = ((cw - 68 - 92 - 8) / 8).max(1) as usize; let off = l.saturating_sub(maxc);
            let col = ((rx - 96).max(0) / 8) as usize + off;
            if col >= l { self.ed = Some((Modo::Caminho, 0, Ed::com(&b[..l], 95))) } else { let k = prefixo(&b[..l], col); if k < l { let mut o = [0u8; 96]; o[..k].copy_from_slice(&b[..k]); self.ir_para(st(&o[..k]), true) } }
            Efeito::Mudou
        }
        fn clique_lateral(&mut self, ry: i32) -> Efeito {
            let Some(k) = lat_em(ry - TB, self.nd) else { return Efeito::Nada };
            let mut o = [0u8; 96]; let l = self.lat_alvo(k, &mut o); if l == 0 { return Efeito::Nada }
            let mut z = [0u8; 128]; z[..l].copy_from_slice(&o[..l]); if k >= 1 && k <= 7 { Sys.mkdir(&z[..l + 1]); } // cria a pasta padrao se faltar
            self.ir_para(st(&o[..l]), true); Efeito::Mudou
        }
        fn tecla_ed(&mut self, cd: u16, shift: bool) -> Efeito {
            let Some((m, i, mut e)) = self.ed.take() else { return Efeito::Nada };
            match cd {
                1 => return Efeito::Mudou,
                28 | 96 => { self.ed = Some((m, i, e)); self.fim_ed(true); return Efeito::Mudou }
                105 => e.esq(), 106 => e.dir(), 102 => e.inicio(), 107 => e.fim(), 111 => e.delete(), 14 => e.backspace(),
                _ => if let Some(c) = apps::tecla(cd, shift) { if (32..127).contains(&c) && !(m == Modo::Nome && c == b'/') { e.inserir(c); } },
            }
            self.ed = Some((m, i, e)); Efeito::Mudou
        }
        fn tecla_ctrl(&mut self, cd: u16, shift: bool) -> Efeito {
            self.menu = None;
            match cd {
                30 => self.a.tudo(), 46 => self.c_copiar(false), 45 => self.c_copiar(true), 47 => self.c_colar(), 35 => { self.oc = !self.oc; self.listar() }
                49 if shift => self.c_novo(true),
                38 => { let (b, l) = self.dir_buf(); self.ed = Some((Modo::Caminho, 0, Ed::com(&b[..l], 95))) }
                2 => { self.grade = true; self.fix_topo() } 3 => { self.grade = false; self.fix_topo() }
                105 => self.voltar(), 106 => self.avancar(), 103 => self.subir(),
                _ => return Efeito::Nada,
            }
            Efeito::Mudou
        }
        fn nav(&mut self, cd: u16, shift: bool) {
            let n = self.a.n; if n == 0 || (!self.grade && (cd == 105 || cd == 106)) { return }
            let (c, i) = (self.cols(), self.foc.min(n - 1)); let pg = c * self.vis();
            let k = if self.a.n_sel() == 0 { 0 } else { match cd { 105 => i.saturating_sub(1), 106 => (i + 1).min(n - 1), 103 => i.saturating_sub(c), 108 => (i + c).min(n - 1), 102 => 0, 107 => n - 1, 104 => i.saturating_sub(pg), _ => (i + pg).min(n - 1) } };
            if shift { self.a.faixa(self.anc, k) } else { self.a.so(k); self.anc = k } self.foc = k; self.ver(k)
        }
    }

    impl Aplicativo for Arquivos {
        fn titulo(&self) -> &'static str { "Arquivos" }
        fn tamanho(&self) -> (i32, i32) { (640, 420) }
        fn desenhar(&self, t: &mut Tela, a: Area, c: &Ctx) {
            let (x, y, w, h) = (a.x as i32, a.y as i32, a.w as i32, a.h as i32); self.dim.set((w, h)); let q = &self.a;
            rc(t, x, y, w, h, BG);
            // ---- barra de ferramentas: voltar, avancar, acima, caminho, grade/lista
            rc(t, x, y, w, TB, BAR); rc(t, x, y + TB - 1, w, 1, ESC);
            let bt = [(ic::ANTERIOR, !self.vo.vazia()), (ic::PROXIMA, !self.ir.vazia()), (ic::SUBIR, q.caminho() != "/")];
            for (k, (id, on)) in bt.iter().enumerate() { let bx = x + 4 + 28 * k as i32; rc(t, bx, y + 3, 26, 24, BTN); ico(t, *id, 16, bx + 5, y + 7); if !*on { veu(t, bx, y + 3, 26, 24) } }
            let (pw, pb) = (w - 68 - 92, x + 92); rc(t, pb, y + 3, pw, 24, ESC);
            let maxc = ((pw - 8) / 8).max(1) as usize;
            if let Some((Modo::Caminho, _, e)) = &self.ed {
                let off = e.c.saturating_sub(maxc - 1); tx(t, pb + 4, y + 7, sn(&e.txt()[off.min(e.l)..], maxc), TXT); rc(t, pb + 4 + 8 * (e.c - off) as i32, y + 7, 2, 16, c.claro)
            } else { let p = q.caminho().as_bytes(); let off = p.len().saturating_sub(maxc); tx(t, pb + 4, y + 7, sn(&p[off..], maxc), TXT) }
            for (k, g) in [true, false].iter().enumerate() {
                let bx = x + w - 62 + 30 * k as i32; rc(t, bx, y + 3, 26, 24, if self.grade == *g { SEL } else { BTN });
                if *g { for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] { rc(t, bx + 6 + 8 * i, y + 7 + 8 * j, 6, 6, TXT) } } else { for j in 0..3 { rc(t, bx + 6, y + 8 + 6 * j, 14, 3, TXT) } }
            }
            // ---- barra lateral
            let (ly, lh) = (y + TB, h - TB - ST); rc(t, x, ly, SB, lh, LAT); rc(t, x + SB - 1, ly, 1, lh, ESC);
            tx(t, x + 8, ly + 2, "Lugares", DIM); tx(t, x + 8, ly + 186, "Dispositivos", DIM);
            const ROT: [&str; 9] = ["Pessoal", "Area de Trab.", "Documentos", "Downloads", "Musicas", "Imagens", "Videos", "Lixeira", "Sistema"];
            for k in 0..9 + self.nd {
                let mut o = [0u8; 96]; let l = self.lat_alvo(k, &mut o); let yy = ly + lat_y(k);
                if &o[..l] == q.caminho().as_bytes() { rc(t, x + 2, yy, SB - 5, 20, SEL) }
                ico(t, if k == 7 { ic::LIXEIRA } else { ic::PASTA }, 16, x + 8, yy + 2);
                if k < 9 { tx(t, x + 30, yy + 2, ROT[k], TXT) } else { let d = &self.dev[k - 9]; tx(t, x + 30, yy + 2, sn(&d[1..1 + d[0] as usize], 13), TXT) }
            }
            // ---- itens (grade ou lista)
            let salvo = t.clip(); let (iw, cab) = (w - SB, self.cab()); let (cols, cw, ch) = celula(self.grade, iw); let vis = self.vis();
            let (sx0, sy0, sx1, sy1) = (salvo[0].max((x + SB) as usize), salvo[1].max((y + TB) as usize), salvo[2].min((x + w) as usize), salvo[3].min((y + h - ST) as usize));
            t.recorte([sx0, sy0, sx1, sy1]);
            let (ox, oy) = (x + SB, y + TB + cab);
            if !self.grade { rc(t, ox, y + TB, iw, HL, BTN); tx(t, ox + 26, y + TB + 1, "Nome", DIM); if iw >= 420 { tx(t, ox + iw - 190, y + TB + 1, "Tamanho", DIM); tx(t, ox + iw - 96, y + TB + 1, "Tipo", DIM) } }
            let editando = match &self.ed { Some((Modo::Nome, i, _)) => Some(*i), _ => None };
            for r in 0..=vis { for cl in 0..cols {
                let i = (q.topo + r) * cols + cl; if i >= q.n { break }
                let (cx, cy) = (ox + cw * cl as i32, oy + ch * r as i32); let (nm, dir) = (q.nome_b(i), q.dir[i]);
                if q.sel[i] { rc(t, cx + 1, cy + 1, cw - 2, ch - 2, SEL) }
                if self.grade {
                    ico(t, icone_de(nm, dir), 32, cx + (cw - 32) / 2, cy + 6);
                    if editando != Some(i) {
                        let n1 = sn(nm, 10).len(); let (l1, l2) = (&nm[..n1], &nm[n1..(n1 + 10).min(nm.len())]);
                        tx(t, cx + (cw - 8 * l1.len() as i32) / 2, cy + 42, st(l1), TXT); let tr = nm.len() > n1 + 10;
                        tx(t, cx + (cw - 8 * l2.len() as i32) / 2, cy + 58, st(l2), if tr { DIM } else { TXT });
                    }
                } else {
                    ico(t, icone_de(nm, dir), 16, cx + 4, cy + 2);
                    let mc = ((if iw >= 420 { iw - 190 } else { iw }) - 30) / 8;
                    if editando != Some(i) { tx(t, cx + 26, cy + 2, sn(nm, mc.max(1) as usize), TXT) }
                    if iw >= 420 {
                        if !dir { let mut f = [0u8; 12]; let k = fmt_tam(q.tam[i], &mut f); tx(t, cx + iw - 190, cy + 2, st(&f[..k]), DIM) }
                        tx(t, cx + iw - 96, cy + 2, tipo(nm, dir), DIM);
                    }
                }
            } }
            if let Some((Modo::Nome, i, e)) = &self.ed { if *i >= q.topo * cols && *i < (q.topo + vis + 1) * cols {
                let (r, cl) = (*i / cols - q.topo, *i % cols); let (cx, cy) = (ox + cw * cl as i32, oy + ch * r as i32);
                let (bx, by, bw) = if self.grade { (cx + 2, cy + 40, cw - 4) } else { (cx + 24, cy + 1, (cw - 30).min(300)) };
                rc(t, bx, by, bw, 18, ESC); rc(t, bx, by + 17, bw, 1, c.claro); let mc = ((bw - 6) / 8).max(1) as usize; let off = e.c.saturating_sub(mc - 1);
                tx(t, bx + 3, by + 1, sn(&e.txt()[off.min(e.l)..], mc), TXT); rc(t, bx + 3 + 8 * (e.c - off) as i32, by + 1, 2, 16, c.claro)
            } }
            let lin = linhas(self.grade, iw, q.n); // barra de rolagem
            if lin > vis { let ph = h - TB - cab - ST; let th = (ph * vis as i32 / lin as i32).max(16); rc(t, x + w - 6, oy + (ph - th) * q.topo as i32 / (lin - vis) as i32, 4, th, 0x4a5868) }
            if q.n == 0 { tx(t, ox + 12, oy + 12, "(pasta vazia)", DIM) }
            t.recorte(salvo);
            // ---- status
            rc(t, x, y + h - ST, w, ST, BAR); let mut b = [0u8; 64];
            if self.conf != 0 {
                let mut l = 0; poe(&mut b, &mut l, b"Apagar de vez "); if self.conf == 1 { num(&mut b, &mut l, q.n_sel() as u32); poe(&mut b, &mut l, b" item(ns)") } else { poe(&mut b, &mut l, b"a Lixeira") } poe(&mut b, &mut l, b"? Enter=sim Esc=nao");
                tx(t, x + 6, y + h - ST + 1, st(&b[..l]), 0xffd24a)
            } else if self.ml > 0 { tx(t, x + 6, y + h - ST + 1, st(&self.msg[..self.ml]), c.claro) }
            else { let l = resumo(q.n, q.n_sel(), q.soma_sel(), &mut b); tx(t, x + 6, y + h - ST + 1, st(&b[..l]), DIM) }
            // ---- menu de contexto
            if let Some((k, mx, my, _)) = self.menu {
                let cx = self.cx(); let mut it = [(Ac::Abrir, true); 10]; let n = menu_itens(k, &cx, &mut it); let (bx, by) = (x + mx, y + my);
                rc(t, bx - 1, by - 1, MW + 2, n as i32 * MIH + 6, ESC); rc(t, bx, by, MW, n as i32 * MIH + 4, 0x1c2530);
                for (i, (ac, on)) in it[..n].iter().enumerate() {
                    let (nome, atalho) = rotulo(*ac); let ry = by + 2 + MIH * i as i32; let cor = if *on { TXT } else { 0x5c6570 };
                    if *ac == Ac::Ocultos && self.oc { tx(t, bx + 2, ry + 2, "v", c.claro) }
                    tx(t, bx + 12, ry + 2, nome, cor); tx(t, bx + MW - 8 - 8 * atalho.len() as i32, ry + 2, atalho, if *on { DIM } else { 0x5c6570 });
                }
            }
        }
        fn tecla(&mut self, cd: u16, shift: bool, ctrl: bool) -> Efeito {
            if self.ed.is_some() { return self.tecla_ed(cd, shift) }
            if self.conf != 0 { let k = self.conf; self.conf = 0; if cd == 28 || cd == 96 { self.confirmar(k) } return Efeito::Mudou }
            self.ml = 0;
            if cd == 1 { if self.menu.take().is_none() { self.a.nenhum() } return Efeito::Mudou }
            if ctrl { return self.tecla_ctrl(cd, shift) }
            self.menu = None;
            match cd {
                28 | 96 => return match self.a.primeiro() { Some(j) => self.abrir(j), None => Efeito::Nada },
                14 => self.subir(), 111 => self.c_apagar_sel(shift), 60 => self.c_renomear(), 63 => self.listar(),
                102 | 103 | 104 | 105 | 106 | 107 | 108 | 109 => self.nav(cd, shift),
                _ => match apps::tecla(cd, false) {
                    Some(ch) if ch.is_ascii_alphanumeric() && self.a.n > 0 => { let de = if self.a.n_sel() > 0 { self.foc } else { self.a.n - 1 }; match self.a.comeca(de, ch) { Some(j) => { self.a.so(j); self.anc = j; self.foc = j; self.ver(j) } None => return Efeito::Nada } }
                    _ => return Efeito::Nada,
                },
            }
            Efeito::Mudou
        }
        fn clique(&mut self, rx: i32, ry: i32, cw: i32, ch: i32) -> Efeito { self.clique_mod(rx, ry, cw, ch, false, false) }
        fn clique_mod(&mut self, rx: i32, ry: i32, cw: i32, ch: i32, shift: bool, ctrl: bool) -> Efeito {
            self.dim.set((cw, ch));
            if let Some(m) = self.menu.take() { return self.menu_clique(m, rx, ry) }
            if self.conf != 0 { self.conf = 0; return Efeito::Mudou }
            if self.ed.is_some() { let nome = matches!(self.ed, Some((Modo::Nome, _, _))); self.fim_ed(nome) } // clicar fora confirma o renomear e cancela o caminho
            self.ml = 0;
            if ry < TB { return self.clique_barra(rx, cw) }
            if ry >= ch - ST { return Efeito::Nada }
            if rx < SB { return self.clique_lateral(ry) }
            let (gx, gy) = (rx - SB, ry - TB - self.cab()); if gy < 0 { return Efeito::Nada }
            match item_em(self.grade, cw - SB, self.a.topo, self.a.n, gx, gy) {
                Some(i) => {
                    let agora = sys::ms();
                    if !shift && !ctrl && duplo(self.ult, i, agora) { self.ult = (usize::MAX, 0); self.a.so(i); self.anc = i; self.foc = i; return self.abrir(i) }
                    self.ult = (i, agora);
                    if ctrl { self.a.sel[i] = !self.a.sel[i]; self.anc = i } else if shift { self.a.faixa(self.anc, i) } else { self.a.so(i); self.anc = i }
                    self.foc = i; Efeito::Mudou
                }
                None => { if !ctrl { self.a.nenhum() } Efeito::Mudou }
            }
        }
        fn clique_direito(&mut self, rx: i32, ry: i32, cw: i32, ch: i32) -> Efeito {
            self.dim.set((cw, ch)); let antes = self.menu.take().is_some(); self.conf = 0;
            if self.ed.is_some() { let nome = matches!(self.ed, Some((Modo::Nome, _, _))); self.fim_ed(nome) }
            if ry < TB + self.cab() || rx < SB || ry >= ch - ST { return if antes { Efeito::Mudou } else { Efeito::Nada } }
            let (k, alvo) = match item_em(self.grade, cw - SB, self.a.topo, self.a.n, rx - SB, ry - TB - self.cab()) {
                Some(i) => { if !self.a.sel[i] { self.a.so(i); self.anc = i; self.foc = i } (Mk::Item, i) }
                None => { self.a.nenhum(); (Mk::Fundo, 0) }
            };
            let cx = self.cx(); let mut it = [(Ac::Abrir, true); 10]; let n = menu_itens(k, &cx, &mut it); let (mx, my) = menu_pos(rx, ry, n, cw, ch);
            self.menu = Some((k, mx, my, alvo)); Efeito::Mudou
        }
        fn roda(&mut self, sobe: bool) -> Efeito {
            self.menu = None; let (passo, lin) = (if self.grade { 1 } else { 3 }, linhas(self.grade, self.dim.get().0 - SB, self.a.n)); let vis = self.vis();
            self.a.topo = if sobe { self.a.topo.saturating_sub(passo) } else { topo_ok(self.a.topo + passo, lin, vis) }; Efeito::Mudou
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    use std::{cell::RefCell, fs, path::PathBuf};

    #[test] fn arquivos() {
        let mut a = Arq::vazio(); a.ir("/home/live"); a.adicionar(b".", true); a.adicionar(b"docs", true); a.adicionar(b"x.txt", false);
        assert_eq!(a.n, 2); assert_eq!(a.nome(0), "docs"); let mut o = [0u8; 128]; let n = a.caminho_de(1, &mut o); assert_eq!(&o[..n], b"/home/live/x.txt\0");
        assert!(a.entrar(0)); assert_eq!(a.caminho(), "/home/live/docs"); assert_eq!(a.n, 0);
        a.subir(); assert_eq!(a.caminho(), "/home/live"); a.subir(); a.subir(); assert_eq!(a.caminho(), "/"); a.subir(); assert_eq!(a.caminho(), "/");
        a.adicionar(b"bin", true); assert!(a.entrar(0)); assert_eq!(a.caminho(), "/bin");
    }
    #[test] fn nome_longo_inteiro() {
        let nm = b"Bounce_Tales_240x320_Nokia_2700_Classic_andrew-lviv.net.jar"; let mut a = Arq::vazio(); a.ir("/home/live/extras"); a.adicionar(nm, false);
        let mut o = [0u8; 128]; let n = a.caminho_de(0, &mut o); assert_eq!(&o[..n - 1], [b"/home/live/extras/".as_slice(), nm].concat().as_slice());
        a.adicionar(&[b'a'; 65], false); assert_eq!(a.n, 1); // nome longo demais e ignorado (cortar quebraria o caminho)
    }
    #[test] fn ordem_e_selecao() {
        let mut a = Arq::vazio(); a.ir("/x"); for (n, d) in [("zeta", false), ("Beta", true), ("alfa", false), ("Alfa2", true), ("Gama", false)] { a.adicionar(n.as_bytes(), d) } a.ordenar();
        assert_eq!((0..a.n).map(|j| a.nome(j)).collect::<Vec<_>>(), ["Alfa2", "Beta", "alfa", "Gama", "zeta"]);
        a.so(2); assert_eq!(a.n_sel(), 1); a.faixa(4, 1); assert_eq!(a.n_sel(), 4); a.tudo(); assert_eq!(a.n_sel(), 5); a.nenhum(); assert_eq!(a.primeiro(), None);
        assert_eq!(a.comeca(0, b'g'), Some(3)); assert_eq!(a.comeca(3, b'G'), Some(3)); assert_eq!(a.comeca(4, b'a'), Some(0)); assert_eq!(a.achar(b"zeta"), Some(4));
    }
    #[test] fn caminhos() {
        assert_eq!(base(b"/a/b/c.txt\0"), b"c.txt"); assert_eq!(pai(b"/a/b"), b"/a"); assert_eq!(pai(b"/a"), b"/"); assert_eq!(pai(b"/"), b"/");
        assert!(dentro(b"/a/b", b"/a/b")); assert!(dentro(b"/a/b", b"/a/b/c")); assert!(!dentro(b"/a/b", b"/a/bc")); assert!(dentro(b"/", b"/x"));
        assert_eq!(prefixo(b"/home/live/Desktop", 0), 1); assert_eq!(prefixo(b"/home/live/Desktop", 2), 5); assert_eq!(prefixo(b"/home/live/Desktop", 7), 10); assert_eq!(prefixo(b"/home/live/Desktop", 12), 18);
        let mut o = [0u8; 128]; assert_eq!(juntar(b"/", b"x", &mut o), 3); assert_eq!(&o[..3], b"/x\0"); assert_eq!(juntar(&[b'a'; 120], &[b'b'; 10], &mut o), 0);
    }
    #[test] fn textos() {
        let mut o = [0u8; NM]; let l = nome_copia(b"foto.png", 1, &mut o); assert_eq!(&o[..l], b"foto (copia).png"); let l = nome_copia(b"foto.png", 3, &mut o); assert_eq!(&o[..l], b"foto (copia 3).png");
        let l = nome_copia(b".bashrc", 1, &mut o); assert_eq!(&o[..l], b".bashrc (copia)"); let l = nome_copia(&[b'a'; 63], 2, &mut o); assert!(l <= NM);
        let mut f = [0u8; 12]; for (n, s) in [(0, "0 B"), (1023, "1023 B"), (1536, "1.5 KB"), (1 << 20, "1.0 MB"), (5 << 20, "5.0 MB"), (u32::MAX, "3.9 GB")] { let k = fmt_tam(n, &mut f); assert_eq!(st(&f[..k]), s) }
        let mut r = [0u8; 64]; let k = resumo(1, 0, 0, &mut r); assert_eq!(st(&r[..k]), "1 item"); let k = resumo(12, 2, 2048, &mut r); assert_eq!(st(&r[..k]), "12 itens, 2 selecionados (2.0 KB)");
        assert_eq!(tipo(b"a.GBA", false), "ROM GBA"); assert_eq!(tipo(b"x", true), "Pasta"); assert_eq!(tipo(b"a.txt", false), "Texto"); assert_eq!(tipo(b"zzz", false), "Arquivo");
    }
    fn st(b: &[u8]) -> &str { core::str::from_utf8(b).unwrap() }
    #[test] fn geometria() {
        assert_eq!(celula(true, 500), (5, GW, GH)); assert_eq!(celula(true, 10).0, 1); assert_eq!(celula(false, 500), (1, 500, LH));
        assert_eq!(item_em(true, 500, 0, 12, 90, 5), Some(1)); assert_eq!(item_em(true, 500, 1, 12, 0, 0), Some(5)); assert_eq!(item_em(true, 500, 0, 12, 445, 5), None); assert_eq!(item_em(true, 500, 0, 3, 300, 5), None); assert_eq!(item_em(true, 500, 0, 3, 200, 5), Some(2));
        assert_eq!(item_em(false, 500, 2, 10, 50, 41), Some(4)); assert_eq!(item_em(false, 500, 0, 10, -1, 5), None);
        assert_eq!(linhas(true, 500, 11), 3); assert_eq!(topo_ok(9, 10, 4), 6); assert_eq!(mostrar(0, 20, 5, 3), 2); assert_eq!(mostrar(5, 2, 5, 3), 0); assert_eq!(mostrar(1, 7, 5, 3), 1);
        assert_eq!(lat_em(lat_y(3) + 1, 0), Some(3)); assert_eq!(lat_em(lat_y(8), 0), Some(8)); assert_eq!(lat_em(lat_y(9), 0), None); assert_eq!(lat_em(lat_y(9) + 5, 2), Some(9)); assert_eq!(lat_em(2, 0), None);
        assert!(duplo((3, 1000), 3, 1500)); assert!(!duplo((3, 1000), 3, 1700)); assert!(!duplo((2, 1000), 3, 1100)); assert!(duplo((3, u32::MAX - 100), 3, 100));
    }
    #[test] fn historico_e_edicao() {
        let mut p = Pilha::nova(); for k in 0..10 { p.por(&format!("/p{k}")) } let mut o = [0u8; 96]; let l = p.tirar(&mut o); assert_eq!(&o[..l], b"/p9"); for _ in 0..7 { p.tirar(&mut o); } assert!(p.vazia()); assert_eq!(p.tirar(&mut o), 0);
        let mut e = Ed::com(b"ab", 5); e.inserir(b'X'); e.esq(); e.esq(); e.inserir(b'Y'); assert_eq!(e.txt(), b"aYbX"); e.delete(); assert_eq!(e.txt(), b"aYX"); e.fim(); e.backspace(); assert_eq!(e.txt(), b"aY");
        e.inicio(); e.backspace(); assert_eq!(e.txt(), b"aY"); assert!(e.inserir(b'1')); assert!(e.inserir(b'2')); assert!(e.inserir(b'3')); assert!(!e.inserir(b'4')); assert_eq!(e.l, 5);
    }
    #[test] fn menus() {
        let mut it = [(Ac::Abrir, true); 10];
        let c = Cx { nsel: 1, arq1: true, lixo: false, clip: false }; let n = menu_itens(Mk::Item, &c, &mut it); assert_eq!(n, 7); assert!(it[..n].contains(&(Ac::Com, true))); assert!(it[..n].contains(&(Ac::Lixeira, true)));
        let c = Cx { nsel: 2, arq1: false, lixo: true, clip: true }; let n = menu_itens(Mk::Item, &c, &mut it); assert!(!it[..n].iter().any(|x| x.0 == Ac::Com || x.0 == Ac::Lixeira)); assert!(it[..n].contains(&(Ac::Renomear, false)));
        let n = menu_itens(Mk::Fundo, &c, &mut it); assert!(it[..n].contains(&(Ac::Colar, true)) && it[..n].contains(&(Ac::Esvaziar, true)));
        let c = Cx { nsel: 0, arq1: false, lixo: false, clip: false }; let n = menu_itens(Mk::Fundo, &c, &mut it); assert!(it[..n].contains(&(Ac::Colar, false))); assert!(!it[..n].iter().any(|x| x.0 == Ac::Esvaziar));
        assert_eq!(menu_itens(Mk::Com, &c, &mut it), 4); assert_eq!(it[3].0, Ac::ComN(3));
        assert_eq!(menu_pos(10, 20, 5, 640, 420), (10, 20)); assert_eq!(menu_pos(630, 415, 5, 640, 420), (640 - MW, 420 - 5 * MIH - 4)); assert_eq!(menu_pos(0, 0, 9, 100, 50), (0, 0));
        assert_eq!(menu_acerto(10, 20, 5, 9, 25), None); assert_eq!(menu_acerto(10, 20, 5, 20, 21), None); assert_eq!(menu_acerto(10, 20, 5, 20, 22), Some(0)); assert_eq!(menu_acerto(10, 20, 5, 20, 22 + MIH * 5 - 1), Some(4)); assert_eq!(menu_acerto(10, 20, 5, 20, 22 + MIH * 5), None);
        assert_eq!(rotulo(Ac::ComN(2)).0, "GBA"); for a in [Ac::Abrir, Ac::Lixeira, Ac::Apagar, Ac::NovaPasta, Ac::NovoArq, Ac::Esvaziar] { let (n, s) = rotulo(a); assert!(n.len() * 8 + s.len() * 8 + 28 <= MW as usize, "{n}") }
    }

    /// Io de teste em cima de std::fs (como o do Ferrix: `listar` devolve "." e ".." para pastas).
    struct Std(PathBuf); impl Std { fn p(&self, b: &[u8]) -> PathBuf { PathBuf::from(std::str::from_utf8(sem_nul(b)).unwrap()) } }
    impl Io for Std {
        fn listar(&self, p: &[u8], f: &mut dyn FnMut(&[u8], bool)) { if let Ok(rd) = fs::read_dir(self.p(p)) { f(b".", true); f(b"..", true); for e in rd { let e = e.unwrap(); f(e.file_name().to_str().unwrap().as_bytes(), e.path().is_dir()) } } }
        fn existe(&self, p: &[u8]) -> bool { self.p(p).exists() }
        fn tamanho(&self, p: &[u8]) -> u32 { fs::metadata(self.p(p)).map_or(0, |m| m.len() as u32) }
        fn copiar_arq(&self, de: &[u8], para: &[u8]) -> bool { fs::copy(self.p(de), self.p(para)).is_ok() }
        fn criar(&self, p: &[u8]) -> bool { fs::write(self.p(p), b"").is_ok() }
        fn mkdir(&self, p: &[u8]) -> bool { fs::create_dir(self.p(p)).is_ok() }
        fn renomear(&self, de: &[u8], para: &[u8]) -> bool { if self.0.as_os_str() == "nofs" { return false } fs::rename(self.p(de), self.p(para)).is_ok() }
        fn apagar(&self, p: &[u8]) -> bool { fs::remove_file(self.p(p)).is_ok() }
        fn rmdir(&self, p: &[u8]) -> bool { fs::remove_dir(self.p(p)).is_ok() }
    }
    thread_local!(static N: RefCell<u32> = RefCell::new(0));
    fn tmp() -> String { let n = N.with(|n| { *n.borrow_mut() += 1; *n.borrow() }); let d = std::env::temp_dir().join(format!("arq_t{}_{:?}_{n}", std::process::id(), std::thread::current().id()).replace(['(', ')'], "")); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d.to_str().unwrap().to_string() }
    fn z(s: &str) -> Vec<u8> { let mut v = s.as_bytes().to_vec(); v.push(0); v }
    fn arvore(r: &str) { fs::create_dir_all(format!("{r}/a/sub")).unwrap(); fs::write(format!("{r}/a/f1.txt"), b"um").unwrap(); fs::write(format!("{r}/a/sub/f2.txt"), vec![7u8; 20000]).unwrap(); fs::create_dir(format!("{r}/vazia")).unwrap(); }

    #[test] fn copiar_e_apagar_recursivo() {
        let (io, r) = (Std(PathBuf::new()), tmp()); arvore(&r);
        assert!(copiar_rec(&io, &z(&format!("{r}/a")), &z(&format!("{r}/b")), true, 0)); assert_eq!(fs::read(format!("{r}/b/sub/f2.txt")).unwrap().len(), 20000); assert_eq!(fs::read(format!("{r}/b/f1.txt")).unwrap(), b"um");
        assert!(!copiar_rec(&io, &z(&format!("{r}/a")), &z(&format!("{r}/a/sub/c")), true, 0), "pasta para dentro de si mesma");
        assert!(!std::path::Path::new(&format!("{r}/a/sub/c")).exists());
        assert!(apagar_rec(&io, &z(&format!("{r}/b")), true, 0)); assert!(!std::path::Path::new(&format!("{r}/b")).exists()); assert!(std::path::Path::new(&format!("{r}/a/f1.txt")).exists());
        assert!(apagar_rec(&io, &z(&format!("{r}/vazia")), true, 0)); assert!(!apagar_rec(&io, &z(&format!("{r}/nao_existe")), false, 0));
    }
    #[test] fn colar_copia_recorta_e_renomeia_conflito() {
        let (io, r) = (Std(PathBuf::new()), tmp()); arvore(&r); fs::create_dir(format!("{r}/dest")).unwrap();
        let mut c = Clip::vazio(); c.por(format!("{r}/a").as_bytes(), true); c.por(format!("{r}/a/f1.txt").as_bytes(), false); let mut ult = [0u8; NM];
        let dest = format!("{r}/dest"); assert_eq!(colar(&io, &c, dest.as_bytes(), &mut ult), (2, 0)); assert_eq!(sem_nul(&ult), b"f1.txt"); assert!(std::path::Path::new(&format!("{dest}/a/sub/f2.txt")).exists());
        assert_eq!(colar(&io, &c, dest.as_bytes(), &mut ult), (2, 0)); assert_eq!(sem_nul(&ult), b"f1 (copia).txt"); assert!(std::path::Path::new(&format!("{dest}/a (copia)/f1.txt")).exists());
        assert!(std::path::Path::new(&format!("{r}/a/f1.txt")).exists(), "copiar nao apaga a origem");
        let mut c = Clip::vazio(); c.corte = true; c.por(format!("{r}/a").as_bytes(), true); assert_eq!(colar(&io, &c, format!("{r}/a/sub").as_bytes(), &mut ult), (0, 1), "recortar para dentro de si mesma falha");
        assert_eq!(colar(&io, &c, r.as_bytes(), &mut ult), (1, 0), "recortar na mesma pasta nao faz nada"); assert!(std::path::Path::new(&format!("{r}/a/f1.txt")).exists());
        let nova = tmp(); assert_eq!(colar(&io, &c, nova.as_bytes(), &mut ult), (1, 0)); assert!(!std::path::Path::new(&format!("{r}/a")).exists()); assert!(std::path::Path::new(&format!("{nova}/a/sub/f2.txt")).exists());
    }
    #[test] fn mover_entre_volumes_cai_em_copiar_e_apagar() {
        let (io, r) = (Std(PathBuf::from("nofs")), tmp()); arvore(&r); // renomear sempre falha (simula outro volume)
        assert!(mover(&io, &z(&format!("{r}/a")), &z(&format!("{r}/m")), true)); assert!(!std::path::Path::new(&format!("{r}/a")).exists()); assert_eq!(fs::read(format!("{r}/m/sub/f2.txt")).unwrap().len(), 20000);
        assert!(!mover(&io, &z(&format!("{r}/m")), &z(&format!("{r}/m/x")), true), "nunca para dentro de si mesma"); assert!(std::path::Path::new(&format!("{r}/m/sub")).exists());
    }
    #[test] fn criar_renomear_lixeira() {
        let (io, r) = (Std(PathBuf::new()), tmp()); let mut o = [0u8; 128];
        let n = criar_novo(&io, r.as_bytes(), b"Nova pasta", true, &mut o); assert_eq!(base(&o[..n]), b"Nova pasta"); let n = criar_novo(&io, r.as_bytes(), b"Nova pasta", true, &mut o); assert_eq!(base(&o[..n]), b"Nova pasta (copia)");
        let n = criar_novo(&io, r.as_bytes(), b"Novo arquivo.txt", false, &mut o); assert!(std::path::Path::new(&format!("{r}/Novo arquivo.txt")).is_file()); assert!(n > 0);
        assert_eq!(renomear(&io, r.as_bytes(), b"Novo arquivo.txt", b"ola.txt"), Ok(())); assert_eq!(renomear(&io, r.as_bytes(), b"ola.txt", b"Nova pasta"), Err("Ja existe um item com esse nome"));
        assert_eq!(renomear(&io, r.as_bytes(), b"ola.txt", b"a/b"), Err("Nome invalido")); assert_eq!(renomear(&io, r.as_bytes(), b"ola.txt", b""), Err("Nome invalido")); assert_eq!(renomear(&io, r.as_bytes(), b"ola.txt", b"ola.txt"), Ok(()));
        assert!(io.eh_dir(&z(&r))); assert!(!io.eh_dir(&z(&format!("{r}/ola.txt")))); assert_eq!(io.tamanho(&z(&format!("{r}/ola.txt"))), 0);
    }
}
