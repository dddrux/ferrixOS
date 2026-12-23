//! ABI de syscalls do Linux i386 (`int 0x80`: eax = numero, args em ebx ecx edx esi edi ebp, retorno em eax, erro = -errno).
//! Processos, memoria, arquivos (fd.rs), poll/select e sockets AF_UNIX. Extras para Rust/musl em syscall_ext.rs (futex, getrandom, time64...). Ainda sem: sinais, epoll.
use crate::{kprintln, paging::{Kind, Shm}, task::{self, UFrame}};
use alloc::{string::String, sync::Arc, vec::Vec};

const EFAULT: i32 = -14; const ENOMEM: i32 = -12; const ENOSYS: i32 = -38; const ESRCH: i32 = -3; const EINVAL: i32 = -22;

/// Le `n` bytes da memoria do processo atual.
pub fn uread(p: u32, n: u32) -> Result<alloc::vec::Vec<u8>, i32> {
    // Limite conservador para evitar alocacoes arbitrarias controladas pelo ring 3.
    if n > (1 << 20) { return Err(EINVAL) }
    let a = task::cur().aspace.clone().ok_or(EFAULT)?;
    let mut b = Vec::new();
    b.try_reserve_exact(n as usize).map_err(|_| ENOMEM)?;
    b.resize(n as usize, 0);
    if a.get().read(p, &mut b) { Ok(b) } else { Err(EFAULT) }
}
pub fn user_str(p: u32) -> Result<String, i32> {
    let a = task::cur().aspace.clone().ok_or(EFAULT)?;
    if p < crate::paging::USER_LO || p >= crate::paging::USER_HI { return Err(EFAULT) }
    let b = a.get().read_cstr(p, 4095).ok_or(EFAULT)?;
    String::from_utf8(b).map_err(|_| EFAULT)
}
fn user_strv(mut p: u32) -> Result<Vec<String>, i32> {
    let mut v = Vec::new();
    if p == 0 { return Ok(v) }
    let a = task::cur().aspace.clone().ok_or(EFAULT)?;
    loop {
        if p < crate::paging::USER_LO || p.checked_add(4).filter(|&e| e <= crate::paging::USER_HI).is_none() { return Err(EFAULT) }
        let mut w = [0u8; 4];
        if !a.get().read(p, &mut w) { return Err(EFAULT) }
        let s = u32::from_le_bytes(w);
        if s == 0 { return Ok(v) }
        if v.len() >= 256 { return Err(-7) }
        v.try_reserve(1).map_err(|_| ENOMEM)?;
        v.push(user_str(s)?);
        p = p.checked_add(4).ok_or(EFAULT)?;
    }
}
pub fn put(p: u32, b: &[u8]) -> i32 { match task::cur().aspace.clone() { Some(a) if a.get().write(p, b) => 0, _ => EFAULT } }

