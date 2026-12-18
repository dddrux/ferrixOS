//! Descritores de arquivo dos processos de usuario: tabela por tarefa de `Arc<OFile>` (dup compartilha o deslocamento, como no Linux).
//! Objetos: tty (stdin/out), /dev/null|zero, arquivos e diretorios do VFS, /dev/fb0 (ioctl + mmap), /dev/input/eventN (evdev) e sockets AF_UNIX.
use crate::{console, fb, input, sync::Kcell, syscall::{put, uread}, task::{self, cur}, usock::{self, SockRef}, vfs, paging::Kind};
use alloc::{string::String, sync::Arc, vec, vec::Vec};

pub const O_NONBLOCK: u32 = 0o4000; const O_APPEND: u32 = 0o2000; const O_CREAT: u32 = 0o100; const O_TRUNC: u32 = 0o1000;
const EBADF: i32 = -9; const EFAULT: i32 = -14; const EINVAL: i32 = -22; const ENOENT: i32 = -2; const EACCES: i32 = -13; const EISDIR: i32 = -21; const EAGAIN: i32 = -11;
const ENOTTY: i32 = -25; const ESPIPE: i32 = -29; const EMFILE: i32 = -24; const ENODEV: i32 = -19;
pub enum Obj { Tty, Null, Zero, File, Dir, Fb, Dsp, Ev(u8), Sock(SockRef) }
pub struct OFile { pub obj: Obj, pub path: String, pub off: u32, pub flags: u32 }
pub type FileRef = Arc<Kcell<OFile>>;
impl Drop for OFile { fn drop(&mut self) { match self.obj { Obj::Ev(d) => input::close(d as usize), Obj::Fb => fb::redraw(), Obj::Dsp => crate::som::close(), _ => {} } } }

fn mk(obj: Obj, path: &str, flags: u32) -> FileRef { if let Obj::Ev(d) = obj { input::open(d as usize) } Arc::new(Kcell::new(OFile { obj, path: path.into(), off: 0, flags })) }
/// stdin/stdout/stderr = terminal.
pub fn std_fds() -> Vec<Option<FileRef>> { (0..3).map(|_| Some(mk(Obj::Tty, "/dev/tty", 2))).collect() }
fn get(fd: u32) -> Result<FileRef, i32> { cur().fds.get(fd as usize).and_then(|x| x.clone()).ok_or(EBADF) }
pub fn install(f: FileRef) -> i32 {
    let t = &mut cur().fds;
    if let Some(i) = t.iter().position(|x| x.is_none()) { t[i] = Some(f); return i as i32 }
    if t.len() >= 256 { return EMFILE } t.push(Some(f)); (t.len() - 1) as i32
}
pub fn close(fd: u32) -> i32 { match cur().fds.get_mut(fd as usize) { Some(s) if s.is_some() => { *s = None; task::wake_all(); 0 } _ => EBADF } }
pub fn dup(fd: u32) -> i32 { match get(fd) { Ok(f) => install(f), Err(e) => e } }
pub fn dup2(old: u32, new: u32) -> i32 {
    let f = match get(old) { Ok(f) => f, Err(e) => return e };
    if new >= 256 { return EBADF } let t = &mut cur().fds; while t.len() <= new as usize { t.push(None) }
    t[new as usize] = Some(f); new as i32
}
pub fn fcntl(fd: u32, cmd: u32, arg: u32) -> i32 {
    let f = match get(fd) { Ok(f) => f, Err(e) => return e };
    match cmd { 0 => dup(fd), 1 | 2 => 0, 3 => f.get().flags as i32, 4 => { let o = f.get(); o.flags = (o.flags & !(O_NONBLOCK | O_APPEND)) | (arg & (O_NONBLOCK | O_APPEND)); 0 } _ => EINVAL }
}

