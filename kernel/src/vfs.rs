//! Sistema de arquivos virtual em memoria (tmpfs) com /proc, /etc e /dev gerados na hora. Nao ha disco: tudo some ao desligar.
use crate::{arch, kmod, mem, pit, shell, sync::IrqLock};
use alloc::{collections::BTreeMap, format, string::{String, ToString}, vec::Vec};
use core::sync::atomic::{AtomicUsize, Ordering};
use kcore::homefs::Ext;

#[derive(Clone, Copy, PartialEq, Eq)] pub enum Kind { Dir, File, Dev }
/// `File` = conteudo so na RAM (novo/alterado, ainda nao gravado); `Disk` = gravado no pendrive, com cache opcional na RAM.
enum Node { Dir, File(Vec<u8>), Disk(DiskFile), Proc(fn() -> String), Dev, Bin(&'static [u8]) }
static FS: IrqLock<BTreeMap<String, Node>> = IrqLock::new(BTreeMap::new());

pub fn norm(cwd: &str, p: &str) -> String {
    let mut b = [0u8; 256];
    match kcore::path::normalize(cwd, p, &mut b) { Ok(n) => String::from_utf8_lossy(&b[..n]).into_owned(), Err(_) => "/".to_string() }
}
fn parent(p: &str) -> &str { match p.rfind('/') { Some(0) | None => "/", Some(i) => &p[..i] } }

pub fn init() {
    FS.lock(|f| {
        f.insert("/".into(), Node::Dir);
        for d in ["/bin", "/boot", "/dev", "/etc", "/home", "/home/live", "/mnt", "/proc", "/root", "/tmp", "/usr", "/usr/share", "/var", "/var/log", "/dev/input"] { f.insert(d.into(), Node::Dir); }
        for d in ["console", "null", "zero", "tty", "tty1", "tty2", "tty3", "tty4", "tty5", "tty6", "kbd", "fb0", "snd", "dsp", "input/event0", "input/event1"] { f.insert(format!("/dev/{}", d), Node::Dev); }
        for b in ["grub.cfg", "ferrix.bin", "modules.pack"] { f.insert(format!("/boot/{}", b), Node::File(Vec::new())); }
        for (n, g) in [("cpuinfo", cpuinfo as fn() -> String), ("power", crate::power::proc_power), ("meminfo", meminfo), ("stat", stat), ("version", version), ("uptime", uptime), ("cmdline", cmdline), ("modules", modules), ("pci", pci), ("tasks", crate::task::proc_tasks), ("fb", crate::fb::info), ("wifi", crate::net::text), ("volume", crate::som::text), ("net", crate::net::info)] { f.insert(format!("/proc/{}", n), Node::Proc(g)); }
        f.entry("/etc/hostname".into()).or_insert(Node::File(b"ferrix\n".to_vec()));   // nao sobrescreve o que veio do pendrive
        f.entry("/etc/os-release".into()).or_insert(Node::File(format!("NAME=\"Ferrix\"\nVERSION=\"{}\"\nID=ferrix\nPRETTY_NAME=\"Ferrix {} Live\"\nHOME_URL=\"\"\n", crate::VERSION, crate::VERSION).into_bytes()));   // nao sobrescreve o que veio do pendrive
        f.entry("/etc/passwd".into()).or_insert(Node::File(b"root:x:0:0:root:/root:/bin/sh\nlive:x:1000:1000:Live session:/home/live:/bin/sh\n".to_vec()));   // nao sobrescreve o que veio do pendrive
        f.entry("/etc/issue".into()).or_insert(Node::File(format!("Ferrix {} \\l\n", crate::VERSION).into_bytes()));   // nao sobrescreve o que veio do pendrive
        f.entry("/etc/motd".into()).or_insert(Node::File(if installed() { b"Installed system: all changes are saved to the USB stick.\n".to_vec() } else { b"Live session: only /home and /root are saved to the USB stick.\n".to_vec() }));   // nao sobrescreve o que veio do pendrive
        f.entry("/etc/sudoers".into()).or_insert(Node::File(b"# usuarios que podem usar sudo (um por linha)\nroot\nlive\n".to_vec()));   // nao sobrescreve o que veio do pendrive
        f.entry("/etc/shells".into()).or_insert(Node::File(b"/bin/sh\n".to_vec()));   // nao sobrescreve o que veio do pendrive
        f.entry("/home/live/README".into()).or_insert(Node::File(b"Welcome to Ferrix.\nType 'help' to list the built-in commands.\n".to_vec()));   // nao sobrescreve o que veio do pendrive
        for c in crate::shell::COMMANDS { f.insert(format!("/bin/{}", c), Node::Dev); }
        for (n, d) in crate::uland::bins() { f.insert(format!("/bin/{}", n), Node::Bin(d)); }
        if let Some(d) = crate::uland::arquivo("rdesk") { f.insert(format!("/bin/rdesk"), Node::Bin(d)); } // desktop em Rust (make rdesk antes do make)
    })
}

pub fn kind(p: &str) -> Option<Kind> { crate::discos::ensure(p); FS.lock(|f| f.get(p).map(|n| match n { Node::Dir => Kind::Dir, Node::Dev => Kind::Dev, _ => Kind::File })) }
pub fn read(p: &str) -> Result<String, &'static str> {
    if let Some(v) = fetch_disk(p, usize::MAX)? { return Ok(String::from_utf8_lossy(&v).into_owned()) }
    FS.lock(|f| match f.get(p) { None => Err("No such file or directory"), Some(Node::Dir) => Err("Is a directory"), Some(Node::File(s)) => Ok(String::from_utf8_lossy(s).into_owned()), Some(Node::Proc(g)) => Ok(g()), Some(Node::Dev) | Some(Node::Bin(_)) | Some(Node::Disk(_)) => Ok(String::new()) })
}
/// Conteudo bruto (executaveis embutidos incluidos), para exec e read() dos processos de usuario.
pub fn read_bytes(p: &str) -> Result<Vec<u8>, &'static str> {
    crate::discos::ensure(p);
    if let Some(v) = fetch_disk(p, usize::MAX)? { return Ok(v) }
    FS.lock(|f| match f.get(p) { None => Err("No such file or directory"), Some(Node::Dir) => Err("Is a directory"), Some(Node::File(s)) => Ok(s.clone()), Some(Node::Proc(g)) => Ok(g().into_bytes()), Some(Node::Bin(b)) => Ok(b.to_vec()), Some(Node::Dev) | Some(Node::Disk(_)) => Ok(Vec::new()) })
}
/// Le bytes com limite antes de clonar o arquivo, evitando alocacao descontrolada em consumidores como o visualizador.
fn copy_limited(bytes: &[u8], max: usize) -> Result<Vec<u8>, &'static str> {
    if bytes.len() > max { return Err("File too large") }
    let mut out=Vec::new(); out.try_reserve_exact(bytes.len()).map_err(|_| "Out of memory")?; out.extend_from_slice(bytes); Ok(out)
}
/// Escreve `data` em `at` (ou no fim, com `append`) de um arquivo que ja esta na RAM, sem reler e regravar o arquivo todo (copiar/colar).
/// `None` = caso nao coberto (arquivo so no disco, /mnt, /proc): quem chama usa o caminho lento.
pub fn write_at(p: &str, at: usize, data: &[u8], append: bool) -> Option<Result<(), &'static str>> {
    if p.starts_with("/proc") || p.starts_with("/dev") || mnt_sub(p) || ro(p) { return None }
    let r = FS.lock(|f| match f.get_mut(p) {
        Some(Node::File(s)) => {
            let at = if append { s.len() } else { at };
            let end = match at.checked_add(data.len()) { Some(e) if e <= 32 * 1024 * 1024 => e, _ => return Some(Err("File too large")) };
            if s.len() < end { if s.try_reserve(end - s.len()).is_err() { return Some(Err("Out of memory")) } s.resize(end, 0) }
            s[at..end].copy_from_slice(data); Some(Ok(()))
        }
        _ => None,
    });
    if matches!(r, Some(Ok(()))) { crate::home::touch(p) }
    r
}
/// Como `read_bytes`, mas um arquivo frio (so no disco) vem em blocos de 64 KiB e cede a CPU entre eles: usado pelo execve, para o rx continuar redesenhando enquanto o programa e lido do pendrive.
pub fn read_bytes_yielding(p: &str) -> Result<Vec<u8>, &'static str> {
    crate::discos::ensure(p);
    if let Got::Cold(ext, len) = peek(p, usize::MAX)? {
        let mut v = Vec::new(); v.try_reserve_exact(len).map_err(|_| "Out of memory")?;
        let mut off = 0usize;
        while off < len { let n = (len - off).min(32 << 10); v.extend_from_slice(&crate::home::read_ext(&ext, off, n)?); off += n; crate::task::yield_cheap(); }
        cache_put(p, &ext, &v); return Ok(v)
    }
    read_bytes(p)
}
/// Pre-carga em segundo plano: quando ninguem esta pronto para rodar, le 16 KiB por vez dos programas
/// mais usados do HOME para o cache, assim abrir o GBA/3D nao toca mais no pendrive (BIOS trava a maquina inteira).
const PREFETCH: [&str; 6] = ["/home/live/gba", "/home/live/f3ddemo", "/home/live/demo.gba", "/home/live/sonic.gba", "/home/live/sonic1.gba", "/home/live/xrandr"];
struct Pf { path: &'static str, ext: Vec<Ext>, len: usize, off: usize, buf: Vec<u8> }
#[derive(Default)] struct PfState { idx: usize, cur: Option<Pf> }
static PF: IrqLock<PfState> = IrqLock::new(PfState { idx: 0, cur: None });
pub fn prefetch_step() {
    let mut st = PF.lock(|s| core::mem::take(s));
    if st.cur.is_none() {
        if st.idx < PREFETCH.len() {
            let p = PREFETCH[st.idx];
            match peek(p, CACHE_FILE_MAX) {
                Ok(Got::Cold(ext, len)) if len > 0 => {
                    let mut buf = Vec::new();
                    if buf.try_reserve_exact(len).is_ok() { st.cur = Some(Pf { path: p, ext, len, off: 0, buf }) } else { st.idx += 1 }
                }
                Ok(Got::No) => { if crate::pit::ticks() > 3000 { st.idx += 1 } }   // indice do HOME ainda pode nao ter carregado: so desiste depois de ~30 s
                _ => st.idx += 1,
            }
        }
    } else if let Some(pf) = st.cur.as_mut() {
        let n = (pf.len - pf.off).min(16 << 10);
        match crate::home::read_ext(&pf.ext, pf.off, n) {
            Ok(c) => {
                pf.buf.extend_from_slice(&c); pf.off += n;
                if pf.off >= pf.len { if let Some(d) = st.cur.take() { cache_put(d.path, &d.ext, &d.buf) } st.idx += 1 }
            }
            Err(_) => { st.cur = None; st.idx += 1 }
        }
    }
    PF.lock(|s| *s = st);
}
pub fn read_bytes_limited(p: &str, max: usize) -> Result<Vec<u8>, &'static str> {
    if let Some(v) = fetch_disk(p, max)? { return Ok(v) }
    FS.lock(|f| match f.get(p) {
        None => Err("No such file or directory"), Some(Node::Dir) => Err("Is a directory"),
        Some(Node::File(s)) => copy_limited(s, max),
        Some(Node::Proc(g)) => { let s=g(); copy_limited(s.as_bytes(), max) },
        Some(Node::Bin(b)) => copy_limited(b, max),
        Some(Node::Dev) | Some(Node::Disk(_)) => Ok(Vec::new()),
    })
}
pub fn list(p: &str) -> Result<Vec<(String, Kind)>, &'static str> {
    if p == "/mnt" { crate::discos::maybe_rescan() }
    match kind(p) { None => return Err("No such file or directory"), Some(Kind::Dir) => {} Some(_) => return Ok(Vec::new()) }
    let pre = if p == "/" { "/".to_string() } else { format!("{}/", p) };
    Ok(FS.lock(|f| f.iter().filter(|(k, _)| k.len() > pre.len() && k.starts_with(&pre) && !k[pre.len()..].contains('/'))
        .map(|(k, n)| (k[pre.len()..].to_string(), match n { Node::Dir => Kind::Dir, Node::Dev => Kind::Dev, _ => Kind::File })).collect()))
}