fn sys_execve(f: &mut UFrame, path: u32, argv: u32, envp: u32) -> i32 {
    let r = (|| -> Result<(), i32> {
        let (p, av, ev) = (user_str(path)?, user_strv(argv)?, user_strv(envp)?);
        let img = crate::exec::load(&p, &av, &ev)?;
        crate::klog::event("exec", format_args!("pid={} {} {:?}", task::cur().tgid, p, av.get(1..).unwrap_or(&[])));
        let c = task::cur();
        let new = alloc::sync::Arc::new(crate::sync::Kcell::new(img.aspace));
        crate::paging::switch(Some(new.get().pd));
        let old = c.aspace.replace(new); drop(old);
        c.tls = 0; c.clear_tid = 0; c.name = p; crate::gdt::set_tls(0);
        let cs = f.tf.cs; let ds = 0x23;
        f.tf = unsafe { core::mem::zeroed() };
        f.tf.cs = cs; f.tf.eip = img.entry; f.tf.eflags = 0x202; f.tf.ds = ds; f.tf.es = ds; f.tf.fs = ds; f.esp = img.sp;
        Ok(())
    })();
    match r { Ok(()) => 0, Err(e) => e }
}
fn sys_wait4(pid: i32, st: u32, opt: u32) -> i32 {
    match task::wait(pid, opt & 1 != 0) {
        Err(e) => e, Ok(None) => 0,
        Ok(Some((t, status))) => { if st != 0 && put(st, &status.to_le_bytes()) != 0 { return EFAULT } t as i32 }
    }
}
/// Segmentos compartilhados nomeados: mmap(MAP_SHARED|MAP_ANONYMOUS) com fd = chave (!= -1) devolve o mesmo segmento a quem pedir a mesma chave (vive ate desligar).
static SHMS: crate::sync::IrqLock<Vec<(u32, Arc<Shm>)>> = crate::sync::IrqLock::new(Vec::new());
fn shm_get(key: u32, pages: usize) -> Option<Arc<Shm>> {
    if key == u32::MAX { return Shm::new(pages) }
    if let Some(s) = SHMS.lock(|v| v.iter().find(|e| e.0 == key).map(|e| e.1.clone())) { return if s.frames.len() >= pages { Some(s) } else { None } }
    let s = Shm::new(pages)?; SHMS.lock(|v| v.push((key, s.clone()))); Some(s)
}
fn sys_mmap(a: u32, len: u32, prot: u32, flags: u32, fd: u32, pgoff: u32) -> i32 {
    let Some(asp) = task::cur().aspace.clone() else { return EFAULT };
    let kind = if flags & 0x20 == 0 { match crate::fd::mmap_kind(fd, pgoff << 12, len) { Ok(k) => k, Err(e) => return e } } else if flags & 1 != 0 { match shm_get(fd, ((len + 0xFFF) >> 12) as usize) { Some(s) => Kind::Shared(s, 0), None => return ENOMEM } } else { Kind::Anon };
    match asp.get().map(a, len, prot & 7, kind, flags & 0x10 != 0) { Some(x) => x as i32, None => ENOMEM }
}
fn sys_uname(p: u32) -> i32 {
    let mut b = [0u8; 390];
    for (i, s) in ["Linux", "ferrix", "5.4.0-ferrix", "#1 Ferrix", "i686", "(none)"].iter().enumerate() { b[i * 65..i * 65 + s.len()].copy_from_slice(s.as_bytes()) }
    put(p, &b)
}

