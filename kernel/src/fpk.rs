//! Comando `pkg` (apelido `fpk`): gerenciador de pacotes .fpk. Logica em `kcore::pkgmgr` (testada no PC); aqui so a ligacao com o VFS e o terminal.
//! Banco em /var/lib/pkg, repositorio em /etc/pkg/repo (linha `DIR [sha256-fixado]`). /usr e tmpfs: a instalacao vale ate reiniciar.
use crate::vfs::{self, Kind};
use crate::tprintln;
use alloc::{format, string::{String, ToString}, vec::Vec};
use kcore::pkgmgr::{self as pm, Dep, Fs, Meta};

const CFG: &str = "/etc/pkg/repo";

pub(crate) struct VfsFs;
impl Fs for VfsFs {
    fn read(&self, p: &str) -> Result<Vec<u8>, &'static str> { vfs::read_bytes(p) }
    fn write(&mut self, p: &str, d: &[u8]) -> Result<(), &'static str> { vfs::write_bytes(p, d, false) }
    fn mkdir(&mut self, p: &str) -> Result<(), &'static str> { vfs::mkdir(p) }
    fn rm(&mut self, p: &str) -> Result<(), &'static str> {
        if vfs::kind(p) == Some(Kind::Dir) { if !self.list(p).is_empty() { return Err("Directory not empty") } vfs::rm(p, true) } else { vfs::rm(p, false) }
    }
    fn is_dir(&self, p: &str) -> Option<bool> { vfs::kind(p).map(|k| k == Kind::Dir) }
    fn list(&self, p: &str) -> Vec<String> { vfs::list(p).map(|v| v.into_iter().map(|(n, _)| n).collect()).unwrap_or_default() }
}

/// (diretorio, hash fixado) do repositorio configurado.
fn repo_cfg() -> Result<(String, Option<String>), &'static str> {
    let t = vfs::read(CFG).map_err(|_| "repositorio nao configurado (use: sudo pkg repo DIR [sha256])")?;
    let mut w = t.split_whitespace();
    let dir = w.next().ok_or("repositorio nao configurado")?;
    Ok((dir.trim_end_matches('/').to_string(), w.next().map(String::from)))
}
/// Le e verifica o INDEX do repositorio (sha256 do INDEX.sha256 e, se houver, o hash fixado).
fn load_repo() -> Result<(String, Vec<Meta>), String> {
    let (dir, pin) = repo_cfg()?;
    let idx = vfs::read_bytes(&format!("{}/INDEX", dir)).map_err(|e| format!("{}/INDEX: {}", dir, e))?;
    let sum = vfs::read(&format!("{}/INDEX.sha256", dir)).map_err(|e| format!("INDEX.sha256: {}", e))?;
    pm::check_index(&idx, &sum, pin.as_deref())?;
    let v = pm::parse_index(core::str::from_utf8(&idx).map_err(|_| "INDEX invalido")?)?;
    Ok((dir, v))
}
fn deps(args: &[&str]) -> Result<Vec<Dep>, &'static str> { args.iter().map(|a| Dep::parse(a)).collect() }
fn plural(n: usize) -> &'static str { if n == 1 { "" } else { "s" } }

