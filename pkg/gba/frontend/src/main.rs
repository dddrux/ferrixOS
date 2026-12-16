//! /usr/bin/gba: frontend do emulador (Ferrix i686, sem libc). Uso: `gba ROM.gba`. Video: /dev/fb0 (32 bpp, escala inteira, centralizado);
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

fn key_bit(code: u16) -> u16 {
    match code { 44 => key::A, 45 => key::B, 14 => key::SELECT, 28 => key::START, 106 => key::RIGHT, 105 => key::LEFT, 103 => key::UP, 108 => key::DOWN, _ => 0 }
}

#[no_mangle]
unsafe extern "C" fn fe_main(sp: *const u32) -> ! {
    if *sp < 2 { say("uso: gba ROM.gba\n"); quit(2) }
    let rom_fd = open(*sp.add(2) as *const u8, 0);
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

    let fb_fd = open(b"/dev/fb0\0".as_ptr(), 2);
    if fb_fd < 0 { die("gba: sem /dev/fb0\n") }
    let (mut v, mut f) = ([0u32; 40], [0u32; 17]);
    if sc(54, fb_fd as u32, 0x4600, v.as_mut_ptr() as u32) < 0 || sc(54, fb_fd as u32, 0x4602, f.as_mut_ptr() as u32) < 0 { die("gba: ioctl do fb falhou\n") }
    let (sw, sh, pitch) = (v[0] as usize, v[1] as usize, f[11] as usize); // var: xres,yres ... bpp em v[6]; fix: line_length em +44
    if v[6] != 32 { die("gba: precisa de fb 32 bpp\n") }
    let fb = mmap_fd((pitch * sh) as u32, fb_fd);
    if fb < 0 && fb > -4096 { die("gba: mmap do fb falhou\n") }
    let fb = fb as usize as *mut u8;
    let s = (sw / W).min(sh / H).max(1);
    let (ox, oy) = (sw.saturating_sub(W * s) / 2, sh.saturating_sub(H * s) / 2);
    core::ptr::write_bytes(fb, 0, pitch * sh);
    let ev = open(b"/dev/input/event0\0".as_ptr(), 0x800); // O_NONBLOCK
    let mut line: Vec<u32> = alloc::vec![0; W * s];
    let (mut keys, mut buf) = (0u16, [0u8; 16 * 16]);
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
                        if code == 1 && val == 1 { sc(6, fb_fd as u32, 0, 0); quit(0) }
                        if val != 0 { keys |= key_bit(code) } else { keys &= !key_bit(code) }
                    }
                    o += 16;
                }
            }
        }
        g.set_keys(keys);
        if g.run_frame().is_err() { die("gba: instrucao nao implementada (veja docs/05-ESTADO.md)\n") }
        for y in 0..H {
            for x in 0..W {
                let p = g.fb[y * W + x] as u32;
                let e = |c: u32| (c << 3) | (c >> 2);
                let px = (e(p & 31) << 16) | (e((p >> 5) & 31) << 8) | e((p >> 10) & 31);
                for k in 0..s { line[x * s + k] = px }
            }
            for k in 0..s {
                core::ptr::copy_nonoverlapping(line.as_ptr() as *const u8, fb.add((oy + y * s + k) * pitch + ox * 4), W * s * 4);
            }
        }
        let dummy = [0u32; 2];
        sc(168, dummy.as_ptr() as u32, 0, 16); // poll(nfds=0, 16 ms): ~60 quadros/s
    }
}