/// Quem pode escrever onde: root em qualquer lugar (menos /proc, /dev); os demais so em /tmp e no proprio home.
pub fn can_write(uid: u32, p: &str) -> bool {
    if p == "/proc/wifi" || p == "/proc/volume" || p == "/proc/power" { return true }
    if p.starts_with("/proc") || p.starts_with("/dev") || p == "/" { return false }
    uid == 0 || p == "/tmp" || p.starts_with("/tmp/") || p == "/home/live" || p.starts_with("/home/live/")
}
fn check_parent(p: &str) -> Result<(), &'static str> {
    match kind(parent(p)) { Some(Kind::Dir) => Ok(()), Some(_) => Err("Not a directory"), None => Err("No such file or directory") }
}
/// /mnt (pendrives) e /roms sao somente leitura.
/// Dentro de um volume de /mnt (`/mnt/<vol>/...`): escrita vai para `discos` (FAT com escrita, P19).
fn mnt_sub(p: &str) -> bool { p.strip_prefix("/mnt/").map_or(false, |r| r.contains('/') && !r.ends_with('/')) }
fn ro(p: &str) -> bool { p == "/mnt" || (p.starts_with("/mnt/") && !mnt_sub(p)) || p == "/roms" || p.starts_with("/roms/") }
pub fn mkdir(p: &str) -> Result<(), &'static str> {
    if mnt_sub(p) { return crate::discos::mkdir(p) }
    if ro(p) { return Err("Read-only file system") }
    check_parent(p)?; if kind(p).is_some() { return Err("File exists") }
    FS.lock(|f| { f.insert(p.to_string(), Node::Dir); }); crate::home::touch(p); ev("mkdir", p); Ok(())
}
pub fn write(p: &str, data: &str, append: bool) -> Result<(), &'static str> {
    if p == "/proc/wifi" { crate::net::command(data); return Ok(()) }
    if p == "/proc/volume" { crate::som::command(data); return Ok(()) }
    if p == "/proc/power" { crate::power::refresh(); return Ok(()) }
    write_bytes(p, data.as_bytes(), append)
}
/// Escreve bytes sem conversao UTF-8; necessario para imagens e outros arquivos binarios.
pub fn write_bytes(p: &str, data: &[u8], append: bool) -> Result<(), &'static str> {
    if p == "/proc/power" { crate::power::refresh(); return Ok(()) }
    if p == "/proc/volume" { crate::som::command(core::str::from_utf8(data).map_err(|_| "Invalid UTF-8")?); return Ok(()) }
    if p == "/proc/wifi" { let text=core::str::from_utf8(data).map_err(|_| "Invalid UTF-8")?; crate::net::command(text); return Ok(()) }
    if mnt_sub(p) { if data.len() > 32 * 1024 * 1024 { return Err("File too large") } return crate::discos::write(p, data, append) }
    if ro(p) { return Err("Read-only file system") }
    if data.len() > 32 * 1024 * 1024 { return Err("File too large") }
    check_parent(p)?;
    if append { if let Some(mut all) = fetch_disk(p, 32 << 20)? { if all.len() + data.len() > 32 << 20 { return Err("File too large") } all.try_reserve(data.len()).map_err(|_| "Out of memory")?; all.extend_from_slice(data); return write_bytes(p, &all, false) } }
    crate::home::touch(p);
    if kind(p).is_none() { ev("criar", p) }
    FS.lock(|f| match f.get_mut(p) {
        Some(Node::Dir) => Err("Is a directory"), Some(Node::Proc(_)) | Some(Node::Bin(_)) => Err("Permission denied"), Some(Node::Dev) => Ok(()),
        Some(n @ Node::Disk(_)) => { let mut v = Vec::new(); v.try_reserve_exact(data.len()).map_err(|_| "Out of memory")?; v.extend_from_slice(data); let old = core::mem::replace(n, Node::File(v)); rel(&old); Ok(()) }
        Some(Node::File(s)) => { if append { let total=s.len().checked_add(data.len()).filter(|&n| n<=32*1024*1024).ok_or("File too large")?; s.try_reserve(total-s.len()).map_err(|_| "Out of memory")?; s.extend_from_slice(data) } else { let mut replacement=Vec::new(); replacement.try_reserve_exact(data.len()).map_err(|_| "Out of memory")?; replacement.extend_from_slice(data); *s=replacement; } Ok(()) }
        None => { let mut bytes=Vec::new(); bytes.try_reserve_exact(data.len()).map_err(|_| "Out of memory")?; bytes.extend_from_slice(data); f.insert(p.to_string(), Node::File(bytes)); Ok(()) }
    })
}
pub fn rm(p: &str, recursive: bool) -> Result<(), &'static str> {
    if let Some(n) = p.strip_prefix("/mnt/") { if !n.is_empty() && !n.contains('/') { return crate::discos::eject(n) } }
    if mnt_sub(p) { return crate::discos::remove(p, recursive) }
    if ro(p) { return Err("Read-only file system") }
    crate::home::touch(p);
    ev("apagar", p);
    match kind(p) {
        None => Err("No such file or directory"), Some(Kind::Dir) if !recursive => Err("Is a directory"),
        Some(Kind::Dir) => { let pre = format!("{}/", p); FS.lock(|f| { let ks: Vec<String> = f.keys().filter(|k| *k == p || k.starts_with(&pre)).cloned().collect(); for k in ks { if let Some(n) = f.remove(&k) { rel(&n) } } }); Ok(()) }
        Some(_) => { FS.lock(|f| { if let Some(n) = f.remove(p) { rel(&n) } }); Ok(()) }
    }
}

