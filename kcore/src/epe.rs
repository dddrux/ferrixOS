//! P64: formato de instalador `.epe` (Ferrix Package Executable): um arquivo so com os arquivos do app + manifesto + SHA-256.
//! Duplo clique no pendrive -> `epe install` copia o app para `/home/live/apps/<nome>/` (persistente) sem precisar estar na imagem.
//! Layout (tudo little-endian): cabecalho de 128 B | corpo. Corpo = `count` entradas: [path_len u16][mode u16][data_len u32][path][dados].
//! Cabecalho: 0 "EPE1" | 4 versao_fmt u16 (=1) | 6 flags u16 | 8 count u32 | 12 body_len u32 | 16 sha256(corpo) [32] | 48 nome [24] | 72 versao [16] | 88 exec [32] | 120 reservado.
//! `exec` = caminho (relativo ao app) do binario principal; vira o atalho `/home/live/apps/bin/<nome>`. Sem hardware: testado no PC.
use crate::{pkgmgr::Fs, sha256::sha256};
use alloc::{format, string::{String, ToString}, vec::Vec};

pub const MAGIC: &[u8; 4] = b"EPE1";
pub const HDR: usize = 128;
pub const ROOT: &str = "/home/live/apps";
pub const MAX_FILES: u32 = 512;
pub const MAX_BODY: u32 = 64 << 20;
pub const F_EXEC: u16 = 1; // `exec` valido

#[derive(Debug, PartialEq, Eq)]
pub struct Entry<'a> { pub path: &'a str, pub mode: u16, pub data: &'a [u8] }
#[derive(Debug, PartialEq, Eq)]
pub struct Epe<'a> { pub name: String, pub version: String, pub exec: String, pub flags: u16, pub entries: Vec<Entry<'a>> }