pub fn open(path: &str, flags: u32) -> i32 {
    let c = cur(); let p = vfs::norm(&c.cwd, path); let acc = flags & 3;
    if acc == 3 { return EINVAL }
    let obj = match p.as_str() {
        "/dev/null" => Obj::Null, "/dev/zero" => Obj::Zero, "/dev/fb0" => if fb::active() { Obj::Fb } else { return ENODEV },
        "/dev/dsp" => { let r = crate::som::open(); if r < 0 { return r } Obj::Dsp }
        "/dev/input/event0" => Obj::Ev(0), "/dev/input/event1" => if input::has_mouse() { Obj::Ev(1) } else { return ENODEV },
        "/dev/console" | "/dev/tty" | "/dev/tty1" | "/dev/tty2" | "/dev/tty3" | "/dev/tty4" | "/dev/tty5" | "/dev/tty6" => Obj::Tty,
        _ => match vfs::kind(&p) {
            None if flags & O_CREAT != 0 => { if !vfs::can_write(c.uid, &p) { return EACCES } if vfs::write(&p, "", false).is_err() { return ENOENT } Obj::File }
            None => return ENOENT,
            Some(vfs::Kind::Dir) => { if acc != 0 { return EISDIR } Obj::Dir }
            Some(vfs::Kind::File) => { if flags & O_TRUNC != 0 && acc == 0 { return EACCES } if acc != 0 || flags & O_TRUNC != 0 { if !vfs::can_write(c.uid, &p) { return EACCES } if flags & O_TRUNC != 0 && vfs::write(&p, "", false).is_err() { return EACCES } } Obj::File }
            Some(vfs::Kind::Dev) => Obj::Null,
        },
    };
    install(mk(obj, &p, flags))
}

pub fn read(fd: u32, p: u32, len: u32) -> i32 {
    let f = match get(fd) { Ok(f) => f, Err(e) => return e }; let o = f.get(); let nb = o.flags & O_NONBLOCK != 0;
    // O_ACCMODE: 0=RDONLY, 1=WRONLY, 2=RDWR. Um descritor WRONLY
    // nao pode ser usado para leitura, inclusive em dispositivos.
    if o.flags & 3 == 1 { return EBADF }
    let len = len.min(1 << 20) as usize;
    match &o.obj {
        Obj::Tty | Obj::Null => 0,
        Obj::Zero => { let z = vec![0u8; len.min(65536)]; if put(p, &z) != 0 { EFAULT } else { z.len() as i32 } }
        Obj::Dir => EISDIR, Obj::Fb | Obj::Dsp => EINVAL,
        Obj::File => {
            let Ok(d) = vfs::read_range(&o.path, o.off as usize, len) else { return ENOENT };
            if d.is_empty() { return 0 }
            if put(p, &d) != 0 { return EFAULT } o.off += d.len() as u32; d.len() as i32
        }
        Obj::Ev(d) => {
            let d = *d as usize; if len < 16 { return EINVAL }
            if nb && !input::pending(d) { return EAGAIN }
            task::wait_until(|| input::pending(d));
            let mut b = Vec::new(); while b.len() + 16 <= len.min(4096) { match input::pop(d) { Some(e) => b.extend_from_slice(&e), None => break } }
            if put(p, &b) != 0 { EFAULT } else { b.len() as i32 }
        }
        Obj::Sock(s) => { let mut b = vec![0u8; len.min(65536)]; let r = usock::read(s, &mut b, nb); if r > 0 && put(p, &b[..r as usize]) != 0 { EFAULT } else { r } }
    }
}

