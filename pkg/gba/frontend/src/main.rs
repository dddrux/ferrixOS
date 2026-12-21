//! /usr/bin/gba: frontend do emulador (Ferrix i686, sem libc). Uso: `gba ROM.gba`. Video: /dev/fb0 (32 bpp, tela cheia em 16:9, centralizado);
//! teclado: /dev/input/event0 (Z=A X=B Enter=Start Backspace=Select setas, Esc sai). Build: `make pkg-gba`.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::arch::global_asm;
use gba::{key, Gba, H, W};

global_asm!(".globl _start", "_start:", "mov eax, esp", "push eax", "call fe_main");

// int 0x80 com 6 argumentos (cdecl: n, ebx, ecx, edx, esi, edi, ebp). Em global_asm porque o LLVM reserva esi/ebx no i686.
global_asm!(".globl fe_sc", "fe_sc:", "push ebx", "push esi", "push edi", "push ebp",
    "mov eax, [esp+20]", "mov ebx, [esp+24]", "mov ecx, [esp+28]", "mov edx, [esp+32]", "mov esi, [esp+36]", "mov edi, [esp+40]", "mov ebp, [esp+44]",
    "int 0x80", "pop ebp", "pop edi", "pop esi", "pop ebx", "ret");
extern "C" { fn fe_sc(n: i32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) -> i32; }
unsafe fn sc(n: i32, a: u32, b: u32, c: u32) -> i32 { fe_sc(n, a, b, c, 0, 0, 0) }
/// mmap2(0, len, PROT_RW, MAP_SHARED, fd, 0)
unsafe fn mmap_fd(len: u32, fd: i32) -> i32 { fe_sc(192, 0, len, 3, 1, fd as u32, 0) }
fn say(s: &str) { unsafe { sc(4, 1, s.as_ptr() as u32, s.len() as u32); } }
fn hex(v: u32) {
    let mut b = [0u8; 8];
    for i in 0..8 { b[i] = b"0123456789abcdef"[((v >> (28 - 4 * i)) & 15) as usize] }
    unsafe { sc(4, 1, b.as_ptr() as u32, 8); }
}
/// Relogio em ms (clock_gettime).
fn now() -> u32 {
    let mut t = [0u32; 2];
    unsafe { sc(265, 0, t.as_mut_ptr() as u32, 0); }
    t[0].wrapping_mul(1000).wrapping_add(t[1] / 1_000_000)
}
fn quit(code: u32) -> ! { unsafe { sc(1, code, 0, 0); } loop {} }
fn die(s: &str) -> ! { say(s); quit(1) }

/// Alocador de salto sobre brk (nada e liberado: o emulador aloca tudo na partida).
struct Bump;
static mut CUR: usize = 0;
static mut END: usize = 0;
unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if CUR == 0 { CUR = sc(45, 0, 0, 0) as usize; END = CUR; }
        let p = (CUR + l.align() - 1) & !(l.align() - 1);
        let e = p + l.size();
        if e > END {
            let ne = (e + 0xFFFF) & !0xFFFF;
            if sc(45, ne as u32, 0, 0) as usize != ne { return core::ptr::null_mut(); }
            END = ne;
        }
        CUR = e;
        p as *mut u8
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}
#[global_allocator]
static A: Bump = Bump;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { die("gba: erro interno (panic)\n") }

fn open(path: *const u8, flags: u32) -> i32 { unsafe { sc(5, path as u32, flags, 0) } }