fn u16le(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
fn u32le(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn cstr(b: &[u8]) -> String { let n = b.iter().position(|&c| c == 0).unwrap_or(b.len()); String::from_utf8_lossy(&b[..n]).to_string() }
/// Nome de app e de entrada: sem `..`, sem `/` inicial, sem NUL/`\\`, sem vazio; so ASCII imprimivel.
pub fn safe_rel(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && p.len() < 200 && p.bytes().all(|c| (0x20..0x7F).contains(&c) && c != b'\\')
        && p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}
pub fn safe_name(n: &str) -> bool { !n.is_empty() && n.len() < 24 && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c == b'.') && !n.starts_with('.') }

pub fn parse(b: &[u8]) -> Result<Epe<'_>, &'static str> {
    if b.len() < HDR || &b[..4] != MAGIC { return Err("nao e um arquivo .epe") }
    if u16le(b, 4) != 1 { return Err("versao do .epe nao suportada") }
    let (flags, count, blen) = (u16le(b, 6), u32le(b, 8), u32le(b, 12));
    if count == 0 || count > MAX_FILES || blen > MAX_BODY { return Err("cabecalho invalido") }
    let body = b.get(HDR..HDR + blen as usize).ok_or("arquivo truncado")?;
    if sha256(body)[..] != b[16..48] { return Err("SHA-256 nao confere (arquivo corrompido)") }
    let (name, version, exec) = (cstr(&b[48..72]), cstr(&b[72..88]), cstr(&b[88..120]));
    if !safe_name(&name) { return Err("nome de app invalido") }
    if flags & F_EXEC != 0 && !safe_rel(&exec) { return Err("exec invalido") }
    let (mut o, mut entries) = (0usize, Vec::new());
    for _ in 0..count {
        if o + 8 > body.len() { return Err("entrada truncada") }
        let (pl, mode, dl) = (u16le(body, o) as usize, u16le(body, o + 2), u32le(body, o + 4) as usize);
        o += 8;
        let end = o.checked_add(pl).and_then(|x| x.checked_add(dl)).ok_or("tamanho invalido")?;
        if end > body.len() { return Err("entrada truncada") }
        let path = core::str::from_utf8(&body[o..o + pl]).map_err(|_| "caminho nao e texto")?;
        if !safe_rel(path) { return Err("caminho inseguro no pacote") }
        entries.push(Entry { path, mode, data: &body[o + pl..end] });
        o = end;
    }
    if o != body.len() { return Err("lixo apos as entradas") }
    if flags & F_EXEC != 0 && !entries.iter().any(|e| e.path == exec) { return Err("exec nao esta no pacote") }
    Ok(Epe { name, version, exec, flags, entries })
}

/// Monta um .epe (usado nos testes; `tools/mkepe.py` faz o mesmo no PC).
pub fn build(name: &str, version: &str, exec: Option<&str>, files: &[(&str, u16, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    for (p, m, d) in files { body.extend_from_slice(&(p.len() as u16).to_le_bytes()); body.extend_from_slice(&m.to_le_bytes()); body.extend_from_slice(&(d.len() as u32).to_le_bytes()); body.extend_from_slice(p.as_bytes()); body.extend_from_slice(d) }
    let mut h = alloc::vec![0u8; HDR];
    h[..4].copy_from_slice(MAGIC); h[4..6].copy_from_slice(&1u16.to_le_bytes());
    h[6..8].copy_from_slice(&(if exec.is_some() { F_EXEC } else { 0 }).to_le_bytes());
    h[8..12].copy_from_slice(&(files.len() as u32).to_le_bytes()); h[12..16].copy_from_slice(&(body.len() as u32).to_le_bytes());
    h[16..48].copy_from_slice(&sha256(&body));
    for (o, s, n) in [(48, name, 24), (72, version, 16), (88, exec.unwrap_or(""), 32)] { let b = s.as_bytes(); h[o..o + b.len().min(n - 1)].copy_from_slice(&b[..b.len().min(n - 1)]) }
    h.extend_from_slice(&body); h
}

fn mkdirs<F: Fs>(fs: &mut F, full: &str) -> Result<(), &'static str> {
    let mut cur = String::new();
    for s in full.split('/').filter(|s| !s.is_empty()) { cur.push('/'); cur.push_str(s); if fs.is_dir(&cur).is_none() { fs.mkdir(&cur)? } }
    Ok(())
}
/// Instala em `ROOT/<nome>/`. Reinstalar sobrescreve (atualiza). Grava `EPEINFO` (nome/versao/arquivos) e o atalho `ROOT/bin/<nome>` (texto: caminho do exec).
/// Devolve o numero de arquivos copiados. Se falhar no meio, remove o que gravou nesta chamada (nao deixa app pela metade).
pub fn install<F: Fs>(fs: &mut F, e: &Epe) -> Result<usize, &'static str> {
    let base = format!("{}/{}", ROOT, e.name);
    let mut feitos: Vec<String> = Vec::new();
    let r = (|| -> Result<(), &'static str> {
        mkdirs(fs, &base)?; mkdirs(fs, &format!("{}/bin", ROOT))?;
        for en in &e.entries {
            let full = format!("{}/{}", base, en.path);
            if let Some(i) = full.rfind('/') { mkdirs(fs, &full[..i])? }
            fs.write(&full, en.data)?; feitos.push(full);
        }
        let mut info = format!("name={}\nversion={}\nfiles={}\n", e.name, e.version, e.entries.len());
        if e.flags & F_EXEC != 0 { info.push_str(&format!("exec={}/{}\n", base, e.exec)) }
        let ip = format!("{}/EPEINFO", base); fs.write(&ip, info.as_bytes())?; feitos.push(ip);
        if e.flags & F_EXEC != 0 { let lp = format!("{}/bin/{}", ROOT, e.name); fs.write(&lp, format!("{}/{}\n", base, e.exec).as_bytes())?; feitos.push(lp) }
        Ok(())
    })();
    match r { Ok(()) => Ok(e.entries.len()), Err(m) => { for f in feitos.iter().rev() { let _ = fs.rm(f); } Err(m) } }
}
/// Remove o app (arquivos listados + EPEINFO + atalho). Diretorios vazios sao removidos de baixo para cima.
pub fn uninstall<F: Fs>(fs: &mut F, name: &str) -> Result<usize, &'static str> {
    if !safe_name(name) { return Err("nome invalido") }
    let base = format!("{}/{}", ROOT, name);
    if fs.is_dir(&base) != Some(true) { return Err("app nao instalado") }
    fn rec<F: Fs>(fs: &mut F, d: &str, n: &mut usize) { for x in fs.list(d) { let p = format!("{}/{}", d, x); if fs.is_dir(&p) == Some(true) { rec(fs, &p, n) } else if fs.rm(&p).is_ok() { *n += 1 } } let _ = fs.rm(d); }
    let mut n = 0; rec(fs, &base, &mut n); let _ = fs.rm(&format!("{}/bin/{}", ROOT, name)); Ok(n)
}
/// Nomes dos apps instalados (diretorios em ROOT, menos `bin`).
pub fn list<F: Fs>(fs: &F) -> Vec<String> { fs.list(ROOT).into_iter().filter(|n| n != "bin" && fs.is_dir(&format!("{}/{}", ROOT, n)) == Some(true)).collect() }