pub fn write(fd: u32, p: u32, len: u32) -> i32 {
    let f = match get(fd) { Ok(f) => f, Err(e) => return e }; let o = f.get(); let nb = o.flags & O_NONBLOCK != 0;
    // O_RDONLY e o modo padrao (0); nao permita escrever por ele.
    if o.flags & 3 == 0 { return EBADF }
    // Limita o trabalho por syscall e impede wraparound em p + done.
    let len = len.min(1 << 20);
    let mut done = 0u32;
    while done < len {
        let n = (len - done).min(65536);
        let Some(src) = p.checked_add(done) else { return if done > 0 { done as i32 } else { EFAULT } };
        let Ok(b) = uread(src, n) else { return if done > 0 { done as i32 } else { EFAULT } };
        let r = match &o.obj {
            Obj::Tty => { console::tty_str(&String::from_utf8_lossy(&b)); n as i32 }
            Obj::Null | Obj::Zero => n as i32,
            Obj::Dsp => crate::som::write(&b),
            // controles em /proc: cada write e um comando; nao mesclar com o texto lido (senao "mute 0" vira "mute")
            Obj::File if matches!(&o.path[..], "/proc/volume" | "/proc/wifi" | "/proc/power") => { if vfs::write_bytes(&o.path, &b, false).is_err() { return EACCES } n as i32 }
            Obj::File => {
                // arquivo na RAM: escreve no lugar (sem reler/regravar o arquivo todo a cada bloco); senao, caminho lento abaixo
                let app = o.flags & O_APPEND != 0;
                if let Some(res) = vfs::write_at(&o.path, o.off as usize, &b, app) {
                    if res.is_err() { return EACCES }
                    o.off = if app { vfs::size(&o.path).unwrap_or(0) as u32 } else { o.off + b.len() as u32 }; n as i32
                } else {
                let mut d = vfs::read_bytes(&o.path).unwrap_or_default();
                let at = if o.flags & O_APPEND != 0 { d.len() } else { o.off as usize }.min(1 << 24);
                if d.len() < at + b.len() { d.resize(at + b.len(), 0) } d[at..at + b.len()].copy_from_slice(&b);
                if vfs::write_bytes(&o.path, &d, false).is_err() { return EACCES } o.off = (at + b.len()) as u32; n as i32
                }
            }
            Obj::Fb => {
                let m = fb::mode().unwrap(); let (off, size) = (o.off as usize, fb::vsize() as usize);
                if off >= size { return if done > 0 { done as i32 } else { -28 } }
                let k = b.len().min(size - off); unsafe { core::ptr::copy_nonoverlapping(b.as_ptr(), (m.base as usize + off) as *mut u8, k) } o.off += k as u32; k as i32
            }
            Obj::Sock(s) => usock::write(s, &b, nb),
            Obj::Dir => EISDIR, Obj::Ev(_) => EINVAL,
        };
        if r < 0 { return if done > 0 { done as i32 } else { r } }
        done += r as u32; if (r as u32) < n { break }
    }
    done as i32
}

/// Copia o arquivo inteiro de `inp` para `out` de uma vez (sendfile sem offset), sem reler a cada bloco.
pub fn sendfile(out: u32, inp: u32) -> i32 {
    let (o, i) = match (get(out), get(inp)) { (Ok(o), Ok(i)) => (o, i), (Err(e), _) | (_, Err(e)) => return e };
    let (o, i) = (o.get(), i.get());
    if o.flags & 3 == 0 || !matches!((&o.obj, &i.obj), (Obj::File, Obj::File)) { return EINVAL }
    // em blocos de 64 KiB cedendo a CPU: copiar arquivo grande nao trava mais o sistema (quem chama roda num processo filho)
    if let Some(total) = vfs::size(&i.path).filter(|&t| t > (64 << 10) && t <= (32 << 20)) {
        if vfs::write_bytes(&o.path, &[], false).is_err() { return EACCES }
        let mut done = 0usize; let mut slow = false;
        while done < total {
            let Ok(c) = vfs::read_range(&i.path, done, 64 << 10) else { return EINVAL };
            if c.is_empty() { break }
            match vfs::write_at(&o.path, done, &c, false) { Some(Ok(())) => {} Some(Err(_)) => return EACCES, None => { slow = true; break } }
            done += c.len(); task::yield_cheap();
        }
        if !slow { return done as i32 }
    }
    let Ok(d) = vfs::read_bytes_limited(&i.path, 32 << 20) else { return EINVAL };
    if vfs::write_bytes(&o.path, &d, false).is_err() { return EACCES }
    d.len() as i32
}

