//! /usr/bin/lsmod: programa de terminal separado do kernel (patch 5). Sem libc; le /proc. Build: `make cmds`.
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

fn rodar(o: &mut Saida, _sp: *const usize) -> u32 {
    let mut b = [0u8; 2048]; let t = proc(b"/proc/modules\0", &mut b);
    let _ = writeln!(o, "{:<12}{:<7}{}", "Module", "Type", "Status");
    for l in t.lines() { let mut w = l.split_whitespace(); let (n, k, s) = (w.next().unwrap_or(""), w.next().unwrap_or(""), w.next().unwrap_or(""));
        let _ = writeln!(o, "{:<12}{:<7}{}", n, k, if s == "Absent" { "No hardware" } else { s }); }
    0
}
#[panic_handler]
fn panico(_: &core::panic::PanicInfo) -> ! { sys::exit(1) }
