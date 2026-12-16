//! Gerenciador de pacotes `pkg` (nucleo, sem hardware). Formato .fpk = tar (ver `tar`) com `FPKINFO`.
//! Banco: `/var/lib/pkg/<nome>`. Repositorio local: diretorio com `INDEX`, `INDEX.sha256` e os .fpk.
//! Tudo passa pelo trait `Fs`, entao instalar/remover e testado no PC com um FS em memoria.
use crate::{sha256::sha256, tar};
use alloc::{format, string::{String, ToString}, vec::Vec};
use core::cmp::Ordering;

pub const DB: &str = "/var/lib/pkg";

// ---------- versoes e dependencias ----------
/// Compara versoes por segmentos (`.`, `-`, `+`, `_`): numero x numero numericamente, texto lexicografico, numero > texto.
pub fn vercmp(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.split(|c| matches!(c, '.' | '-' | '+' | '_')), b.split(|c| matches!(c, '.' | '-' | '+' | '_')));
    loop {
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (p, q) => {
                let (p, q) = (p.unwrap_or("0"), q.unwrap_or("0"));
                let o = match (p.parse::<u64>(), q.parse::<u64>()) {
                    (Ok(m), Ok(n)) => m.cmp(&n),
                    (Ok(_), Err(_)) => Ordering::Greater,
                    (Err(_), Ok(_)) => Ordering::Less,
                    _ => p.cmp(q),
                };
                if o != Ordering::Equal { return o }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dep { pub name: String, pub op: String, pub ver: String }
impl Dep {
    /// `nome`, `nome>=1.2`, `nome=1.0`, `nome<2` (ops: >= <= > < =).
    pub fn parse(s: &str) -> Result<Dep, &'static str> {
        let s = s.trim();
        let i = s.find(|c| matches!(c, '<' | '>' | '=')).unwrap_or(s.len());
        let name = s[..i].trim();
        if !valid_name(name) { return Err("dependencia invalida") }
        let rest = s[i..].trim();
        if rest.is_empty() { return Ok(Dep { name: name.into(), op: String::new(), ver: String::new() }) }
        let n = rest.find(|c| !matches!(c, '<' | '>' | '=')).unwrap_or(rest.len());
        let (op, ver) = (&rest[..n], rest[n..].trim());
        if !matches!(op, ">=" | "<=" | ">" | "<" | "=") || ver.is_empty() { return Err("dependencia invalida") }
        Ok(Dep { name: name.into(), op: op.into(), ver: ver.into() })
    }
    pub fn ok(&self, v: &str) -> bool {
        if self.op.is_empty() { return true }
        let o = vercmp(v, &self.ver);
        match self.op.as_str() { ">=" => o != Ordering::Less, "<=" => o != Ordering::Greater, ">" => o == Ordering::Greater, "<" => o == Ordering::Less, _ => o == Ordering::Equal }
    }
    pub fn show(&self) -> String { format!("{}{}{}", self.name, self.op, self.ver) }
}
pub fn valid_name(n: &str) -> bool { !n.is_empty() && n.len() <= 48 && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c == b'.') && !n.starts_with('.') }
fn valid_ver(v: &str) -> bool { !v.is_empty() && v.len() <= 32 && v.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'+' | b'_')) }