pub fn lseek(fd: u32, off: i32, whence: u32) -> i32 {
    let f = match get(fd) { Ok(f) => f, Err(e) => return e }; let o = f.get();
    if !matches!(o.obj, Obj::File | Obj::Dir | Obj::Fb) { return ESPIPE }
    let size = match o.obj { Obj::File => vfs::size(&o.path).unwrap_or(0) as i64, Obj::Fb => fb::mode().map_or(0, |_| fb::vsize() as i64), _ => 0 };
    let n = match whence { 0 => off as i64, 1 => o.off as i64 + off as i64, 2 => size + off as i64, _ => return EINVAL };
    if n < 0 { return EINVAL } o.off = n as u32; n as i32
}

pub const FBIO_FONT: u32 = 0x46F0; pub const FBIO_SETMODE: u32 = 0x46F1; pub const FBIO_MODES: u32 = 0x46F2; pub const FBIO_EDID: u32 = 0x46F3; pub const FBIO_RESIZE: u32 = 0x46F4;
pub fn ioctl(fd: u32, req: u32, arg: u32) -> i32 {
    let f = match get(fd) { Ok(f) => f, Err(e) => return e };
    match &f.get().obj {
        Obj::Fb => {
            let Some(m) = fb::mode() else { return ENODEV };
            let r = |b: &[u8]| if put(arg, b) != 0 { EFAULT } else { 0 };
            match req {
                kcore::fbdev::FBIOGET_VSCREENINFO => r(&kcore::fbdev::var_info(&m)), kcore::fbdev::FBIOGET_FSCREENINFO => r(&kcore::fbdev::fix_info(&m)),
                kcore::fbdev::FBIOPUT_VSCREENINFO => match uread(arg, 160) { Ok(v) => if fb::set_mode(u32::from_le_bytes([v[0], v[1], v[2], v[3]]), u32::from_le_bytes([v[4], v[5], v[6], v[7]])) { 0 } else { EINVAL }, Err(e) => e },
                kcore::fbdev::FBIOPAN_DISPLAY | kcore::fbdev::FBIOBLANK => 0,
                FBIO_FONT => r(fb::font()),
                FBIO_SETMODE => if fb::set_mode(arg & 0xFFFF, arg >> 16) { 0 } else { EINVAL },
                FBIO_MODES => { let mut b = [0u8; 64]; for (i, (w, h)) in fb::modes().iter().take(8).enumerate() { b[i * 8..i * 8 + 4].copy_from_slice(&w.to_le_bytes()); b[i * 8 + 4..i * 8 + 8].copy_from_slice(&h.to_le_bytes()); } r(&b) }
                FBIO_RESIZE => match fb::wanted() { Some((w, h)) => { let mut b = [0u8; 8]; b[..4].copy_from_slice(&w.to_le_bytes()); b[4..].copy_from_slice(&h.to_le_bytes()); r(&b) } None => EINVAL },   // 8 bytes: w, h que casam com a janela (so QEMU com edid=on)
                FBIO_EDID => match fb::edid() { Some(e) => r(&e), None => EINVAL },
                0x40044620 => { fb::wait_vsync(); 0 } /* FBIO_WAITFORVSYNC */, 0x4621 => if fb::flip(arg) { 0 } else { EINVAL } /* troca de pagina (2 paginas) */, _ => ENOTTY,
            }
        }
        Obj::Ev(d) => {
            let n = ((req >> 16) & 0x3FFF) as usize; let mut b = vec![0u8; n.max(1)];
            match kcore::evdev::ioctl(*d, req, &mut b) { Some(k) => { if req & 0x8000_0000 != 0 && k > 0 && put(arg, &b[..k.min(n)]) != 0 { EFAULT } else { k as i32 } } None => ENOTTY }
        }
        _ => ENOTTY,
    }
}

