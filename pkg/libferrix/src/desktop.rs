//! Atalhos `.desktop` (freedesktop) da area de trabalho: leitura, nomes e geometria. Logica pura (testada no PC).
//! `Exec=rdesk:terminal` abre um app embutido do rdesk; qualquer outro `Exec=` roda como linha do shell do kernel.
pub const PASTA: &[u8] = b"/home/live/Desktop\0";
pub const LIXEIRA: &[u8] = b"/home/live/.Trash\0";
pub const MARCA: &[u8] = b"/home/live/.rdesk-desktop\0";
pub const ND: usize = 24; // maximo de atalhos

#[derive(Clone, Copy)]
pub struct Entrada { pub nome: [u8; 24], pub nl: u8, pub exec: [u8; 64], pub el: u8, pub icone: u8, pub arq: [u8; 48], pub al: u8 }
impl Entrada {
    pub const VAZIA: Entrada = Entrada { nome: [0; 24], nl: 0, exec: [0; 64], el: 0, icone: 5, arq: [0; 48], al: 0 };
    pub fn nome(&self) -> &str { core::str::from_utf8(&self.nome[..self.nl as usize]).unwrap_or("?") }
    pub fn exec(&self) -> &[u8] { &self.exec[..self.el as usize] }
    pub fn arq(&self) -> &[u8] { &self.arq[..self.al as usize] }
}
/// Id do icone Oxygen (`icones::ids`) a partir de `Icon=` (nomes curtos do Ferrix ou nomes do tema); desconhecido = generico.
pub fn icone_idx(n: &[u8]) -> u8 {
    use crate::icones::ids as i;
    match n { b"terminal" | b"utilities-terminal" => i::TERMINAL, b"folder" | b"system-file-manager" => i::PASTA, b"notes" | b"text-editor" | b"accessories-text-editor" => i::NOTAS,
        b"calculator" | b"accessories-calculator" => i::CALC, b"settings" | b"preferences-system" => i::AJUSTES, b"image" | b"image-x-generic" | b"photos" => i::FOTOS,
        b"user-trash" | b"trash" => i::LIXEIRA, b"gba" | b"mgba" | b"gba-emulator" => i::GBA, b"j2me" | b"java" | b"java-me" => i::J2ME, _ => i::APP }
}
/// Tipo de app embutido de um `Exec=rdesk:NOME`.
pub fn app_de_exec(e: &[u8]) -> Option<usize> {
    match e { b"rdesk:web" => Some(10), b"rdesk:terminal" => Some(0), b"rdesk:arquivos" => Some(1), b"rdesk:notas" => Some(2), b"rdesk:calculadora" => Some(3), b"rdesk:ajustes" => Some(4), b"rdesk:fotos" => Some(6), b"rdesk:gba" | b"gba" => Some(8), b"rdesk:j2me" | b"j2me" => Some(9), b"rdesk:instalador" => Some(7), _ => None }
}
fn copia(o: &mut [u8], v: &[u8]) -> u8 { let n = v.len().min(o.len()); o[..n].copy_from_slice(&v[..n]); n as u8 }
fn corta(mut v: &[u8]) -> &[u8] { while let [r @ .., b' ' | b'\r' | b'\t'] = v { v = r } while let [b' ' | b'\t', r @ ..] = v { v = r } v }
/// Le o texto de um `.desktop`: precisa de `[Desktop Entry]`, `Name=` e `Exec=`. `Icon=` e opcional. `Hidden=true` ignora o arquivo.
pub fn parse(txt: &[u8], arq: &[u8]) -> Option<Entrada> {
    let mut e = Entrada::VAZIA; let (mut dentro, mut tem_n, mut tem_e) = (false, false, false);
    for l in txt.split(|&c| c == b'\n') {
        let l = corta(l); if l.is_empty() || l[0] == b'#' { continue }
        if l[0] == b'[' { dentro = l == b"[Desktop Entry]"; continue }
        if !dentro { continue }
        let Some(p) = l.iter().position(|&c| c == b'=') else { continue };
        let (k, v) = (corta(&l[..p]), corta(&l[p + 1..]));
        match k {
            b"Name" if !tem_n => { e.nl = copia(&mut e.nome, v); tem_n = e.nl > 0 }
            b"Exec" => { e.el = copia(&mut e.exec, v); tem_e = e.el > 0 }
            b"Icon" => e.icone = icone_idx(v),
            b"Hidden" if v == b"true" => return None,
            _ => {}
        }
    }
    if !(tem_n && tem_e) { return None }
    e.al = copia(&mut e.arq, arq); Some(e)
}
/// `dir` (com ou sem 0 final) + `/` + `nome` + 0, em `o`; devolve o trecho usado (com o 0).
pub fn caminho<'a>(dir: &[u8], nome: &[u8], o: &'a mut [u8; 128]) -> &'a [u8] {
    let d = if let [r @ .., 0] = dir { r } else { dir }; let n = d.len() + 1 + nome.len(); if n > 126 { o[0] = 0; return &o[..1] }
    o[..d.len()].copy_from_slice(d); o[d.len()] = b'/'; o[d.len() + 1..n].copy_from_slice(nome); o[n] = 0; &o[..n + 1]
}
pub fn termina_desktop(n: &[u8]) -> bool { n.len() > 8 && &n[n.len() - 8..] == b".desktop" }
/// Atalhos criados na primeira vez: (arquivo, conteudo).
pub const FOTOS: (&str, &str) = ("Fotos.desktop", "[Desktop Entry]\nType=Application\nName=Fotos\nExec=rdesk:fotos\nIcon=image\n");
pub const INSTALADOR: (&str, &str) = ("Instalar Ferrix.desktop", "[Desktop Entry]\nType=Application\nName=Instalar Ferrix\nExec=rdesk:instalador\nIcon=system-software-install\n");
/// Atalho do emulador (icone proprio recortado de tools/gba.png). Criado tambem em homes antigos (rdesk::carregar_menu).
pub const GBA: (&str, &str) = ("GBA.desktop", "[Desktop Entry]\nType=Application\nName=GBA\nComment=Emulador de Game Boy Advance\nExec=rdesk:gba\nIcon=gba\n");
pub const WEB: (&str, &str) = ("Web.desktop", "[Desktop Entry]\nType=Application\nName=Navegador\nExec=rdesk:web\nIcon=app\n");
/// Atalho do executor Java ME (icone proprio tools/j2me.png, cantos arredondados). Criado tambem em homes antigos (rdesk::carregar_menu).
pub const J2ME: (&str, &str) = ("J2ME.desktop", "[Desktop Entry]\nType=Application\nName=J2ME\nComment=Executor de jogos Java ME (.jar)\nExec=rdesk:j2me\nIcon=j2me\n");
pub const PADRAO: [(&str, &str); 5] = [
    ("Terminal.desktop", "[Desktop Entry]\nType=Application\nName=Terminal\nExec=rdesk:terminal\nIcon=terminal\n"),
    ("Arquivos.desktop", "[Desktop Entry]\nType=Application\nName=Arquivos\nExec=rdesk:arquivos\nIcon=folder\n"),
    ("Notas.desktop", "[Desktop Entry]\nType=Application\nName=Notas\nExec=rdesk:notas\nIcon=notes\n"),
    ("Calculadora.desktop", "[Desktop Entry]\nType=Application\nName=Calculadora\nExec=rdesk:calculadora\nIcon=calculator\n"),
    ("Ajustes.desktop", "[Desktop Entry]\nType=Application\nName=Ajustes\nExec=rdesk:ajustes\nIcon=settings\n"),
];
/// Dois retangulos (x, y, w, h) se cruzam? (selecao por arrasto)
pub fn cruza(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool { a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3 }
/// Retangulo normalizado entre dois pontos.
pub fn entre(x0: i32, y0: i32, x1: i32, y1: i32) -> (i32, i32, i32, i32) { (x0.min(x1), y0.min(y1), (x0 - x1).abs() + 1, (y0 - y1).abs() + 1) }

#[cfg(test)] mod t { use super::*;
    #[test] fn le_desktop() { let e = parse(b"# c\n[Desktop Entry]\nType=Application\nName = Meu App\nExec=rdesk:notas\nIcon=notes\r\n[Outro]\nName=X\n", b"a.desktop").unwrap();
        assert_eq!(e.nome(), "Meu App"); assert_eq!(app_de_exec(e.exec()), Some(2)); assert_eq!(e.icone, 2); assert_eq!(e.arq(), b"a.desktop") }
    #[test] fn rejeita() { assert!(parse(b"Name=a\nExec=b\n", b"x").is_none()); assert!(parse(b"[Desktop Entry]\nName=a\n", b"x").is_none());
        assert!(parse(b"[Desktop Entry]\nName=a\nExec=b\nHidden=true\n", b"x").is_none()) }
    #[test] fn exec_externo() { let e = parse(b"[Desktop Entry]\nName=Ls\nExec=ls /home\n", b"ls.desktop").unwrap(); assert_eq!(app_de_exec(e.exec()), None); assert_eq!(e.icone, 5) }
    #[test] fn padroes_validos() { for (n, c) in PADRAO.iter().copied().chain([FOTOS, WEB]) { let e = parse(c.as_bytes(), n.as_bytes()).unwrap(); assert!(app_de_exec(e.exec()).is_some()); assert!(termina_desktop(n.as_bytes())) } }
    #[test] fn atalho_gba() { let e = parse(GBA.1.as_bytes(), GBA.0.as_bytes()).unwrap(); assert_eq!(e.icone, 19); assert_eq!(app_de_exec(e.exec()), Some(8)); assert_eq!(icone_idx(b"mgba"), 19); assert!(termina_desktop(GBA.0.as_bytes())) }
    #[test] fn atalho_j2me() { let e = parse(J2ME.1.as_bytes(), J2ME.0.as_bytes()).unwrap(); assert_eq!(e.icone, 26); assert_eq!(app_de_exec(e.exec()), Some(9)); assert_eq!(icone_idx(b"java"), 26); assert!(termina_desktop(J2ME.0.as_bytes())) }
    #[test] fn caminhos() { let mut o = [0u8; 128]; assert_eq!(caminho(PASTA, b"a.desktop", &mut o), b"/home/live/Desktop/a.desktop\0"); assert!(!termina_desktop(b".desktop")) }
    #[test] fn retangulos() { assert!(cruza((0, 0, 10, 10), (9, 9, 5, 5))); assert!(!cruza((0, 0, 10, 10), (10, 0, 5, 5))); assert_eq!(entre(5, 8, 2, 3), (2, 3, 4, 6)) }
}