// ---------- metadados (FPKINFO / bloco do INDEX / registro do banco) ----------
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub name: String, pub version: String, pub desc: String, pub depends: Vec<Dep>,
    pub file: String, pub size: u32, pub sha: Option<[u8; 32]>, // so no INDEX
    pub auto: bool, // so no banco: instalado como dependencia
}
pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{:02x}", x)).collect() }
pub fn unhex(s: &str) -> Option<[u8; 32]> {
    let s = s.trim();
    if s.len() != 64 { return None }
    let mut o = [0u8; 32];
    for i in 0..32 { o[i] = u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()?; }
    Some(o)
}
impl Meta {
    /// Le um bloco `chave: valor` (FPKINFO, entrada de INDEX ou registro do banco).
    pub fn parse(t: &str) -> Result<Meta, &'static str> {
        let f = |k| tar::field(t, k);
        let name = f("name").ok_or("sem name")?;
        let version = f("version").ok_or("sem version")?;
        if !valid_name(name) { return Err("nome invalido") }
        if !valid_ver(version) { return Err("versao invalida") }
        let mut depends = Vec::new();
        for d in f("depends").unwrap_or("").split(',').filter(|d| !d.trim().is_empty()) { depends.push(Dep::parse(d)?) }
        let sha = match f("sha256") { Some(h) => Some(unhex(h).ok_or("sha256 invalido")?), None => None };
        Ok(Meta { name: name.into(), version: version.into(), desc: f("desc").unwrap_or("").replace('\n', " "), depends,
            file: f("file").unwrap_or("").into(), size: f("size").and_then(|s| s.parse().ok()).unwrap_or(0), sha, auto: f("auto") == Some("1") })
    }
    pub fn deps_str(&self) -> String { self.depends.iter().map(|d| d.show()).collect::<Vec<_>>().join(",") }
    fn block(&self) -> String {
        let mut s = format!("name: {}\nversion: {}\ndesc: {}\ndepends: {}\n", self.name, self.version, self.desc, self.deps_str());
        if !self.file.is_empty() { s += &format!("file: {}\nsize: {}\n", self.file, self.size) }
        if let Some(h) = &self.sha { s += &format!("sha256: {}\n", hex(h)) }
        s
    }
}

// ---------- indice do repositorio ----------
/// Entradas separadas por linha em branco. Erro em qualquer entrada invalida o indice inteiro.
pub fn parse_index(t: &str) -> Result<Vec<Meta>, &'static str> {
    let mut v: Vec<Meta> = Vec::new();
    for blk in t.split("\n\n").filter(|b| !b.trim().is_empty()) {
        let m = Meta::parse(blk)?;
        if m.file.is_empty() || m.file.contains('/') || m.file.starts_with('.') || m.sha.is_none() { return Err("entrada de indice incompleta") }
        v.push(m);
    }
    Ok(v)
}
pub fn make_index(v: &[Meta]) -> String { v.iter().map(|m| m.block()).collect::<Vec<_>>().join("\n") }
/// Confere o INDEX contra o conteudo de `INDEX.sha256` (e contra `pin`, se o usuario fixou um hash).
pub fn check_index(index: &[u8], sha_file: &str, pin: Option<&str>) -> Result<(), &'static str> {
    let want = unhex(sha_file.split_whitespace().next().unwrap_or("")).ok_or("INDEX.sha256 invalido")?;
    let got = sha256(index);
    if got != want { return Err("indice corrompido (sha256 nao confere)") }
    if let Some(p) = pin { if unhex(p) != Some(got) { return Err("indice nao confere com o hash fixado") } }
    Ok(())
}
/// Maior versao disponivel de `nome` que satisfaz `d`.
fn best<'a>(repo: &'a [Meta], d: &Dep) -> Option<&'a Meta> {
    repo.iter().filter(|m| m.name == d.name && d.ok(&m.version)).max_by(|a, b| vercmp(&a.version, &b.version))
}