/// Memoria para `mmap` de um descritor: framebuffer, ou arquivo do pendrive ainda fora da RAM (paginado sob demanda). O resto = ENODEV.
pub fn mmap_kind(fd: u32, off: u32, len: u32) -> Result<Kind, i32> {
    let f = get(fd)?;
    let o = f.get();
    match &o.obj {
        Obj::File => { let src = vfs::cold_file(&o.path).ok_or(ENODEV)?; Ok(Kind::File(alloc::sync::Arc::new(src), off)) }
        Obj::Fb => { let m = fb::mode().ok_or(ENODEV)?; if off.saturating_add(len) > (fb::vsize() + 0xFFF) & !0xFFF { return Err(EINVAL) } Ok(Kind::Phys(m.base + off)) }
        _ => Err(ENODEV),
    }
}

// ---- poll / select ----
/// (legivel, gravavel, hup) de um descritor.
fn ready(f: &FileRef) -> (bool, bool, bool) {
    match &f.get().obj {
        Obj::Tty => (false, true, false), Obj::Null | Obj::Zero | Obj::File | Obj::Dir => (true, true, false), Obj::Fb | Obj::Dsp => (false, true, false),
        Obj::Ev(d) => (input::pending(*d as usize), false, false),
        Obj::Sock(s) => (usock::readable(s), usock::writable(s), usock::hup(s)),
    }
}
fn wait_ready(mut scan: impl FnMut() -> i32, timeout_ms: i32) -> i32 {
    let n = scan(); if n != 0 || timeout_ms == 0 { return n }
    let end = if timeout_ms < 0 { None } else { Some(crate::pit::ticks().wrapping_add(((timeout_ms as u32) / 10).max(1))) };
    let mut r = 0;
    task::wait_until(|| { r = scan(); r != 0 || end.map_or(false, |e| (crate::pit::ticks().wrapping_sub(e) as i32) >= 0) });
    r
}
pub fn poll(p: u32, n: u32, timeout: i32) -> i32 {
    if n > 256 { return EINVAL }
    let Ok(raw) = uread(p, n * 8) else { return EFAULT };
    let mut fds: Vec<(i32, i16)> = (0..n as usize).map(|i| (i32::from_le_bytes(raw[i * 8..i * 8 + 4].try_into().unwrap()), i16::from_le_bytes(raw[i * 8 + 4..i * 8 + 6].try_into().unwrap()))).collect();
    let mut rev = vec![0i16; n as usize];
    let cnt = wait_ready(|| {
        let mut c = 0;
        for (i, (fd, ev)) in fds.iter_mut().enumerate() {
            rev[i] = if *fd < 0 { 0 } else { match get(*fd as u32) { Err(_) => 0x20, Ok(f) => { let (r, w, h) = ready(&f); (if r && *ev & 1 != 0 { 1 } else { 0 }) | (if w && *ev & 4 != 0 { 4 } else { 0 }) | (if h { 0x10 } else { 0 }) } } };
            if rev[i] != 0 { c += 1 }
        } c
    }, timeout);
    let mut out = raw; for i in 0..n as usize { out[i * 8 + 6..i * 8 + 8].copy_from_slice(&rev[i].to_le_bytes()) }
    if put(p, &out) != 0 { EFAULT } else { cnt }
}
pub fn select(n: u32, rp: u32, wp: u32, ep: u32, tv: u32) -> i32 {
    if n > 256 { return EINVAL }
    let words = ((n + 31) / 32) as usize;
    let rd = |p: u32| -> Result<Vec<u32>, i32> { if p == 0 { return Ok(vec![0; words]) } let b = uread(p, words as u32 * 4)?; Ok((0..words).map(|i| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())).collect()) };
    let (rs, ws) = match (rd(rp), rd(wp)) { (Ok(a), Ok(b)) => (a, b), _ => return EFAULT };
    let timeout = if tv == 0 { -1 } else { match uread(tv, 8) { Ok(b) => (i32::from_le_bytes(b[..4].try_into().unwrap()).saturating_mul(1000)).saturating_add(i32::from_le_bytes(b[4..].try_into().unwrap()) / 1000), Err(e) => return e } };
    let (mut ro, mut wo) = (vec![0u32; words], vec![0u32; words]);
    let cnt = wait_ready(|| {
        let mut c = 0; ro.iter_mut().for_each(|x| *x = 0); wo.iter_mut().for_each(|x| *x = 0);
        for fd in 0..n as usize {
            let (wr, ww) = (rs[fd / 32] >> (fd % 32) & 1 != 0, ws[fd / 32] >> (fd % 32) & 1 != 0); if !wr && !ww { continue }
            let Ok(f) = get(fd as u32) else { continue }; let (r, w, h) = ready(&f);
            if wr && (r || h) { ro[fd / 32] |= 1 << (fd % 32); c += 1 } if ww && w { wo[fd / 32] |= 1 << (fd % 32); c += 1 }
        } c
    }, timeout);
    for (p, v) in [(rp, &ro), (wp, &wo), (ep, &vec![0u32; words])] { if p != 0 { let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect(); if put(p, &b) != 0 { return EFAULT } } }
    cnt
}