pub fn dispatch(tf: &mut crate::idt::TrapFrame) {
    if tf.cs & 3 != 3 { tf.eax = ENOSYS as u32; return }
    let f = unsafe { &mut *(tf as *mut crate::idt::TrapFrame as *mut UFrame) };
    let (a, b, c, d, e) = (f.tf.ebx, f.tf.ecx, f.tf.edx, f.tf.esi, f.tf.edi);
    crate::klog::poll();
    let me = task::cur();
    let r: i32 = match f.tf.eax {
        1 => task::exit_task(((a & 0xFF) << 8) as i32, false),
        252 => task::exit_task(((a & 0xFF) << 8) as i32, true),
        2 | 190 => task::do_fork(f, 17, 0, 0, 0, 0).map_or_else(|e| e, |t| t as i32),
        120 => task::do_fork(f, a, b, c, d, e).map_or_else(|e| e, |t| t as i32),
        11 => sys_execve(f, a, b, c),
        7 | 114 => sys_wait4(a as i32, b, c),
        4 => crate::fd::write(a, b, c), 3 => crate::fd::read(a, b, c),
        5 => match user_str(a) { Ok(p) => crate::fd::open(&p, b), Err(e) => e }, 295 => match user_str(b) { Ok(p) => crate::fd::open(&p, c), Err(e) => e },
        6 => crate::fd::close(a), 19 => crate::fd::lseek(a, b as i32, c), 54 => crate::fd::ioctl(a, b, c),
        41 => crate::fd::dup(a), 63 => crate::fd::dup2(a, b), 55 | 221 => crate::fd::fcntl(a, b, c),
        168 => crate::fd::poll(a, b, c as i32), 142 => crate::fd::select(a, b, c, d, e), 102 => crate::fd::socketcall(a, b),
        195 | 196 => match user_str(a) { Ok(p) => crate::fd::stat_path(&p, b), Err(e) => e }, 197 => crate::fd::fstat(a, b), 220 => crate::fd::getdents64(a, b, c),
        183 => { let w = me.cwd.clone(); if w.len() + 1 > b as usize { -34 } else { let mut v = w.into_bytes(); v.push(0); let n = v.len() as i32; if put(a, &v) == 0 { n } else { EFAULT } } }
        12 => match user_str(a) { Ok(p) => { let q = crate::vfs::norm(&me.cwd, &p); match crate::vfs::kind(&q) { Some(crate::vfs::Kind::Dir) => { me.cwd = q; 0 } Some(_) => -20, None => -2 } } Err(e) => e },
        40 => match user_str(a) { Ok(p) => { let q = crate::vfs::norm(&me.cwd, &p); if !crate::vfs::can_write(me.uid, &q) { -13 } else if crate::vfs::kind(&q) != Some(crate::vfs::Kind::Dir) { -20 } else if crate::vfs::list(&q).map_or(true, |l| !l.is_empty()) { -39 } else { crate::vfs::rm(&q, true).map_or(-2, |_| 0) } } Err(e) => e },
        39 => match user_str(a) { Ok(p) => { let q = crate::vfs::norm(&me.cwd, &p); if !crate::vfs::can_write(me.uid, &q) { -13 } else { crate::vfs::mkdir(&q).map_or(-17, |_| 0) } } Err(e) => e },
        10 => match user_str(a) { Ok(p) => { let q = crate::vfs::norm(&me.cwd, &p); if !crate::vfs::can_write(me.uid, &q) { -13 } else { crate::vfs::rm(&q, false).map_or(-2, |_| 0) } } Err(e) => e },
        36 => match crate::home::save_bg() { Ok(()) => 0, Err("sem particao HOME") => -19, Err(_) => -5 },
        38 => match (user_str(a), user_str(b)) { (Ok(x), Ok(y)) => { let (x, y) = (crate::vfs::norm(&me.cwd, &x), crate::vfs::norm(&me.cwd, &y)); if !crate::vfs::can_write(me.uid, &x) || !crate::vfs::can_write(me.uid, &y) { -13 } else { crate::vfs::rename(&x, &y).map_or(-22, |_| 0) } } (Err(e), _) | (_, Err(e)) => e },
        187 => crate::fd::sendfile(a, b),
        13 => { let t = crate::rtc::now(); crate::rtc::epoch(&t) as i32 }
        20 => me.tgid as i32, 224 => me.tid as i32, 64 => if me.ppid == u32::MAX { 0 } else { me.ppid as i32 },
        24 | 49 | 199 | 201 => me.uid as i32, 47 | 50 | 200 | 202 => me.gid as i32,
        45 => me.aspace.clone().map_or(EFAULT, |x| x.get().set_brk(a) as i32),
        192 => sys_mmap(a, b, c, d, e, f.tf.ebp),                                      // mmap2 (192); o antigo (90) usa struct: nao suportado -> mesmos args so em mmap2
        91 => me.aspace.clone().map_or(EFAULT, |x| if x.get().unmap(a, b) { 0 } else { EINVAL }),
        125 => me.aspace.clone().map_or(EFAULT, |x| if x.get().protect(a, b, c & 7) { 0 } else { ENOMEM }),
        #[cfg(feature="chrome")]
        505 => bridge::transfer(a,b,c),
        // 504 (URL, buf, max): pagina HTTP e links separados por NUL. Nunca interpreta comandos.
        504 => match user_str(a) {
            Ok(url) => {
                let page = crate::net::page(&url);
                if page.len() > c as usize { -28 }
                else if put(b, page.as_bytes()) == 0 { page.len() as i32 } else { EFAULT }
            }
            Err(e) => e,
        },
        // 503 (cmd, buf, max): roda uma linha do shell do tty e devolve a saida como texto (terminal grafico do rx). Devolve os bytes escritos.
        503 => match user_str(a) { Ok(line) => {
            let (user, home) = if me.uid == 0 { ("root", "/root") } else { ("live", "/home/live") };
            let mut s = crate::shell::Session { uid: me.uid, user: String::from(user), home: String::from(home), cwd: me.cwd.clone(), tty: 0, hist: Vec::new() };
            crate::console::capture_begin(); let _ = crate::shell::exec(&mut s, &line); let out = crate::console::capture_end();
            let n = out.len().min(c as usize);
            if n == 0 { 0 } else if put(b, &out.as_bytes()[..n]) == 0 { n as i32 } else { EFAULT } }
            Err(e) => e },
        500 => crate::installer::syscall(a, b, c),
        158 => { task::yield_cheap(); 0 }
        // reboot(magic1, magic2, cmd): 0x01234567 reinicia, 0x4321FEDC/0xCDEF0123 desligam (sincroniza log e HOME antes)
        88 => if a as u32 != 0xfee1_dead { EINVAL } else { match c as u32 {
            0x0123_4567 => { crate::klog::shutdown("reiniciar"); crate::arch::reboot() }
            0x4321_FEDC | 0xCDEF_0123 => { crate::klog::shutdown("desligar"); crate::arch::poweroff() }
            _ => EINVAL } }
        162 => { let mut t = [0u8; 8]; match me.aspace.clone() { Some(x) if x.get().read(a, &mut t) => { let us = u32::from_le_bytes(t[..4].try_into().unwrap()) as u64 * 1_000_000 + (u32::from_le_bytes(t[4..].try_into().unwrap()) as u64 + 999) / 1000; if us == 0 { task::yield_cheap() } else { task::sleep_us(us) } 0 } _ => EFAULT } }
        265 | 78 => { let us = crate::pit::micros(); let (s, ns) = ((us / 1_000_000) as u32, ((us % 1_000_000) * 1000) as u32); let mut o = [0u8; 8]; o[..4].copy_from_slice(&s.to_le_bytes());
                     o[4..].copy_from_slice(&(if f.tf.eax == 78 { ns / 1000 } else { ns }).to_le_bytes()); put(if f.tf.eax == 78 { a } else { b }, &o) }
        496 => if a == 1 && me.uid == 1000 { me.uid = 0; 0 } else if a == 0 && me.uid == 0 { me.uid = 1000; 0 } else { -1 },   // sudo do rx: eleva/volta (so o usuario live)
        122 => sys_uname(a),
        243 => match me.aspace.clone() { Some(x) => match task::tls_from_user(x.get(), a) { Ok(dsc) => { me.tls = dsc; crate::gdt::set_tls(dsc); 0 } Err(e) => e }, None => EFAULT },
        258 => { me.clear_tid = a; me.tid as i32 }
        174 | 175 | 119 | 186 => 0,                                         // sigaction/sigprocmask/sigreturn/sigaltstack: aceita e ignora (sem entrega de sinais ainda)
        // kill: so o proprio dono (ou root) pode sinalizar; sinal 0 so testa existencia/permissao (antes matava o processo).
        37 => { let sg = b as i32 & 0x7F; match task::uid_of(a) { None => ESRCH,
            Some(u) if !kcore::perm::can_signal(me.uid, u) => { crate::klog::event("seguranca", format_args!("kill negado: uid={} pid={} dono={}", me.uid, a, u)); -1 }
            Some(_) => if sg == 0 { 0 } else if a == me.tgid { task::exit_task(sg, true) } else if task::kill_group(a, 128 + sg) { 0 } else { ESRCH } } },
        n => match crate::syscall_ext::dispatch(n, a, b, c, d, e) { Some(r) => r, None => { kprintln!("[{}] syscall {} nao implementada", me.tid, n); ENOSYS } },
    };
    f.tf.eax = r as u32;
}

#[cfg(feature="chrome")]
#[path="bridge.rs"]
mod bridge;