// ---------- resolucao ----------
#[derive(Debug, PartialEq)]
pub enum RErr { Missing(String), Version(String), Cycle(String) }
impl RErr {
    pub fn msg(&self) -> String {
        match self { RErr::Missing(n) => format!("pacote '{}' nao encontrado", n), RErr::Version(d) => format!("nenhuma versao satisfaz {}", d), RErr::Cycle(n) => format!("dependencia circular em '{}'", n) }
    }
}
/// Ordem de instalacao (dependencias primeiro) para atender `want`. Pacotes ja instalados que satisfazem a restricao ficam de fora.
/// `bool` = true quando entrou so como dependencia (auto). `extra` = pacote local fora do repo (instalacao de arquivo .fpk).
pub fn resolve<'a>(want: &[Dep], installed: &[Meta], repo: &'a [Meta], extra: Option<&'a Meta>) -> Result<Vec<(&'a Meta, bool)>, RErr> {
    fn visit<'a>(d: &Dep, auto: bool, inst: &[Meta], repo: &'a [Meta], extra: Option<&'a Meta>, out: &mut Vec<(&'a Meta, bool)>, stack: &mut Vec<String>) -> Result<(), RErr> {
        if let Some(i) = inst.iter().find(|i| i.name == d.name) {
            if d.ok(&i.version) { return Ok(()) }
            return Err(RErr::Version(format!("{} (instalado: {})", d.show(), i.version)));
        }
        if out.iter().any(|(m, _)| m.name == d.name) { return Ok(()) }
        if stack.contains(&d.name) { return Err(RErr::Cycle(d.name.clone())) }
        let m = match extra { Some(e) if e.name == d.name && d.ok(&e.version) => e, _ => match best(repo, d) {
            Some(m) => m,
            None if repo.iter().any(|m| m.name == d.name) => return Err(RErr::Version(d.show())),
            None => return Err(RErr::Missing(d.name.clone())),
        } };
        stack.push(d.name.clone());
        for sub in &m.depends { visit(sub, true, inst, repo, extra, out, stack)? }
        stack.pop();
        out.push((m, auto));
        Ok(())
    }
    let (mut out, mut stack) = (Vec::new(), Vec::new());
    for d in want { visit(d, false, installed, repo, extra, &mut out, &mut stack)? }
    // pedido explicito nunca e "auto", mesmo se ja entrou antes como dependencia de outro
    for (m, a) in out.iter_mut() { if want.iter().any(|d| d.name == m.name) { *a = false } }
    Ok(out)
}
/// Pacotes instalados que dependem de `name` (impedem a remocao).
pub fn dependents<'a>(name: &str, installed: &'a [Meta]) -> Vec<&'a str> {
    installed.iter().filter(|m| m.name != name && m.depends.iter().any(|d| d.name == name)).map(|m| m.name.as_str()).collect()
}

// ---------- sistema de arquivos abstrato ----------
pub trait Fs {
    fn read(&self, p: &str) -> Result<Vec<u8>, &'static str>;
    fn write(&mut self, p: &str, d: &[u8]) -> Result<(), &'static str>;
    fn mkdir(&mut self, p: &str) -> Result<(), &'static str>;
    fn rm(&mut self, p: &str) -> Result<(), &'static str>; // arquivo ou diretorio vazio
    fn is_dir(&self, p: &str) -> Option<bool>; // None = nao existe
    fn list(&self, p: &str) -> Vec<String>; // nomes simples
}
/// Cria os diretorios que faltam em `full`. `made` guarda os que o pacote criou OU que outro pacote ja reivindicou (`shared`):
/// assim o diretorio so some quando o ultimo pacote que o usa for removido.
fn mkdirs<F: Fs>(fs: &mut F, full: &str, made: &mut Vec<String>, shared: &[String]) -> Result<(), &'static str> {
    for (i, _) in full.match_indices('/').skip(1).chain(core::iter::once((full.len(), ""))) {
        let d = &full[..i];
        if made.iter().any(|m| m == d) { continue }
        if fs.is_dir(d).is_none() { fs.mkdir(d)?; made.push(d.into()) } else if shared.iter().any(|m| m == d) { made.push(d.into()) }
    }
    Ok(())
}
pub fn installed<F: Fs>(fs: &F) -> Vec<Meta> {
    let mut v: Vec<Meta> = fs.list(DB).iter().filter_map(|n| Meta::parse(&String::from_utf8(fs.read(&format!("{}/{}", DB, n)).ok()?).ok()?).ok()).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}
/// Arquivos (`f`) e diretorios criados (`d`) de um pacote instalado, do registro do banco.
pub fn owned<F: Fs>(fs: &F, name: &str) -> Result<Vec<String>, &'static str> {
    let t = String::from_utf8(fs.read(&format!("{}/{}", DB, name)).map_err(|_| "nao instalado")?).map_err(|_| "registro invalido")?;
    Ok(t.lines().skip_while(|l| *l != "files:").skip(1).map(String::from).collect())
}

