//! P65: syscalls extras para binarios Rust/musl (std) e jogos como o Rustcraft: futex, getrandom, _llseek, readv/writev,
//! clock_gettime64/nanosleep (time64 do musl 1.2), rlimit, madvise, fstatat64, access... Chamado so quando `syscall::dispatch`
//! nao conhece o numero. Maquina de 1 CPU: futex = espera com sondagem curta (despertar espurio e permitido pela ABI).
use crate::{fd, pit, syscall::{put, uread, user_str}, task, vfs};
use core::sync::atomic::{AtomicU32, Ordering};

const EFAULT: i32 = -14; const EINVAL: i32 = -22; const EAGAIN: i32 = -11; const ENOSYS: i32 = -38; const ENOMEM: i32 = -12;
const ETIMEDOUT: i32 = -110; const ENOENT: i32 = -2;

fn rd32(p: u32) -> Option<u32> {
    let a = task::cur().aspace.clone()?; let mut w = [0u8; 4];
    if a.get().read(p, &mut w) { Some(u32::from_le_bytes(w)) } else { None }
}
fn le32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
/// timespec -> microssegundos. `w64`: struct __kernel_timespec (2x i64, "time64"); senao 2x i32.
fn ts_us(p: u32, w64: bool) -> Option<u64> {
    let b = uread(p, if w64 { 16 } else { 8 }).ok()?;
    let (s, ns) = if w64 { (le32(&b, 0) as u64 | (le32(&b, 4) as u64) << 32, le32(&b, 8) as u64) } else { (le32(&b, 0) as i32 as i64 as u64, le32(&b, 4) as u64) };
    if ns >= 1_000_000_000 { return None }
    Some(s.wrapping_mul(1_000_000).wrapping_add(ns / 1000))
}
fn put_ts(p: u32, us: u64, w64: bool) -> i32 {
    let (s, ns) = (us / 1_000_000, ((us % 1_000_000) * 1000) as u32);
    if w64 { let mut o = [0u8; 16]; o[..8].copy_from_slice(&s.to_le_bytes()); o[8..12].copy_from_slice(&ns.to_le_bytes()); put(p, &o) }
    else { let mut o = [0u8; 8]; o[..4].copy_from_slice(&(s as u32).to_le_bytes()); o[4..].copy_from_slice(&ns.to_le_bytes()); put(p, &o) }
}

// i686 so tem atomicos de ate 32 bits: xorshift32 misturado com o relogio.
static RNG: AtomicU32 = AtomicU32::new(0x9E37_79B9);
/// Serve para sementes de HashMap/jogos; NAO e criptografico.
fn rnd() -> u32 {
    let m = pit::micros();
    let mut x = RNG.load(Ordering::Relaxed) ^ (m as u32).wrapping_mul(0x2545_F491) ^ ((m >> 32) as u32);
    if x == 0 { x = 0x9E37_79B9 }
    x ^= x << 13; x ^= x >> 17; x ^= x << 5;
    RNG.store(x, Ordering::Relaxed); x.wrapping_mul(0x2545_F491) >> 8 ^ x
}

/// FUTEX_WAIT / WAIT_BITSET. Sem fila de espera: sonda a palavra a cada ~1 ms e acorda sozinho apos 5 ms (espurio, permitido).
fn futex_wait(addr: u32, val: u32, to: u32, w64: bool, abs: bool) -> i32 {
    match rd32(addr) { None => return EFAULT, Some(v) if v != val => return EAGAIN, _ => {} }
    let t0 = pit::micros();
    let lim = if to == 0 { None } else { match ts_us(to, w64) { None => return EINVAL, Some(t) => Some(if abs { t } else { t0.wrapping_add(t) }) } };
    loop {
        task::sleep_us(1000);
        match rd32(addr) { None => return EFAULT, Some(v) if v != val => return 0, _ => {} }
        let now = pit::micros();
        if let Some(l) = lim { if (l.wrapping_sub(now) as i64) <= 0 { return ETIMEDOUT } }
        if now.wrapping_sub(t0) >= 5000 { return 0 }
    }
}
fn futex(a: u32, op: u32, val: u32, to: u32, w64: bool) -> i32 {
    match op & 0x7F { 0 => futex_wait(a, val, to, w64, false), 9 => futex_wait(a, val, to, w64, true), 1 | 10 | 3 | 4 | 5 | 11 => 0, _ => ENOSYS }
}