// ---- stat / getdents ----
fn stat_buf(mode: u32, size: u64) -> [u8; 96] {
    let mut b = [0u8; 96]; b[16..20].copy_from_slice(&mode.to_le_bytes()); b[20..24].copy_from_slice(&1u32.to_le_bytes());
    b[44..52].copy_from_slice(&size.to_le_bytes()); b[52..56].copy_from_slice(&4096u32.to_le_bytes()); b
}
pub fn stat_path(path: &str, out: u32) -> i32 {
    let p = vfs::norm(&cur().cwd, path);
    let (mode, size) = match vfs::kind(&p) { None => return ENOENT, Some(vfs::Kind::Dir) => (0o40755, 0), Some(vfs::Kind::Dev) => (0o20666, 0), Some(vfs::Kind::File) => (0o100644, vfs::size(&p).unwrap_or(0) as u64) };
    put(out, &stat_buf(mode, size))
}
pub fn fstat(fd: u32, out: u32) -> i32 {
    let f = match get(fd) { Ok(f) => f, Err(e) => return e }; let o = f.get();
    let (mode, size) = match o.obj { Obj::Dir => (0o40755, 0), Obj::File => (0o100644, vfs::size(&o.path).unwrap_or(0) as u64), Obj::Sock(_) => (0o140777, 0), _ => (0o20666, 0) };
    put(out, &stat_buf(mode, size))
}
pub fn getdents64(fd: u32, p: u32, count: u32) -> i32 {
    let f = match get(fd) { Ok(f) => f, Err(e) => return e }; let o = f.get();
    if !matches!(o.obj, Obj::Dir) { return -20 }
    let mut ents: Vec<(String, u8)> = vec![(".".into(), 4), ("..".into(), 4)];
    let mut l = vfs::list(&o.path).unwrap_or_default(); l.sort_by(|a, b| a.0.cmp(&b.0));
    ents.extend(l.into_iter().map(|(n, k)| (n, if k == vfs::Kind::Dir { 4 } else if k == vfs::Kind::Dev { 2 } else { 8 })));
    let mut out = Vec::new(); let mut i = o.off as usize;
    while i < ents.len() {
        let (n, t) = &ents[i]; let rl = (19 + n.len() + 1 + 7) & !7;
        if out.len() + rl > count as usize { break }
        let mut e = vec![0u8; rl]; e[..8].copy_from_slice(&(i as u64 + 1).to_le_bytes()); e[8..16].copy_from_slice(&(i as u64 + 1).to_le_bytes());
        e[16..18].copy_from_slice(&(rl as u16).to_le_bytes()); e[18] = *t; e[19..19 + n.len()].copy_from_slice(n.as_bytes()); out.extend(e); i += 1;
    }
    if out.is_empty() && i < ents.len() { return EINVAL } o.off = i as u32;
    if put(p, &out) != 0 { EFAULT } else { out.len() as i32 }
}