unsafe fn som_dbg(path: &[u8], v: [i32; 5]) {
    let mut s = [0u8; 96]; let mut n = 0usize;
    for x in v { let mut x = x as i64; if x < 0 { s[n] = b'-'; n += 1; x = -x } let mut d = [0u8; 12]; let mut k = 0; loop { d[k] = b'0' + (x % 10) as u8; k += 1; x /= 10; if x == 0 { break } } while k > 0 { k -= 1; s[n] = d[k]; n += 1 } s[n] = b' '; n += 1 }
    s[n] = b'\n'; n += 1;
    let fd = sc(5, path.as_ptr() as u32, 0x241, 0o644); if fd < 0 { return }
    sc(4, fd as u32, s.as_ptr() as u32, n as u32); sc(6, fd as u32, 0, 0);
}
/// Som: PCM s16 estereo 48 kHz em /dev/dsp (nao bloqueia; abre sob demanda, tenta de novo a cada ~1 s se estiver ocupado).
struct Aud { fd: i32, pend: Vec<i16>, tries: u32, tot: u32, ult: i32, n: u32 }
unsafe fn audio(a: &mut Aud, g: &mut Gba) {
    a.tot = a.tot.wrapping_add(g.bus.apu.out.len() as u32); a.n += 1;
    if a.n % 60 == 0 { som_dbg(b"/tmp/som-gba.dbg\0", [a.fd, a.tries as i32, a.ult, (a.tot / 2) as i32, a.pend.len() as i32]) }
    a.pend.extend_from_slice(&g.bus.apu.out); g.bus.apu.out.clear();
    if a.fd < 0 { a.tries += 1; if a.tries % 60 == 1 { a.fd = open(b"/dev/dsp\0".as_ptr(), 1) } if a.fd < 0 { a.pend.clear(); return } }
    if a.pend.len() > 24_000 { let k = a.pend.len() - 12_000; a.pend.drain(..k); } // atrasou: descarta o mais velho
    if a.pend.is_empty() { return }
    let n = sc(4, a.fd as u32, a.pend.as_ptr() as u32, (a.pend.len() * 2) as u32);
    a.ult = n;
    if n > 0 { let k = (n as usize / 2) & !1; a.pend.drain(..k); }
}

/// Save em `ROM.sav` (mesma pasta da ROM). `caminho` termina em 0.
unsafe fn salvar(g: &mut Gba, caminho: &[u8]) {
    let Some(d) = g.save_take() else { return };
    let fd = sc(5, caminho.as_ptr() as u32, 0x241, 0o644); if fd < 0 { return }
    let mut o = 0; while o < d.len() { let n = sc(4, fd as u32, d.as_ptr().add(o) as u32, (d.len() - o) as u32); if n <= 0 { break } o += n as usize }
    sc(6, fd as u32, 0, 0); sc(36, 0, 0, 0); // 36 = grava a particao HOME
}
unsafe fn carregar_save(g: &mut Gba, caminho: &[u8]) {
    let fd = sc(5, caminho.as_ptr() as u32, 0, 0); if fd < 0 { return }
    let mut v: Vec<u8> = alloc::vec![0; 0x10001]; let mut n = 0usize;
    loop { let r = sc(3, fd as u32, v.as_mut_ptr().add(n) as u32, (v.len() - n) as u32); if r <= 0 { break } n += r as usize; if n >= v.len() { break } }
    sc(6, fd as u32, 0, 0); g.save_load(&v[..n]);
}
fn key_bit(code: u16) -> u16 {
    match code { 44 => key::A, 45 => key::B, 14 => key::SELECT, 28 => key::START, 106 => key::RIGHT, 105 => key::LEFT, 103 => key::UP, 108 => key::DOWN, _ => 0 }
}