// ---- /home e /root em disco (inicio do bloco) ----
#[derive(Clone)] struct DiskFile { len: usize, ext: Vec<Ext>, cache: Option<Vec<u8>> }
static CACHED: AtomicUsize = AtomicUsize::new(0);
const CACHE_FILE_MAX: usize = 8 << 20;
fn cache_budget() -> usize { (shell::boot().heap_kib as usize * 1024 / 4).max(8 << 20) }
fn ev(op: &str, p: &str) { if !p.starts_with("/tmp/") { crate::klog::event("arquivo", format_args!("{} {}", op, p)) } }
/// Sistema instalado pelo Instalador (marca "FXIN" no setor de boot).
pub fn installed() -> bool { &crate::bios::boot_sector()[440..444] == b"FXIN" }
/// Faz parte da arvore do sistema (tudo menos o que e gerado ou montado a cada boot).
fn system_tree(k: &str) -> bool {
    k != "/" && !["/proc", "/dev", "/tmp", "/mnt", "/roms", "/boot", "/etc/os-release", "/etc/issue"].iter().any(|d| k.strip_prefix(d).map_or(false, |r| r.is_empty() || r.starts_with('/')))
}
/// Live: so /home e /root. Instalado: a arvore inteira.
pub fn persisted(k: &str) -> bool { k.starts_with("/home/") || k.starts_with("/root/") || (installed() && system_tree(k)) }
/// Pastas e arquivos da arvore do sistema (usado pelo Instalador); `true` = pasta.
pub fn tree() -> Vec<(String, bool)> {
    FS.lock(|f| f.iter().filter(|(k, n)| system_tree(k) && matches!(n, Node::Dir | Node::File(_) | Node::Disk(_))).map(|(k, n)| (k.clone(), matches!(n, Node::Dir))).collect())
}
/// Devolve ao HOME os setores de um no que sumiu (so reutilizados depois do proximo commit do indice).
fn rel(n: &Node) { if let Node::Disk(d) = n { crate::home::release(&d.ext) } }