// ---- sockets (socketcall, i386) ----
fn sock_of(fd: u32) -> Result<(FileRef, SockRef), i32> { let f = get(fd)?; let s = match &f.get().obj { Obj::Sock(s) => s.clone(), _ => return Err(-88) }; Ok((f, s)) }
fn sun_path(p: u32, len: u32) -> Result<String, i32> {
    if !(3..=110).contains(&len) { return Err(EINVAL) }
    let b = uread(p, len)?;
    if u16::from_le_bytes([b[0], b[1]]) != 1 { return Err(EINVAL) }
    let s = &b[2..]; let z = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    Ok(String::from_utf8_lossy(&s[..z]).into_owned())
}
pub fn socketcall(call: u32, ap: u32) -> i32 {
    let nargs = match call { 1 | 2 | 3 | 5 => 3, 4 | 13 => 2, 8 | 9 | 10 | 18 => 4, _ => return -38 };
    let Ok(b) = uread(ap, nargs * 4) else { return EFAULT };
    let a: Vec<u32> = (0..nargs as usize).map(|i| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())).collect();
    match call {
        1 => {
            // AF_UNIX/SOCK_STREAM; somente SOCK_NONBLOCK e aceito como flag.
            if a[0] != 1 || a[1] & 0xF != 1 || a[1] & !(0xF | O_NONBLOCK | 0o2000000) != 0 || a[2] != 0 { return -97 }
            install(mk(Obj::Sock(usock::new()), "", (if a[1] & O_NONBLOCK != 0 { O_NONBLOCK } else { 0 }) | 2))
        }
        8 => {
            if a[0] != 1 || a[1] & 0xF != 1 || a[1] & !(0xF | O_NONBLOCK | 0o2000000) != 0 || a[2] != 0 { return -97 }
            let (x, y) = usock::pair();
            let i = install(mk(Obj::Sock(x), "", (if a[1] & O_NONBLOCK != 0 { O_NONBLOCK } else { 0 }) | 2));
            if i < 0 { return i }
            let j = install(mk(Obj::Sock(y), "", (if a[1] & O_NONBLOCK != 0 { O_NONBLOCK } else { 0 }) | 2));
            if j < 0 { close(i as u32); return j }
            let out = [ (i as u32).to_le_bytes(), (j as u32).to_le_bytes() ].concat();
            if put(a[3], &out) != 0 { close(i as u32); close(j as u32); EFAULT } else { 0 }
        }
        2 => match (sock_of(a[0]), sun_path(a[1], a[2])) { (Ok((_, s)), Ok(p)) => usock::bind(&s, &p), (Err(e), _) | (_, Err(e)) => e },
        3 => match (sock_of(a[0]), sun_path(a[1], a[2])) { (Ok((_, s)), Ok(p)) => usock::connect(&s, &p), (Err(e), _) | (_, Err(e)) => e },
        4 => match sock_of(a[0]) { Ok((_, s)) => usock::listen(&s), Err(e) => e },
        5 | 18 => match sock_of(a[0]) { Ok((f, s)) => match usock::accept(&s, f.get().flags & O_NONBLOCK != 0) { Ok(n) => install(mk(Obj::Sock(n), "", 2)), Err(e) => e }, Err(e) => e },
        9 => write(a[0], a[1], a[2]), 10 => read(a[0], a[1], a[2]), 13 => 0, _ => -38,
    }
}