/// Modo janela: o desktop desenha o quadro (240x160, 32 bpp) e manda as teclas por arquivos em /tmp.
unsafe fn janela(mut g: Gba, sav: Vec<u8>) -> ! {
    let out = open(b"/tmp/gba.fb\0".as_ptr(), 1);
    let inp = open(b"/tmp/gba.keys\0".as_ptr(), 0);
    if out < 0 || inp < 0 { die("gba: sem os arquivos da janela\n") }
    let mut px: Vec<u32> = alloc::vec![0; W * H];
    let mut aud = Aud { fd: -1, pend: Vec::new(), tries: 0, tot: 0, ult: 0, n: 0 };
    let (mut frame, mut due) = (0u32, now());
    loop {
        let mut keys = [0u8; 2];
        sc(19, inp as u32, 0, 0);
        sc(3, inp as u32, keys.as_mut_ptr() as u32, 2);
        let keys = u16::from_le_bytes(keys);
        if keys & 0x8000 != 0 { salvar(&mut g, &sav); quit(0) }
        g.set_keys(keys);
        frame = frame.wrapping_add(1);
        g.draw = frame % 3 == 0;
        let rf = g.run_frame(); audio(&mut aud, &mut g);
        if rf.is_err() { salvar(&mut g, &sav); die("gba: parou em instrucao ou SWI nao implementada\n") }
        if frame % 60 == 0 { salvar(&mut g, &sav) } // ~1x/s, so se o jogo gravou
        if !g.draw { continue }
        for (d, &p) in px.iter_mut().zip(g.fb.iter()) {
            let p = p as u32;
            let e = |c: u32| (c << 3) | (c >> 2);
            *d = (e(p & 31) << 16) | (e((p >> 5) & 31) << 8) | e((p >> 10) & 31);
        }
        sc(19, out as u32, 0, 0);
        sc(4, out as u32, px.as_ptr() as u32, (W * H * 4) as u32);
        due = due.wrapping_add(50);
        let ahead = due.wrapping_sub(now()) as i32;
        let dummy = [0u32; 2];
        if ahead > 0 { sc(168, dummy.as_ptr() as u32, 0, ahead.min(50) as u32); } else { due = now(); sc(158, 0, 0, 0); }
    }
}
#[no_mangle]
unsafe extern "C" fn fe_main(sp: *const u32) -> ! {
    if *sp < 2 { say("uso: gba ROM.gba\n"); quit(2) }
    let arg = *sp.add(2) as *const u8;
    let win = *sp >= 3 && *arg == b'-' && *arg.add(1) == b'w';
    let rom_p = if win { *sp.add(3) as *const u8 } else { arg };
    let mut sav: Vec<u8> = Vec::new(); { let mut i = 0; while *rom_p.add(i) != 0 { sav.push(*rom_p.add(i)); i += 1 } } sav.extend_from_slice(b".sav\0");
    let rom_fd = open(rom_p, 0);
    if rom_fd < 0 { die("gba: nao abriu a ROM\n") }
    let size = sc(19, rom_fd as u32, 0, 2);
    sc(19, rom_fd as u32, 0, 0);
    if size <= 0 || size > 32 << 20 { die("gba: tamanho de ROM invalido\n") }
    let mut rom: Vec<u8> = Vec::with_capacity(size as usize);
    loop {
        let n = sc(3, rom_fd as u32, rom.as_mut_ptr().add(rom.len()) as u32, size as u32 - rom.len() as u32);
        if n <= 0 { break }
        rom.set_len(rom.len() + n as usize);
    }
    sc(6, rom_fd as u32, 0, 0);
    let mut g = match Gba::new(&rom) { Ok(g) => g, Err(_) => die("gba: ROM invalida (cabecalho)\n") };
    drop(rom);
    carregar_save(&mut g, &sav);
    if win { janela(g, sav) }

    let fb_fd = open(b"/dev/fb0\0".as_ptr(), 2);
    if fb_fd < 0 { die("gba: sem /dev/fb0\n") }
    let (mut v, mut f) = ([0u32; 40], [0u32; 17]);
    if sc(54, fb_fd as u32, 0x4600, v.as_mut_ptr() as u32) < 0 || sc(54, fb_fd as u32, 0x4602, f.as_mut_ptr() as u32) < 0 { die("gba: ioctl do fb falhou\n") }
    let (sw, sh, pitch) = (v[0] as usize, v[1] as usize, f[11] as usize); // var: xres,yres ... bpp em v[6]; fix: line_length em +44
    if v[6] != 32 { die("gba: precisa de fb 32 bpp\n") }
    let fb = mmap_fd((pitch * sh) as u32, fb_fd);
    if fb < 0 && fb > -4096 { die("gba: mmap do fb falhou\n") }
    let fb = fb as usize as *mut u8;
    // area 16:9 (maior possivel na tela); o jogo e esticado para preencher toda ela
    let (dw, dh) = if sw * 9 <= sh * 16 { (sw, (sw * 9 / 16).max(1)) } else { ((sh * 16 / 9).max(1), sh) };
    let (ox, oy) = ((sw - dw) / 2, (sh - dh) / 2);
    let xmap: Vec<usize> = (0..dw).map(|x| x * W / dw).collect();
    core::ptr::write_bytes(fb, 0, pitch * sh);
    let ev = open(b"/dev/input/event0\0".as_ptr(), 0x800); // O_NONBLOCK
    let mut line: Vec<u32> = alloc::vec![0; dw];
    let mut conv: Vec<u32> = alloc::vec![0; W];
    let (mut keys, mut buf) = (0u16, [0u8; 16 * 16]);
    let (mut frame, mut due) = (0u32, now());
    let mut aud = Aud { fd: -1, pend: Vec::new(), tries: 0, tot: 0, ult: 0, n: 0 };
    loop {
        if ev >= 0 {
            loop {
                let n = sc(3, ev as u32, buf.as_mut_ptr() as u32, buf.len() as u32);
                if n < 16 { break }
                let mut o = 0;
                while o + 16 <= n as usize {
                    let (ty, code) = (u16::from_le_bytes([buf[o + 8], buf[o + 9]]), u16::from_le_bytes([buf[o + 10], buf[o + 11]]));
                    let val = i32::from_le_bytes([buf[o + 12], buf[o + 13], buf[o + 14], buf[o + 15]]);
                    if ty == 1 {
                        if code == 1 && val == 1 { salvar(&mut g, &sav); sc(6, fb_fd as u32, 0, 0); quit(0) }
                        if val != 0 { keys |= key_bit(code) } else { keys &= !key_bit(code) }
                    }
                    o += 16;
                }
            }
        }
        g.set_keys(keys);
        frame = frame.wrapping_add(1);
        g.draw = frame % 3 == 0; // desenha 1 de cada 3 quadros
        let r = g.run_frame(); audio(&mut aud, &mut g);
        if frame % 60 == 0 || r.is_err() { salvar(&mut g, &sav) } // ~1x/s, so se o jogo gravou
        if let Err(t) = r {
            match t {
                gba::Trap::Unimpl { pc, op } => { say("gba: instrucao nao implementada, pc="); hex(pc); say(" op="); hex(op) }
                gba::Trap::Swi { pc, n } => { say("gba: SWI nao implementada, pc="); hex(pc); say(" n="); hex(n) }
            }
            die("\n")
        }
        if !g.draw { continue }
        let mut ult = usize::MAX;
        for dy in 0..dh {
            let y = dy * H / dh;
            if y != ult {
                for x in 0..W {
                    let p = g.fb[y * W + x] as u32;
                    let e = |c: u32| (c << 3) | (c >> 2);
                    conv[x] = (e(p & 31) << 16) | (e((p >> 5) & 31) << 8) | e((p >> 10) & 31);
                }
                for x in 0..dw { line[x] = conv[xmap[x]] }
                ult = y;
            }
            core::ptr::copy_nonoverlapping(line.as_ptr() as *const u8, fb.add((oy + dy) * pitch + ox * 4), dw * 4);
        }
        let dummy = [0u32; 2];
        // 3 quadros = 50 ms: so dorme se estiver adiantado
        due = due.wrapping_add(50);
        let ahead = due.wrapping_sub(now()) as i32;
        if ahead > 0 { sc(168, dummy.as_ptr() as u32, 0, ahead.min(50) as u32); } else { due = now() }
    }
}
