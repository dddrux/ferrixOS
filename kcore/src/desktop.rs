//! Entradas `.desktop` (freedesktop.org): le so a secao `[Desktop Entry]`; chaves com localizacao (`Name[pt]`) sao ignoradas.
//! Em pacotes .fpk ficam em `usr/share/applications/*.desktop`. Sem alocacao: os campos apontam para o texto de entrada.
#[derive(Debug, Default, PartialEq)]
pub struct Desktop<'a> { pub name: &'a str, pub exec: &'a str, pub icon: &'a str, pub comment: &'a str, pub categories: &'a str, pub mime: &'a str, pub terminal: bool, pub hidden: bool }
fn flag(v: &str) -> bool { v == "true" || v == "1" }
/// Exige `Type=Application`, `Name` e `Exec`. `hidden` = `Hidden` ou `NoDisplay` verdadeiros (nao mostrar em menus).
pub fn parse(src: &str) -> Result<Desktop<'_>, &'static str> {
    let (mut d, mut inside, mut app) = (Desktop::default(), false, false);
    for l in src.lines().map(str::trim) {
        if l.is_empty() || l.starts_with('#') { continue }
        if l.starts_with('[') { inside = l == "[Desktop Entry]"; continue }
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        if !inside || k.contains('[') { continue }
        match k {
            "Type" => app = v == "Application", "Name" => d.name = v, "Exec" => d.exec = v, "Icon" => d.icon = v,
            "Comment" => d.comment = v, "Categories" => d.categories = v, "MimeType" => d.mime = v,
            "Terminal" => d.terminal = flag(v), "Hidden" | "NoDisplay" => d.hidden |= flag(v), _ => {}
        }
    }
    if !app { return Err("not an application") }
    if d.name.is_empty() { return Err("missing Name") }
    if d.exec.is_empty() { return Err("missing Exec") }
    Ok(d)
}
/// Caminho (como o iterador de `tar` o entrega, sem `./`) de uma entrada `.desktop` de pacote.
pub fn is_desktop_path(p: &str) -> bool { p.starts_with("usr/share/applications/") && p.ends_with(".desktop") }
/// Argumentos de `Exec`: separa por espacos, aceita "aspas duplas", descarta codigos de campo (`%f`, `%U`...) e `%%` vira `%`.
pub struct ExecArgs<'a>(&'a str);
pub fn exec_args(exec: &str) -> ExecArgs<'_> { ExecArgs(exec) }
impl<'a> Iterator for ExecArgs<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        loop {
            let s = self.0.trim_start();
            if s.is_empty() { self.0 = s; return None }
            let (tok, rest) = if let Some(q) = s.strip_prefix('"') {
                match q.find('"') { Some(i) => (&q[..i], &q[i + 1..]), None => (q, "") }
            } else { match s.find(char::is_whitespace) { Some(i) => (&s[..i], &s[i..]), None => (s, "") } };
            self.0 = rest;
            let b = tok.as_bytes();
            if b.len() == 2 && b[0] == b'%' { if b[1] == b'%' { return Some("%") } if b[1].is_ascii_alphabetic() { continue } }
            return Some(tok);
        }
    }
}
#[cfg(test)] mod t {
    use super::*;
    const GBA: &str = include_str!("../../pkg/gba/rootfs/usr/share/applications/gba.desktop");
    #[test] fn parse_pacote_gba() {
        let d = parse(GBA).unwrap();
        assert_eq!((d.name, d.exec, d.icon, d.terminal, d.hidden), ("GBA", "gba %f", "gba", false, false));
        assert!(d.categories.contains("Emulator") && d.mime.contains("gba"));
    }
    #[test] fn ignora_localizado_e_outras_secoes() {
        let d = parse("# c\n[Desktop Entry]\nType=Application\nName=A\nName[pt]=B\nExec=x\n[Desktop Action n]\nName=Z\nExec=y\n").unwrap();
        assert_eq!((d.name, d.exec), ("A", "x"));
    }
    #[test] fn erros_e_oculto() {
        assert_eq!(parse("[Desktop Entry]\nType=Link\nName=A\nExec=x\n"), Err("not an application"));
        assert_eq!(parse("[Desktop Entry]\nType=Application\nExec=x\n"), Err("missing Name"));
        assert_eq!(parse("[Desktop Entry]\nType=Application\nName=A\n"), Err("missing Exec"));
        assert!(parse("[Desktop Entry]\nType=Application\nName=A\nExec=x\nNoDisplay=true\n").unwrap().hidden);
    }
    #[test] fn exec_e_caminho() {
        let v: Vec<&str> = exec_args("gba --x \"a b\" %f %% %U").collect();
        assert_eq!(v, ["gba", "--x", "a b", "%"]);
        assert!(is_desktop_path("usr/share/applications/gba.desktop") && !is_desktop_path("usr/bin/gba"));
    }
}