// ---------- instalar / remover ----------
/// Instala UM pacote a partir dos bytes do .fpk. Valida tudo antes de gravar; em erro desfaz o que gravou.
pub fn install_bytes<F: Fs>(fs: &mut F, b: &[u8], want_sha: Option<&[u8; 32]>, auto: bool) -> Result<Meta, String> {
    if let Some(w) = want_sha { if &sha256(b) != w { return Err("sha256 do pacote nao confere".into()) } }
    let mut meta = None;
    for e in tar::entries(b) {
        let e = e.map_err(|e| e.to_string())?;
        if e.name == "FPKINFO" { meta = Some(Meta::parse(core::str::from_utf8(e.data).map_err(|_| "FPKINFO invalido")?)?); continue }
        if e.name.is_empty() || e.name == "." { continue }
        if !tar::safe_path(e.name) || (e.kind != b'0' && e.kind != b'5') { return Err(format!("caminho ou tipo nao permitido: {}", e.name)) }
        if e.kind == b'0' && fs.is_dir(&format!("/{}", e.name)).is_some() { return Err(format!("arquivo ja existe: /{}", e.name)) }
    }
    let mut meta = meta.ok_or("pacote sem FPKINFO")?;
    meta.auto = auto;
    if fs.is_dir(&format!("{}/{}", DB, meta.name)).is_some() { return Err(format!("'{}' ja instalado", meta.name)) }
    let (mut files, mut dirs): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let shared: Vec<String> = installed(&*fs).iter().filter_map(|m| owned(&*fs, &m.name).ok()).flatten().filter(|x| x.ends_with('/')).map(|x| x.trim_end_matches('/').into()).collect();
    let r = (|| -> Result<(), &'static str> {
        mkdirs(fs, DB, &mut dirs, &[])?;
        for e in tar::entries(b) {
            let e = e.map_err(|_| "tar invalido")?;
            if !tar::safe_path(e.name) { continue }
            let full = format!("/{}", e.name);
            if e.kind == b'5' { mkdirs(fs, &full, &mut dirs, &shared)?; continue }
            if let Some(i) = full.rfind('/') { mkdirs(fs, &full[..i], &mut dirs, &shared)? }
            fs.write(&full, e.data)?; files.push(full);
        }
        let mut rec = meta.block();
        rec += &format!("auto: {}\nfiles:\n", auto as u8);
        for d in &dirs { if d != DB && !d.starts_with(&format!("{}/", DB)) { rec += &format!("{}/\n", d) } }
        for f in &files { rec += &format!("{}\n", f) }
        fs.write(&format!("{}/{}", DB, meta.name), rec.as_bytes())
    })();
    if let Err(e) = r {
        for f in &files { let _ = fs.rm(f); }
        for d in dirs.iter().rev() { let _ = fs.rm(d); }
        return Err(e.into());
    }
    Ok(meta)
}
/// Remove um pacote (recusa se outro instalado depende dele). Remove arquivos e os diretorios que ele criou, se ficarem vazios.
pub fn remove<F: Fs>(fs: &mut F, name: &str) -> Result<usize, String> {
    if !valid_name(name) { return Err("nome invalido".into()) }
    let inst = installed(&*fs);
    if !inst.iter().any(|m| m.name == name) { return Err(format!("'{}' nao esta instalado", name)) }
    let dep = dependents(name, &inst);
    if !dep.is_empty() { return Err(format!("necessario para: {}", dep.join(" "))) }
    let items = owned(&*fs, name)?;
    let mut n = 0;
    for f in items.iter().filter(|x| !x.ends_with('/')) { if fs.rm(f).is_ok() { n += 1 } }
    let mut dirs: Vec<&String> = items.iter().filter(|x| x.ends_with('/')).collect();
    dirs.sort_by(|a, b| b.len().cmp(&a.len())); // mais fundo primeiro
    for d in dirs { let d = d.trim_end_matches('/'); if fs.list(d).is_empty() { let _ = fs.rm(d); } }
    fs.rm(&format!("{}/{}", DB, name))?;
    Ok(n)
}
/// Instala `want` do repositorio `dir` (INDEX ja verificado em `repo`), dependencias primeiro. Devolve (nome, versao, auto) instalados.
pub fn install_from_repo<F: Fs>(fs: &mut F, dir: &str, repo: &[Meta], want: &[Dep]) -> Result<Vec<(String, String, bool)>, String> {
    let inst = installed(&*fs);
    let plan = resolve(want, &inst, repo, None).map_err(|e| e.msg())?;
    let mut done = Vec::new();
    for (m, auto) in plan {
        let b = fs.read(&format!("{}/{}", dir, m.file)).map_err(|e| format!("{}: {}", m.file, e))?;
        let got = install_bytes(fs, &b, m.sha.as_ref(), auto)?;
        if got.name != m.name || got.version != m.version { let _ = remove(fs, &got.name); return Err(format!("{} nao e o pacote anunciado no indice", m.file)) }
        done.push((got.name, got.version, auto));
    }
    Ok(done)
}
/// Instala um .fpk avulso; as dependencias dele precisam estar instaladas ou no repo.
pub fn install_file<F: Fs>(fs: &mut F, dir: Option<&str>, repo: &[Meta], b: &[u8]) -> Result<Vec<(String, String, bool)>, String> {
    let mut m = None;
    for e in tar::entries(b) { let e = e.map_err(|e| e.to_string())?; if e.name == "FPKINFO" { m = Some(Meta::parse(core::str::from_utf8(e.data).map_err(|_| "FPKINFO invalido")?)?); break } }
    let m = m.ok_or("pacote sem FPKINFO")?;
    let inst = installed(&*fs);
    if inst.iter().any(|i| i.name == m.name) { return Err(format!("'{}' ja instalado", m.name)) }
    let want = [Dep { name: m.name.clone(), op: "=".into(), ver: m.version.clone() }];
    let plan = resolve(&want, &inst, repo, Some(&m)).map_err(|e| e.msg())?;
    let mut done = Vec::new();
    for (p, auto) in plan {
        let got = if p.name == m.name { install_bytes(fs, b, None, false)? } else {
            let dir = dir.ok_or("repositorio nao configurado")?;
            let pb = fs.read(&format!("{}/{}", dir, p.file)).map_err(|e| format!("{}: {}", p.file, e))?;
            install_bytes(fs, &pb, p.sha.as_ref(), auto)?
        };
        done.push((got.name, got.version, auto));
    }
    Ok(done)
}

