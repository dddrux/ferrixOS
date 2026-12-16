//! `fpk list|install|remove`: pacotes .fpk (ver kcore::tar) instalados em /usr. O registro fica em /var/lib/fpk/<nome>.
//! /usr e tmpfs: a instalacao vale ate reiniciar.
use crate::{tprintln, vfs};
use alloc::{format, string::String};
use kcore::tar;

const DB: &str = "/var/lib/fpk";

fn install(path: &str) -> Result<String, &'static str> {
    let b = vfs::read_bytes(path)?;
    let mut name = None;
    // 1a passada: valida tudo antes de gravar qualquer coisa
    for e in tar::entries(&b) {
        let e = e?;
        if e.name == "FPKINFO" { name = tar::field(core::str::from_utf8(e.data).map_err(|_| "FPKINFO invalido")?, "name").map(String::from); continue }
        if e.name == "." || e.name.is_empty() { continue }
        if !tar::safe_path(e.name) || (e.kind != b'0' && e.kind != b'5') { return Err("pacote com caminho ou tipo nao permitido") }
        if e.kind == b'0' && vfs::kind(&format!("/{}", e.name)).is_some() { return Err("arquivo ja existe") }
    }
    let name = name.ok_or("sem FPKINFO")?;
    if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') { return Err("nome invalido") }
    if vfs::kind(&format!("{}/{}", DB, name)).is_some() { return Err("ja instalado") }
    for d in ["/var/lib", DB] { if vfs::kind(d).is_none() { vfs::mkdir(d)? } }
    let mut files = String::new();
    let r = (|| {
        for e in tar::entries(&b) {
            let e = e?;
            if !tar::safe_path(e.name) { continue }
            let full = format!("/{}", e.name);
            for (i, _) in full.match_indices('/').skip(1) { if vfs::kind(&full[..i]).is_none() { vfs::mkdir(&full[..i])? } }
            if e.kind == b'0' { vfs::write_bytes(&full, e.data, false)?; files.push_str(&full); files.push('\n') }
        }
        vfs::write(&format!("{}/{}", DB, name), &files, false)
    })();
    if let Err(e) = r { for f in files.lines() { let _ = vfs::rm(f, false); } return Err(e) }
    Ok(name)
}
fn remove(name: &str) -> Result<(), &'static str> {
    if name.contains('/') || name.starts_with('.') { return Err("nome invalido") }
    let db = format!("{}/{}", DB, name);
    for f in vfs::read(&db).map_err(|_| "nao instalado")?.lines() { let _ = vfs::rm(f, false); }
    vfs::rm(&db, false)
}

pub fn run(uid: u32, cwd: &str, args: &[&str]) {
    let r = match args {
        ["list"] => { for (n, _) in vfs::list(DB).unwrap_or_default() { tprintln!("{}", n) } Ok(()) }
        ["install" | "remove", _] if uid != 0 => Err("precisa de root (use sudo)"),
        ["install", p] => install(&vfs::norm(cwd, p)).map(|n| tprintln!("fpk: {} instalado (ate reiniciar)", n)),
        ["remove", n] => remove(n),
        _ => { tprintln!("uso: fpk list | install ARQUIVO.fpk | remove NOME"); Ok(()) }
    };
    if let Err(e) = r { tprintln!("fpk: {}", e) }
}