enum Got { No, Data(Vec<u8>), Cold(Vec<Ext>, usize) }
fn peek(p: &str, max: usize) -> Result<Got, &'static str> {
    FS.lock(|f| match f.get(p) {
        Some(Node::Disk(d)) => {
            if d.len > max { return Err("File too large") }
            match &d.cache {
                Some(c) => { let mut v = Vec::new(); v.try_reserve_exact(c.len()).map_err(|_| "Out of memory")?; v.extend_from_slice(c); Ok(Got::Data(v)) }
                None => Ok(Got::Cold(d.ext.clone(), d.len)),
            }
        }
        _ => Ok(Got::No),
    })
}
/// Conteudo de um arquivo gravado no pendrive (le do disco se nao estiver em cache). `None` se `p` nao e `Disk`.
fn fetch_disk(p: &str, max: usize) -> Result<Option<Vec<u8>>, &'static str> {
    match peek(p, max)? {
        Got::No => Ok(None),
        Got::Data(v) => Ok(Some(v)),
        Got::Cold(ext, len) => { let v = crate::home::read_ext(&ext, 0, len)?; cache_put(p, &ext, &v); Ok(Some(v)) }
    }
}
fn cache_put(p: &str, ext: &[Ext], v: &[u8]) {
    if v.len() > CACHE_FILE_MAX { return }
    let ok = FS.lock(|f| match f.get_mut(p) {
        Some(Node::Disk(d)) if d.cache.is_none() && d.ext == ext && d.len == v.len() => { let mut c = Vec::new(); if c.try_reserve_exact(v.len()).is_err() { return false } c.extend_from_slice(v); d.cache = Some(c); true }
        _ => false,
    });
    if ok && CACHED.fetch_add(v.len(), Ordering::Relaxed) + v.len() > cache_budget() { trim() }
}
/// Solta caches (os arquivos continuam no pendrive) ate sobrar 3/4 do orcamento.
fn trim() {
    let goal = cache_budget() / 4 * 3;
    FS.lock(|f| {
        let mut tot: usize = f.values().map(|n| if let Node::Disk(DiskFile { cache: Some(c), .. }) = n { c.len() } else { 0 }).sum();
        for n in f.values_mut() { if tot <= goal { break } if let Node::Disk(d) = n { if let Some(c) = d.cache.take() { tot -= c.len() } } }
        CACHED.store(tot, Ordering::Relaxed);
    })
}
/// Tamanho sem ler o conteudo.
pub fn size(p: &str) -> Option<usize> {
    FS.lock(|f| f.get(p).map(|n| match n { Node::File(s) => s.len(), Node::Disk(d) => d.len, Node::Proc(g) => g().len(), Node::Bin(b) => b.len(), _ => 0 }))
}
/// Extents e tamanho de um arquivo que esta so no pendrive (para mmap sob demanda).
pub fn cold_file(p: &str) -> Option<(Vec<Ext>, usize)> {
    FS.lock(|f| match f.get(p) { Some(Node::Disk(d)) if d.cache.is_none() => Some((d.ext.clone(), d.len)), _ => None })
}
/// Le `n` bytes a partir de `off` (le so os setores necessarios de um arquivo no pendrive).
pub fn read_range(p: &str, off: usize, n: usize) -> Result<Vec<u8>, &'static str> {
    // arquivo na RAM (ou com cache): fatia direto, sem clonar o arquivo inteiro a cada bloco (antes era quadratico)
    let hot = FS.lock(|f| match f.get(p) {
        Some(Node::File(s)) => Some(s[off.min(s.len())..s.len().min(off.saturating_add(n))].to_vec()),
        Some(Node::Disk(d)) => d.cache.as_ref().map(|c| c[off.min(c.len())..c.len().min(off.saturating_add(n))].to_vec()),
        _ => None,
    });
    if let Some(v) = hot { return Ok(v) }
    let cold = FS.lock(|f| match f.get(p) { Some(Node::Disk(d)) if d.cache.is_none() => Some((d.ext.clone(), d.len)), _ => None });
    if let Some((ext, len)) = cold {
        if off >= len { return Ok(Vec::new()) }
        let n = n.min(len - off);
        if n <= 64 << 10 { return crate::home::read_ext(&ext, off, n) }
        // leitura grande (ex.: o gba pedindo a ROM inteira): pedacos de 32 KiB cedendo a CPU, e guarda no cache se foi o arquivo todo
        let mut v = Vec::new(); v.try_reserve_exact(n).map_err(|_| "Out of memory")?;
        let mut done = 0usize;
        while done < n { let c = (n - done).min(32 << 10); v.extend_from_slice(&crate::home::read_ext(&ext, off + done, c)?); done += c; crate::task::yield_cheap(); }
        if off == 0 && n == len { cache_put(p, &ext, &v) }
        return Ok(v);
    }
    let d = read_bytes(p)?;
    if off >= d.len() { return Ok(Vec::new()) }
    Ok(d[off..d.len().min(off + n)].to_vec())
}