#[cfg(test)]
mod t {
    use super::*;
    use alloc::collections::BTreeMap;
    use alloc::vec;

    #[derive(Default)] struct Mem { f: BTreeMap<String, Option<Vec<u8>>>, fail_write: Option<String> } // None = diretorio
    impl Mem { fn new() -> Mem { let mut m = Mem::default(); for d in ["/", "/var", "/usr"] { m.f.insert(d.into(), None); } m.f.insert("/var/lib".into(), None); m } }
    impl Fs for Mem {
        fn read(&self, p: &str) -> Result<Vec<u8>, &'static str> { self.f.get(p).cloned().flatten().ok_or("No such file") }
        fn write(&mut self, p: &str, d: &[u8]) -> Result<(), &'static str> { if self.fail_write.as_deref() == Some(p) { return Err("disco cheio") } self.f.insert(p.into(), Some(d.to_vec())); Ok(()) }
        fn mkdir(&mut self, p: &str) -> Result<(), &'static str> { self.f.insert(p.into(), None); Ok(()) }
        fn rm(&mut self, p: &str) -> Result<(), &'static str> { self.f.remove(p).map(|_| ()).ok_or("No such file") }
        fn is_dir(&self, p: &str) -> Option<bool> { self.f.get(p).map(|x| x.is_none()) }
        fn list(&self, p: &str) -> Vec<String> { let pre = format!("{}/", p); self.f.keys().filter_map(|k| k.strip_prefix(&pre).filter(|r| !r.contains('/') && !r.is_empty()).map(String::from)).collect() }
    }
    fn tarb(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (n, d) in files {
            let mut h = [0u8; 512];
            h[..n.len()].copy_from_slice(n.as_bytes()); h[100..107].copy_from_slice(b"0000755");
            h[124..135].copy_from_slice(format!("{:011o}", d.len()).as_bytes()); h[156] = if n.ends_with('/') { b'5' } else { b'0' };
            h[148..156].fill(b' ');
            let s: u32 = h.iter().map(|&c| c as u32).sum();
            h[148..155].copy_from_slice(format!("{:06o}\0", s).as_bytes()); h[155] = b' ';
            out.extend_from_slice(&h); out.extend_from_slice(d); out.resize(out.len().div_ceil(512) * 512, 0);
        }
        out.extend_from_slice(&[0u8; 1024]); out
    }
    fn fpk(name: &str, ver: &str, deps: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let info = format!("name: {}\nversion: {}\ndesc: pacote {}\ndepends: {}\n", name, ver, name, deps);
        let mut v: Vec<(&str, &[u8])> = vec![("./FPKINFO", info.as_bytes())];
        v.extend_from_slice(files);
        tarb(&v)
    }
    /// repo em memoria: (arquivos .fpk em /repo, indice)
    fn repo(fs: &mut Mem, pk: &[(&str, &str, &str)]) -> Vec<Meta> {
        fs.f.insert("/repo".into(), None);
        let mut idx = Vec::new();
        for (n, v, d) in pk {
            let b = fpk(n, v, d, &[("./usr/", b""), (&format!("./usr/bin/{}", n), n.as_bytes())]);
            let mut m = Meta::parse(core::str::from_utf8(&tar_info(&b)).unwrap()).unwrap();
            m.file = format!("{}-{}.fpk", n, v); m.size = b.len() as u32; m.sha = Some(sha256(&b));
            fs.f.insert(format!("/repo/{}", m.file), Some(b)); idx.push(m);
        }
        let text = make_index(&idx);
        parse_index(&text).unwrap()
    }
    fn tar_info(b: &[u8]) -> Vec<u8> { tar::entries(b).next().unwrap().unwrap().data.to_vec() }
    fn d(s: &str) -> Dep { Dep::parse(s).unwrap() }
    fn names(v: &[(String, String, bool)]) -> Vec<&str> { v.iter().map(|x| x.0.as_str()).collect() }

