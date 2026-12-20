//! /usr/bin/uname: programa de terminal separado do kernel (patch 5). Sem libc; le /proc. Build: `make cmds`.
#![no_std]
#![no_main]
use core::{arch::global_asm, fmt::Write};
use libferrix::sys;

global_asm!(".globl _start", "_start:", "xor ebp,ebp", "mov eax,esp", "and esp,-16", "sub esp,12", "push eax", "call inicio");

/// Saida em buffer de pilha (o terminal do rdesk so captura o stdout).
struct Saida { b: [u8; 1024], n: usize }
impl Write for Saida { fn write_str(&mut self, s: &str) -> core::fmt::Result { for &c in s.as_bytes() { if self.n == self.b.len() { self.baixa() } self.b[self.n] = c; self.n += 1 } Ok(()) } }
impl Saida { fn baixa(&mut self) { sys::write(1, &self.b[..self.n]); self.n = 0 } }
#[allow(dead_code)]
fn proc<'a>(p: &[u8], buf: &'a mut [u8]) -> &'a str { let n = sys::ler(p, buf); core::str::from_utf8(&buf[..n]).unwrap_or("") }
#[allow(dead_code)]
fn campo(t: &str, k: &str) -> u32 { t.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim_start_matches(|c| c == ':' || c == ' ').split_whitespace().next()).and_then(|v| v.parse().ok()).unwrap_or(0) }

#[no_mangle]
unsafe extern "C" fn inicio(_sp: *const usize) -> ! { let mut o = Saida { b: [0; 1024], n: 0 }; let r = rodar(&mut o, _sp); o.baixa(); sys::exit(r) }

fn rodar(o: &mut Saida, sp: *const usize) -> u32 {
    let mut b = [0u8; 128]; let t = proc(b"/proc/version\0", &mut b); let v = t.split_whitespace().nth(2).unwrap_or("?");
    let (mut a, mut r, mut m, mut n) = (false, false, false, false);
    let argc = unsafe { *sp };
    for i in 1..argc { let p = unsafe { core::ffi::CStr::from_ptr(*sp.add(1 + i) as *const core::ffi::c_char) }.to_bytes(); if p.first() == Some(&b'-') { for &c in &p[1..] { match c { b'a' => a = true, b'r' => r = true, b'm' => m = true, b'n' => n = true, _ => {} } } } }
    if a { let _ = writeln!(o, "Ferrix ferrix {} #1 Live i686 Ferrix", v); } else if r { let _ = writeln!(o, "{}", v); } else if m { let _ = writeln!(o, "i686"); } else if n { let _ = writeln!(o, "ferrix"); } else { let _ = writeln!(o, "Ferrix"); }
    0
}
#[panic_handler]
fn panico(_: &core::panic::PanicInfo) -> ! { sys::exit(1) }
