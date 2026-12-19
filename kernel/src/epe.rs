//! P64: comando `epe` = instalador de apps `.epe` (formato em `kcore::epe`, testado no PC). Duplo clique no gerenciador de arquivos roda `epe install <arquivo>`.
//! Instala em /home/live/apps/<nome>/ (persistente, vai para a particao HOME) e cria o atalho /home/live/apps/bin/<nome>. NAO testado no hardware.
use crate::{fpk::VfsFs, home, tprintln, vfs};
use alloc::{format, string::String};
use kcore::epe;

/// Limite de leitura do pacote na RAM (o .epe inteiro e carregado antes de instalar).
const MAX_PKG: usize = 24 << 20;

fn install(cwd: &str, arg: &str) -> Result<(), String> {
    let p = vfs::norm(cwd, arg);
    let data = vfs::read_bytes_limited(&p, MAX_PKG).map_err(|e| format!("{}: {}", p, e))?;
    let e = epe::parse(&data).map_err(|m| format!("{}: {}", p, m))?;
    let n = epe::install(&mut VfsFs, &e).map_err(|m| format!("falha ao instalar: {}", m))?;
    let _ = home::save_bg(); // persiste (equivale a `sync`); sem particao HOME o app vale ate reiniciar
    tprintln!("{} {} instalado: {} arquivo(s) em {}/{}", e.name, e.version, n, epe::ROOT, e.name);
    if e.flags & epe::F_EXEC != 0 { tprintln!("executar: {}/{}/{}", epe::ROOT, e.name, e.exec) }
    Ok(())
}
pub fn run(cwd: &str, args: &[&str]) {
    let r = match args {
        ["install", f] | ["i", f] => install(cwd, f),
        ["list"] | [] => { let v = epe::list(&VfsFs); for n in &v { tprintln!("{}", n) } tprintln!("{} app(s) em {}", v.len(), epe::ROOT); Ok(()) }
        ["remove", n] | ["rm", n] => epe::uninstall(&mut VfsFs, n).map(|c| { let _ = home::save_bg(); tprintln!("{} removido ({} arquivos)", n, c) }).map_err(String::from),
        [f] if f.ends_with(".epe") => install(cwd, f),
        _ => Err("uso: epe install <arq.epe> | epe list | epe remove <nome>".into()),
    };
    if let Err(e) = r { tprintln!("epe: {}", e) }
}