#[cfg(test)]
mod t {
    use super::*;
    use alloc::collections::BTreeMap;
    #[derive(Default)] struct M(BTreeMap<String, Option<Vec<u8>>>, usize); // None = diretorio; 1.1 = falha a partir de N escritas (0 = nunca)
    impl Fs for M {
        fn read(&self, p: &str) -> Result<Vec<u8>, &'static str> { self.0.get(p).and_then(|x| x.clone()).ok_or("nao existe") }
        fn write(&mut self, p: &str, d: &[u8]) -> Result<(), &'static str> { if self.1 > 0 { if self.1 == 1 { return Err("disco cheio") } self.1 -= 1 } self.0.insert(p.to_string(), Some(d.to_vec())); Ok(()) }
        fn mkdir(&mut self, p: &str) -> Result<(), &'static str> { self.0.insert(p.to_string(), None); Ok(()) }
        fn rm(&mut self, p: &str) -> Result<(), &'static str> { self.0.remove(p).map(|_| ()).ok_or("nao existe") }
        fn is_dir(&self, p: &str) -> Option<bool> { self.0.get(p).map(|v| v.is_none()) }
        fn list(&self, p: &str) -> Vec<String> { let pre = format!("{}/", p); self.0.keys().filter_map(|k| k.strip_prefix(&pre)).filter(|r| !r.contains('/')).map(|r| r.to_string()).collect() }
    }
    fn exemplo() -> Vec<u8> { build("rustcraft", "0.1.0", Some("bin/rustcraft"), &[("bin/rustcraft", 0o755, b"\x7fELFxx"), ("assets/a.txt", 0o644, b"oi")]) }
    #[test] fn ida_e_volta() { let b = exemplo(); let e = parse(&b).unwrap(); assert_eq!(e.name, "rustcraft"); assert_eq!(e.entries.len(), 2); assert_eq!(e.entries[1].data, b"oi"); assert_eq!(e.exec, "bin/rustcraft"); }
    #[test] fn feito_pelo_python() { let b = include_bytes!("../testdata/exemplo.epe"); let e = parse(b).unwrap(); assert_eq!(e.name, "demo"); assert_eq!(e.version, "0.1.0"); assert_eq!(e.exec, "bin/demo"); assert_eq!(e.entries.len(), 2); assert_eq!(e.entries[0].path, "assets/a.txt"); assert_eq!(e.entries[1].mode, 0o755); }
    #[test] fn corrompido() { let mut b = exemplo(); let n = b.len(); b[n - 1] ^= 1; assert_eq!(parse(&b).unwrap_err(), "SHA-256 nao confere (arquivo corrompido)"); assert!(parse(&b[..60]).is_err()); assert!(parse(&b[..n - 3]).is_err()); }
    #[test] fn inseguro() {
        for p in ["../x", "/etc/passwd", "a/../b", "a//b", "", "a\\b"] { assert!(!safe_rel(p), "{}", p); }
        let b = build("x", "1", None, &[("../evil", 0o644, b"x")]); assert_eq!(parse(&b).unwrap_err(), "caminho inseguro no pacote");
        let b = build("../x", "1", None, &[("a", 0o644, b"x")]); assert!(parse(&b).is_err());
        let b = build("x", "1", Some("nao/existe"), &[("a", 0o644, b"x")]); assert_eq!(parse(&b).unwrap_err(), "exec nao esta no pacote");
    }
    #[test] fn instala_e_remove() {
        let b = exemplo(); let e = parse(&b).unwrap(); let mut fs = M::default();
        assert_eq!(install(&mut fs, &e), Ok(2));
        assert_eq!(fs.read("/home/live/apps/rustcraft/assets/a.txt").unwrap(), b"oi");
        assert!(String::from_utf8(fs.read("/home/live/apps/bin/rustcraft").unwrap()).unwrap().starts_with("/home/live/apps/rustcraft/bin/rustcraft"));
        assert_eq!(list(&fs), alloc::vec!["rustcraft".to_string()]);
        assert_eq!(install(&mut fs, &e), Ok(2)); // atualizar
        assert!(uninstall(&mut fs, "rustcraft").unwrap() >= 3);
        assert!(fs.read("/home/live/apps/bin/rustcraft").is_err()); assert!(list(&fs).is_empty());
        assert_eq!(uninstall(&mut fs, "rustcraft"), Err("app nao instalado"));
    }
    #[test] fn falha_no_meio_desfaz() { let b = exemplo(); let e = parse(&b).unwrap(); let mut fs = M::default(); fs.1 = 2; assert_eq!(install(&mut fs, &e), Err("disco cheio")); assert!(fs.read("/home/live/apps/rustcraft/bin/rustcraft").is_err()); }
}