fn rlim(res: u32) -> u64 { match res { 3 => 8 << 20, 7 => 1024, _ => u64::MAX } }   // STACK 8 MiB, NOFILE 1024, resto infinito

fn vec_io(write: bool, fdn: u32, iov: u32, cnt: u32) -> i32 {
    if cnt == 0 { return 0 } if cnt > 1024 { return EINVAL }
    let v = match uread(iov, cnt * 8) { Ok(v) => v, Err(e) => return e };
    let mut tot: i32 = 0;
    for i in 0..cnt as usize {
        let (base, len) = (le32(&v, i * 8), le32(&v, i * 8 + 4));
        if len == 0 { continue }
        let r = if write { fd::write(fdn, base, len) } else { fd::read(fdn, base, len) };
        if r < 0 { return if tot > 0 { tot } else { r } }
        tot = tot.saturating_add(r); if (r as u32) < len { break }
    }
    tot
}

/// `Some(retorno)` se tratou; `None` = numero desconhecido (o chamador loga ENOSYS).
pub fn dispatch(n: u32, a: u32, b: u32, c: u32, d: u32, e: u32) -> Option<i32> {
    let me = task::cur();
    Some(match n {
        240 => futex(a, b, c, d, false), 422 => futex(a, b, c, d, true),
        355 => { let n = b.min(4096) as usize; let mut buf = alloc::vec![0u8; n]; for ch in buf.chunks_mut(4) { let r = rnd().to_le_bytes(); let k = ch.len(); ch.copy_from_slice(&r[..k]) } if put(a, &buf) == 0 { n as i32 } else { EFAULT } }
        140 => { // _llseek(fd, off_hi, off_lo, &res, whence): arquivos do kernel tem <= 2 GiB
            if b != 0 && b != u32::MAX { return Some(EINVAL) }
            let r = fd::lseek(a, c as i32, e); if r < 0 { r } else { put(d, &(r as u32 as u64).to_le_bytes()) } }
        145 => vec_io(false, a, b, c), 146 => vec_io(true, a, b, c),
        403 => put_ts(b, pit::micros(), true),
        266 | 406 => if b == 0 { 0 } else { put_ts(b, 1, n == 406) },    // clock_getres: 1 us
        267 | 407 => { // clock_nanosleep(clock, flags, req, rem)
            let w64 = n == 407;
            match ts_us(c, w64) { None => EINVAL, Some(t) => { let us = if b & 1 != 0 { t.saturating_sub(pit::micros()) } else { t }; if us > 0 { task::sleep_us(us) } 0 } } }
        219 | 311 | 118 | 148 | 270 => 0,                        // madvise, set_robust_list, fsync, fdatasync, tgkill (aceita e ignora)
        163 => ENOMEM,                                                  // mremap: o musl cai em malloc+copy
        242 => if b < 4 { EINVAL } else if put(c, &1u32.to_le_bytes()) == 0 { 4 } else { EFAULT },   // sched_getaffinity: 1 CPU
        191 => { let v = rlim(a).min(0xFFFF_FFFF) as u32; let mut o = [0u8; 8]; o[..4].copy_from_slice(&v.to_le_bytes()); o[4..].copy_from_slice(&u32::MAX.to_le_bytes()); put(b, &o) }
        340 => if d == 0 { 0 } else { let mut o = [0u8; 16]; o[..8].copy_from_slice(&rlim(b).to_le_bytes()); o[8..].copy_from_slice(&u64::MAX.to_le_bytes()); put(d, &o) },   // prlimit64(pid, res, new, old)
        60 => 0o022,                                                    // umask
        300 => { // fstatat64(dirfd, path, buf, flags): AT_EMPTY_PATH (0x1000) com caminho vazio = fstat
            match user_str(b) { Ok(p) => if p.is_empty() && d & 0x1000 != 0 { fd::fstat(a, c) } else { fd::stat_path(&p, c) }, Err(e) => e } }
        33 | 307 => match user_str(if n == 33 { a } else { b }) { Ok(p) => { let q = vfs::norm(&me.cwd, &p); if vfs::kind(&q).is_some() { 0 } else { ENOENT } } Err(e) => e },
        85 => EINVAL,                                                   // readlink: nada e link simbolico
        // time64 e afins: o musl tenta o numero novo e cai no antigo; responder ENOSYS em silencio evita poluir o log
        386 | 400..=440 => ENOSYS,
        _ => return None,
    })
}