    #[test] fn versoes() {
        assert_eq!(vercmp("1.10", "1.9"), Ordering::Greater); assert_eq!(vercmp("1.0", "1.0.0"), Ordering::Equal);
        assert_eq!(vercmp("2.0-rc1", "2.0"), Ordering::Less); assert_eq!(vercmp("1.2", "1.10"), Ordering::Less);
        assert!(d("a>=1.2").ok("1.10")); assert!(!d("a<1.2").ok("1.2")); assert!(d("a=1.0").ok("1.0.0")); assert!(d("a").ok("9"));
        assert!(Dep::parse("a>>1").is_err()); assert!(Dep::parse("a>=").is_err()); assert!(Dep::parse("../x").is_err());
    }
    #[test] fn indice_e_hash() {
        let mut fs = Mem::new(); let r = repo(&mut fs, &[("a", "1.0", "b>=1")]);
        let txt = make_index(&r);
        assert_eq!(parse_index(&txt).unwrap(), r);
        let h = hex(&sha256(txt.as_bytes()));
        assert!(check_index(txt.as_bytes(), &format!("{}  INDEX\n", h), None).is_ok());
        assert!(check_index(txt.as_bytes(), &h, Some(&h)).is_ok());
        assert!(check_index(txt.as_bytes(), &h, Some(&"0".repeat(64))).is_err());
        let adulterado = txt.replace("a-1.0.fpk", "x-1.0.fpk");
        assert!(check_index(adulterado.as_bytes(), &h, None).is_err());
        assert!(parse_index("name: a\nversion: 1\n").is_err()); // sem file/sha256
    }
    #[test] fn resolve_ordem_e_auto() {
        let mut fs = Mem::new(); let r = repo(&mut fs, &[("app", "2.0", "lib>=1.5,util"), ("lib", "1.4", ""), ("lib", "1.6", "base"), ("util", "1.0", "base"), ("base", "1.0", "")]);
        let p = resolve(&[d("app")], &[], &r, None).unwrap();
        let n: Vec<_> = p.iter().map(|(m, a)| (m.name.as_str(), m.version.as_str(), *a)).collect();
        assert_eq!(n, vec![("base", "1.0", true), ("lib", "1.6", true), ("util", "1.0", true), ("app", "2.0", false)]);
        let inst = vec![Meta { name: "base".into(), version: "1.0".into(), ..Default::default() }];
        assert_eq!(resolve(&[d("util")], &inst, &r, None).unwrap().len(), 1); // base ja instalado
    }
    #[test] fn resolve_erros() {
        let mut fs = Mem::new(); let r = repo(&mut fs, &[("a", "1", "b"), ("b", "1", "a"), ("c", "1", "zzz"), ("d", "1", "a>=5")]);
        assert_eq!(resolve(&[d("a")], &[], &r, None), Err(RErr::Cycle("a".into())));
        assert_eq!(resolve(&[d("c")], &[], &r, None), Err(RErr::Missing("zzz".into())));
        assert!(matches!(resolve(&[d("a>=9")], &[], &r, None), Err(RErr::Version(_))));
        assert!(matches!(resolve(&[d("nada")], &[], &r, None), Err(RErr::Missing(_))));
        let inst = vec![Meta { name: "a".into(), version: "1".into(), ..Default::default() }];
        assert!(matches!(resolve(&[d("d")], &inst, &r, None), Err(RErr::Version(_)))); // a instalado nao satisfaz >=5
    }
    #[test] fn instala_remove_com_dependencias() {
        let mut fs = Mem::new(); let r = repo(&mut fs, &[("app", "1.0", "lib"), ("lib", "1.0", "")]);
        let done = install_from_repo(&mut fs, "/repo", &r, &[d("app")]).unwrap();
        assert_eq!(names(&done), ["lib", "app"]); assert_eq!(done[0].2, true); assert_eq!(done[1].2, false);
        assert_eq!(fs.read("/usr/bin/app").unwrap(), b"app"); assert_eq!(fs.read("/usr/bin/lib").unwrap(), b"lib");
        let inst = installed(&fs); assert_eq!(inst.len(), 2); assert!(inst.iter().find(|m| m.name == "lib").unwrap().auto);
        assert!(owned(&fs, "app").unwrap().contains(&"/usr/bin/app".to_string()));
        assert!(remove(&mut fs, "lib").unwrap_err().contains("app")); // app depende de lib
        assert_eq!(remove(&mut fs, "app").unwrap(), 1); assert!(fs.is_dir("/usr/bin/app").is_none());
        assert_eq!(remove(&mut fs, "lib").unwrap(), 1);
        assert!(fs.is_dir("/usr/bin").is_none(), "diretorio criado pelo pacote some quando fica vazio");
        assert!(fs.is_dir("/usr").is_some()); assert!(installed(&fs).is_empty()); assert!(fs.list(DB).is_empty());
        assert!(remove(&mut fs, "app").is_err());
    }
    #[test] fn dir_compartilhado_so_some_no_ultimo() {
        let mut fs = Mem::new(); let r = repo(&mut fs, &[("a", "1", ""), ("b", "1", "")]);
        install_from_repo(&mut fs, "/repo", &r, &[d("a"), d("b")]).unwrap();
        remove(&mut fs, "a").unwrap(); assert!(fs.is_dir("/usr/bin").is_some()); // b ainda usa
        remove(&mut fs, "b").unwrap(); assert!(fs.is_dir("/usr/bin").is_none());
    }
    #[test] fn recusa_adulterado_e_colisao() {
        let mut fs = Mem::new(); let r = repo(&mut fs, &[("a", "1", "")]);
        let k = "/repo/a-1.fpk"; let mut b = fs.read(k).unwrap(); b[600] ^= 1; fs.f.insert(k.into(), Some(b));
        assert!(install_from_repo(&mut fs, "/repo", &r, &[d("a")]).unwrap_err().contains("sha256"));
        assert!(installed(&fs).is_empty() && fs.is_dir("/usr/bin").is_none());
        let mut fs = Mem::new(); let r = repo(&mut fs, &[("a", "1", "")]);
        fs.f.insert("/usr/bin".into(), None); fs.f.insert("/usr/bin/a".into(), Some(b"meu".to_vec()));
        assert!(install_from_repo(&mut fs, "/repo", &r, &[d("a")]).unwrap_err().contains("ja existe"));
        assert_eq!(fs.read("/usr/bin/a").unwrap(), b"meu"); // nao pisou
    }
    #[test] fn caminhos_perigosos() {
        for n in ["./etc/passwd", "./usr/../etc/x", "/usr/x"] {
            let b = fpk("evil", "1", "", &[(n, b"x")]); let mut fs = Mem::new();
            assert!(install_bytes(&mut fs, &b, None, false).is_err(), "{}", n);
            assert!(installed(&fs).is_empty());
        }
        let mut fs = Mem::new(); assert!(install_bytes(&mut fs, &tarb(&[("./usr/x", b"1")]), None, false).is_err()); // sem FPKINFO
    }
    #[test] fn rollback_em_falha_de_disco() {
        let mut fs = Mem::new();
        let b = fpk("a", "1", "", &[("./usr/bin/", b""), ("./usr/bin/x", b"1"), ("./usr/bin/y", b"2")]);
        fs.fail_write = Some("/usr/bin/y".into());
        assert!(install_bytes(&mut fs, &b, None, false).is_err());
        assert!(fs.is_dir("/usr/bin/x").is_none() && fs.is_dir("/usr/bin").is_none() && installed(&fs).is_empty());
    }
    #[test] fn arquivo_avulso_com_dependencia_no_repo() {
        let mut fs = Mem::new(); let r = repo(&mut fs, &[("lib", "1.0", "")]);
        let b = fpk("solo", "0.1", "lib>=1", &[("./usr/bin/solo", b"s")]);
        let done = install_file(&mut fs, Some("/repo"), &r, &b).unwrap();
        assert_eq!(names(&done), ["lib", "solo"]);
        let mut fs2 = Mem::new(); assert!(install_file(&mut fs2, None, &[], &b).is_err()); // dependencia sem repo
        assert!(install_file(&mut fs, Some("/repo"), &r, &b).is_err()); // ja instalado
    }
    #[test] fn nome_do_pacote_invalido() {
        let mut fs = Mem::new(); assert!(remove(&mut fs, "../x").is_err());
        assert!(Meta::parse("name: a/b\nversion: 1\n").is_err()); assert!(Meta::parse("name: a\nversion: 1 2\n").is_err());
    }
    /// Repositorio gerado de verdade por tools/mkfpk.py + tools/mkindex.py (kcore/testdata/repo).
    #[test] fn repo_gerado_pelas_ferramentas_python() {
        let mut fs = Mem::new(); fs.f.insert("/repo".into(), None);
        macro_rules! put { ($($n:literal),*) => { $( fs.f.insert(concat!("/repo/", $n).into(), Some(include_bytes!(concat!("../testdata/repo/", $n)).to_vec())); )* } }
        put!("app-0.5.fpk", "base-1.0.fpk", "lib-1.2.fpk");
        let (idx, sha) = (include_bytes!("../testdata/repo/INDEX"), include_str!("../testdata/repo/INDEX.sha256"));
        check_index(idx, sha, None).unwrap();
        let r = parse_index(core::str::from_utf8(idx).unwrap()).unwrap();
        assert_eq!(r.len(), 3);
        let done = install_from_repo(&mut fs, "/repo", &r, &[d("app")]).unwrap();
        assert_eq!(names(&done), ["base", "lib", "app"]);
        assert_eq!(fs.read("/usr/share/lib/dados.txt").unwrap(), b"dado lib\n");
        assert!(installed(&fs).iter().all(|m| m.auto == (m.name != "app")));
        assert!(remove(&mut fs, "base").is_err());
        for n in ["app", "lib", "base"] { remove(&mut fs, n).unwrap(); }
        assert!(fs.is_dir("/usr/share").is_none() && fs.is_dir("/usr/bin").is_none() && fs.is_dir("/usr").is_some());
    }
}