/// Caminhos de /home e /root que so existem na RAM (novos ou alterados) e precisam ser gravados.
pub fn persisted_files() -> Result<Vec<String>, &'static str> {
    FS.lock(|f| { let mut v = Vec::new(); for (k, n) in f.iter() { if persisted(k) && matches!(n, Node::File(_)) { v.try_reserve(1).map_err(|_| "sem memoria")?; v.push(k.clone()) } } Ok(v) })
}
pub fn file_snapshot(p: &str) -> Result<Option<Vec<u8>>, &'static str> {
    FS.lock(|f| match f.get(p) {
        Some(Node::File(d)) => { let mut v = Vec::new(); v.try_reserve_exact(d.len()).map_err(|_| "sem memoria")?; v.extend_from_slice(d); Ok(Some(v)) }
        _ => Ok(None),
    })
}
/// Depois de gravar `snap` em `ext`: o no passa a `Disk` (a RAM do conteudo e liberada, ou fica como cache se for pequeno).
/// `false` se o arquivo mudou durante a gravacao (continua na RAM, sera gravado de novo).
pub fn file_committed(p: &str, snap: Vec<u8>, ext: Vec<Ext>) -> bool {
    let (ok, kept) = FS.lock(|f| match f.get_mut(p) {
        Some(n) => { let same = matches!(n, Node::File(s) if *s == snap); if !same { return (false, 0) }
            let len = snap.len(); let keep = len <= CACHE_FILE_MAX;
            *n = Node::Disk(DiskFile { len, ext, cache: if keep { Some(snap) } else { None } }); (true, if keep { len } else { 0 }) }
        None => (false, 0),
    });
    if kept > 0 && CACHED.fetch_add(kept, Ordering::Relaxed) + kept > cache_budget() { trim() }
    ok
}
/// Corpo do indice (todas as pastas e arquivos ja gravados) + `true` se sobrou arquivo so na RAM. `max` em bytes.
pub fn index_body(max: usize) -> Result<(Vec<u8>, bool), &'static str> {
    FS.lock(|f| {
        let mut out = Vec::new(); let mut left = false;
        for (k, n) in f.iter().filter(|(k, _)| persisted(k)) {
            match n {
                Node::Dir => kcore::homefs::put(&mut out, k, b'5', 0, &[])?,
                Node::Disk(d) => kcore::homefs::put(&mut out, k, b'0', d.len as u32, &d.ext)?,
                Node::File(_) => left = true,
                _ => {}
            }
            if out.len() + 1 > max { return Err("home: indice maior que o slot") }
        }
        out.try_reserve(512).map_err(|_| "sem memoria")?;
        out.push(0); out.resize((out.len() + 511) & !511, 0);
        Ok((out, left))
    })
}
/// Monta no tmpfs uma entrada lida do indice (sem ler o conteudo). `false` se nao for de /home ou /root.
pub fn mount_entry(path: &str, kind: u8, len: u32, ext: Vec<Ext>) -> bool {
    if !persisted(path) { return false }
    FS.lock(|f| { f.insert(path.to_string(), if kind == b'5' { Node::Dir } else { Node::Disk(DiskFile { len: len as usize, ext, cache: None }) }); });
    true
}
/// Monta uma entrada de /roms (particao FAT16 ROMS). Nao e `persisted`: nunca vai para o indice do HOME; escrever nela troca por copia na RAM.
/// Tira do mapa o no `path` e tudo que esta dentro dele (desmonta um volume de /mnt).
pub fn unmount(path: &str) { let pre = format!("{}/", path); FS.lock(|f| { let ks: Vec<String> = f.keys().filter(|k| *k == path || k.starts_with(&pre)).cloned().collect(); for k in ks { f.remove(&k); } }) }
pub fn mount_ro(path: &str, dir: bool, len: u32, ext: Vec<Ext>) {
    FS.lock(|f| { f.insert(path.to_string(), if dir { Node::Dir } else { Node::Disk(DiskFile { len: len as usize, ext, cache: None }) }); });
}
/// Formato antigo (tar inteiro): tira o conteudo padrao e insere cada entrada na RAM; o proximo save converte.
pub fn restore_begin() { FS.lock(|f| { f.remove("/home/live/README"); }) }
pub fn restore_entry(name: &str, kind: u8, data: Vec<u8>) -> bool {
    let p = format!("/{}", name);
    if !persisted(&p) { return false }
    FS.lock(|f| { f.insert(p, if kind == b'5' { Node::Dir } else { Node::File(data) }); });
    true
}
// ---- fim do bloco ----
pub fn rename(from: &str, to: &str) -> Result<(), &'static str> {
    if mnt_sub(from) && mnt_sub(to) { return crate::discos::rename(from, to) }
    if ro(from) || ro(to) { return Err("Read-only file system") }
    check_parent(to)?;
    if from == to { return Ok(()) }
    let pre = format!("{}/", from);
    if to.starts_with(&pre) { return Err("Invalid argument") }
    if kind(to) == Some(Kind::Dir) { return Err("Is a directory") }
    FS.lock(|f| {
        let keys: Vec<String> = f.keys().filter(|k| *k == from || k.starts_with(&pre)).cloned().collect();
        if keys.is_empty() { return Err("No such file or directory") }
        for k in keys { if let Some(n) = f.remove(&k) { if let Some(old) = f.insert(format!("{}{}", to, &k[from.len()..]), n) { rel(&old) } } }
        Ok(())
    })?;
    crate::home::touch(from); crate::home::touch(to); ev("renomear", &format!("{} -> {}", from, to)); Ok(())
}