fn cmd(uid: u32, cwd: &str, args: &[&str]) -> Result<(), String> {
    let root = |ok: Result<(), String>| if uid != 0 { Err("precisa de root (use sudo)".to_string()) } else { ok };
    match args {
        ["list"] => { let v = pm::installed(&VfsFs); for m in &v { tprintln!("{} {} {}{}", m.name, m.version, m.desc, if m.auto { " [auto]" } else { "" }) } tprintln!("{} pacote{} instalado{}", v.len(), plural(v.len()), plural(v.len())); Ok(()) }
        ["show", n] => {
            let m = pm::installed(&VfsFs).into_iter().find(|m| m.name == *n).ok_or(format!("'{}' nao esta instalado", n))?;
            tprintln!("{} {}{}\n{}\ndepende de: {}", m.name, m.version, if m.auto { " (instalado como dependencia)" } else { "" }, m.desc, if m.depends.is_empty() { "-".to_string() } else { m.deps_str() });
            let items = pm::owned(&VfsFs, n)?; for f in items.iter().filter(|x| !x.ends_with('/')) { tprintln!("  {}", f) } Ok(())
        }
        ["info", n] => {
            let (_, repo) = load_repo()?; let inst = pm::installed(&VfsFs);
            let mut any = false;
            for m in repo.iter().filter(|m| m.name == *n) {
                any = true;
                let st = inst.iter().find(|i| i.name == m.name).map(|i| format!("instalado {}", i.version)).unwrap_or("nao instalado".to_string());
                tprintln!("{} {} ({} bytes, {})\n{}\ndepende de: {}\nsha256: {}", m.name, m.version, m.size, st, m.desc, if m.depends.is_empty() { "-".to_string() } else { m.deps_str() }, pm::hex(&m.sha.unwrap_or([0; 32])));
            }
            if any { Ok(()) } else { Err(format!("'{}' nao esta no repositorio", n)) }
        }
        ["search", t] => {
            let (_, repo) = load_repo()?; let t = t.to_ascii_lowercase(); let inst = pm::installed(&VfsFs);
            for m in repo.iter().filter(|m| m.name.contains(t.as_str()) || m.desc.to_ascii_lowercase().contains(t.as_str())) {
                tprintln!("{} {} {}{}", m.name, m.version, m.desc, if inst.iter().any(|i| i.name == m.name) { " [instalado]" } else { "" })
            } Ok(())
        }
        ["repo"] => { let (d, p) = repo_cfg()?; tprintln!("{}{}", d, p.map(|p| format!(" (fixado {})", p)).unwrap_or_default()); Ok(()) }
        ["repo", rest @ ..] if !rest.is_empty() && rest.len() <= 2 => root((|| {
            let dir = vfs::norm(cwd, rest[0]);
            if vfs::kind(&dir) != Some(Kind::Dir) { return Err(format!("{}: nao e um diretorio", dir)) }
            let mut line = dir.clone(); if let Some(h) = rest.get(1) { if pm::unhex(h).is_none() { return Err("hash sha256 invalido (64 hex)".into()) } line = format!("{} {}", dir, h) }
            let mut f = VfsFs; if f.is_dir("/etc/pkg").is_none() { f.mkdir("/etc/pkg")? }
            f.write(CFG, format!("{}\n", line).as_bytes())?;
            let (_, v) = load_repo()?; tprintln!("repositorio: {} ({} pacote{})", dir, v.len(), plural(v.len())); Ok(())
        })()),
        ["install", rest @ ..] if !rest.is_empty() => root((|| {
            let mut f = VfsFs;
            // arquivos .fpk avulsos (terminam em .fpk) vs nomes do repositorio
            let (files, names): (Vec<&str>, Vec<&str>) = rest.iter().partition(|a| a.ends_with(".fpk"));
            let repo = load_repo();
            let mut done: Vec<(String, String, bool)> = Vec::new();
            for p in files {
                let b = vfs::read_bytes(&vfs::norm(cwd, p)).map_err(|e| format!("{}: {}", p, e))?;
                let (dir, r) = match &repo { Ok((d, r)) => (Some(d.as_str()), r.as_slice()), Err(_) => (None, &[][..]) };
                done.extend(pm::install_file(&mut f, dir, r, &b)?);
            }
            if !names.is_empty() { let (dir, r) = repo?; done.extend(pm::install_from_repo(&mut f, &dir, &r, &deps(&names)?)?) }
            for (n, v, a) in &done { tprintln!("instalado: {} {}{}", n, v, if *a { " (dependencia)" } else { "" }) }
            tprintln!("(vale ate reiniciar: /usr fica na RAM)"); Ok(())
        })()),
        ["remove", rest @ ..] if !rest.is_empty() => root((|| { for n in rest { let k = pm::remove(&mut VfsFs, n)?; tprintln!("removido: {} ({} arquivo{})", n, k, plural(k)) } Ok(()) })()),
        _ => { tprintln!("uso: pkg list | show NOME | info NOME | search TERMO | repo [DIR [SHA256]]\n     sudo pkg install NOME[>=VER]|ARQ.fpk... | sudo pkg remove NOME..."); Ok(()) }
    }
}

pub fn run(uid: u32, cwd: &str, args: &[&str]) {
    if let Err(e) = cmd(uid, cwd, args) { tprintln!("pkg: {}", e) }
}
