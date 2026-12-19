//! /usr/bin/free: programa de terminal separado do kernel (patch 5). Sem libc; le /proc. Build: `make cmds`.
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
    let mut b = [0u8; 256]; let t = proc(b"/proc/meminfo\0", &mut b);
    let (ram, heap, hf, fr) = (campo(t, "MemTotal"), campo(t, "HeapTotal"), campo(t, "HeapFree"), campo(t, "FramesFree"));
    let _ = writeln!(o, "{:<8}{:>10}{:>10}{:>10}", "", "total", "used", "free");
    let _ = writeln!(o, "{:<8}{:>10}{:>10}{:>10}", "Heap:", heap, heap.saturating_sub(hf), hf);
    let _ = writeln!(o, "{:<8}{:>10}{:>10}{:>10}", "RAM:", ram, "-", "-");
    let _ = writeln!(o, "{:<8}{:>10}{:>10}{:>10}   (kB, free frames x 4 kB)", "Frames:", "-", "-", fr); 0
}
#[panic_handler]
fn panico(_: &core::panic::PanicInfo) -> ! { sys::exit(1) }