// ---- arquivos de /proc ----
pub fn cpu_vendor() -> String { let (_, b, c, d) = arch::cpuid(0); let mut v = Vec::new(); for r in [b, d, c] { v.extend_from_slice(&r.to_le_bytes()) } String::from_utf8_lossy(&v).into_owned() }
pub fn cpu_brand() -> String {
    if arch::cpuid(0x8000_0000).0 < 0x8000_0004 { return String::new() }
    let mut v = Vec::new(); for l in 0x8000_0002..=0x8000_0004u32 { let (a, b, c, d) = arch::cpuid(l); for r in [a, b, c, d] { v.extend_from_slice(&r.to_le_bytes()) } }
    String::from_utf8_lossy(&v).trim_matches(|c| c == '\0' || c == ' ').to_string()
}
fn cpuinfo() -> String {
    let (eax, _, _, edx) = arch::cpuid(1);
    let (fam, model, step) = ((eax >> 8) & 0xF, ((eax >> 4) & 0xF) | ((eax >> 12) & 0xF0), eax & 0xF);
    let fl: Vec<&str> = [(0, "fpu"), (4, "tsc"), (5, "msr"), (6, "pae"), (8, "cx8"), (9, "apic"), (11, "sep"), (15, "cmov"), (23, "mmx"), (25, "sse"), (26, "sse2")].iter().filter(|(b, _)| edx >> b & 1 != 0).map(|x| x.1).collect();
    format!("processor\t: 0\nvendor_id\t: {}\ncpu family\t: {}\nmodel\t\t: {}\nmodel name\t: {}\nstepping\t: {}\nflags\t\t: {}\n", cpu_vendor(), fam, model, cpu_brand(), step, fl.join(" "))
}
fn meminfo() -> String {
    let b = shell::boot();
    format!("MemTotal:    {:>8} kB\nHeapTotal:   {:>8} kB\nHeapFree:    {:>8} kB\nFramesFree:  {:>8} kB\n", b.ram_kib, b.heap_kib, mem::heap_free() / 1024, mem::free_frames() * 4)
}
fn stat() -> String { kcore::cpu::proc_stat(pit::ticks(), crate::task::idle_ticks(), pit::HZ) }
fn version() -> String { format!("Ferrix version {} (rust, i686) #1 Live\n", crate::VERSION) }
fn uptime() -> String { let t = pit::ticks(); format!("{}.{:02} 0.00\n", t / pit::HZ, t % pit::HZ) }
fn cmdline() -> String { format!("/boot/ferrix.bin {}\n", shell::boot().cmdline) }
fn modules() -> String {
    kmod::rows(|rows| rows.iter().map(|r| format!("{} {} {}\n", r.name, r.kind, match r.st { kmod::St::Ok => "Live", kmod::St::Absent => "Absent", kmod::St::Fail => "Error" })).collect())
}
fn pci() -> String { crate::pci::all().iter().map(|d| format!("{:02x}:{:02x}.{} {:04x}: {:04x}:{:04x}\n", d.bus, d.dev, d.func, d.class >> 8, d.vendor, d.device)).collect() }
