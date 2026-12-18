//! Saida de texto do kernel: VGA + serial. `kprint!`/`kprintln!` (com trava de IRQ) e `panic_print` (sem trava).
use crate::{serial, sync::IrqLock, vga::Vga};
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, Ordering};
static QUIET: AtomicBool = AtomicBool::new(false);

static VGA: IrqLock<Vga> = IrqLock::new(Vga::new());
pub struct Both;
impl Write for Both {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        crate::klog::push(s.as_bytes());
        for b in s.bytes() {
            serial::write_byte(if b == b'\n' { b'\r' } else { b }); if b == b'\n' { serial::write_byte(b'\n') }
        }
        if !QUIET.load(Ordering::Relaxed) { vga_str(s) }
        Ok(())
    }
}
/// Unicode -> CP437 (cedilha, acentos comuns e setas); o resto vira '?'.
pub fn cp437(c: char) -> u8 {
    match c {
        '\u{0}'..='\u{7f}' => c as u8,
        'ç' => 0x87, 'Ç' => 0x80, 'ü' => 0x81, 'é' => 0x82, 'â' => 0x83, 'ä' => 0x84, 'à' => 0x85, 'ê' => 0x88, 'è' => 0x8A, 'í' => 0xA1, 'ó' => 0xA2, 'ú' => 0xA3,
        'ñ' => 0xA4, 'Ñ' => 0xA5, 'á' => 0xA0, 'õ' | 'ô' | 'ö' => 0x94, 'ã' => 0x83, '´' => b'\'', '¨' => b'"', '↑' => 0x18, '↓' => 0x19, '←' => 0x1B, '→' => 0x1A,
        '─' => 0xC4, '│' => 0xB3, '┌' => 0xDA, '┐' => 0xBF, '└' => 0xC0, '┘' => 0xD9, '█' => 0xDB, _ => b'?',
    }
}
/// Escreve so na tela VGA (sem serial nem log): usado por GRUB/editor de linha.
pub fn vga_str(s: &str) {
    VGA.lock(|v| {
        let (mut fg, mut bold) = (7u8, false);
        let mut it = s.chars().peekable();
        while let Some(c) = it.next() {
            if c == '\x1b' && it.peek() == Some(&'[') {
                it.next();
                let (mut ps, mut np, mut n, mut ok) = ([0u32; 6], 0usize, 0u32, false);
                while let Some(d) = it.next() {
                    match d {
                        '0'..='9' => n = n.saturating_mul(10).saturating_add(d as u32 - 48),
                        ';' => { if np < 6 { ps[np] = n; np += 1 } n = 0 }
                        'm' => { if np < 6 { ps[np] = n; np += 1 } ok = true; break }
                        _ => break,
                    }
                }
                if ok {
                    const M: [u8; 8] = [0, 4, 2, 6, 1, 5, 3, 7];
                    for &p in &ps[..np] {
                        match p { 0 | 39 => { fg = 7; bold = false } 1 => bold = true, 22 => bold = false, 30..=37 => fg = M[(p - 30) as usize], 90..=97 => { fg = M[(p - 90) as usize] | 8 } _ => {} }
                    }
                    v.set_color(fg | if bold { 8 } else { 0 }, 0);
                }
                continue;
            }
            v.put(cp437(c))
        }
        v.cursor()
    })
}
/// Saida do TTY/shell: tela + serial, mas nao entra no log do kernel.
static CAP: crate::sync::IrqLock<Option<alloc::string::String>> = crate::sync::IrqLock::new(None);
/// Desvia a saida do tty/shell para um buffer (usado pelo terminal grafico via syscall 503), no maximo 64 KiB.
pub fn capture_begin() { CAP.lock(|c| *c = Some(alloc::string::String::new())) }
pub fn capture_end() -> alloc::string::String { CAP.lock(|c| c.take()).unwrap_or_default() }
pub fn tty_str(s: &str) {
    if CAP.lock(|c| match c { Some(b) => { if b.len() < 65536 { b.push_str(s) } true } None => false }) { return }
    for b in s.bytes() { serial::write_byte(if b == b'\n' { b'\r' } else { b }); if b == b'\n' { serial::write_byte(b'\n') } }
    vga_str(s)
}
pub struct Tty;
impl Write for Tty { fn write_str(&mut self, s: &str) -> fmt::Result { tty_str(s); Ok(()) } }
pub fn _tprint(a: fmt::Arguments) { let _ = Tty.write_fmt(a); }
#[macro_export] macro_rules! tprint { ($($t:tt)*) => { $crate::console::_tprint(format_args!($($t)*)) } }
#[macro_export] macro_rules! tprintln { () => { $crate::tprint!("\n") }; ($($t:tt)*) => { { $crate::tprint!($($t)*); $crate::tprint!("\n") } } }
pub fn set_quiet(q: bool) { QUIET.store(q, Ordering::Relaxed) }
pub fn cols() -> usize { crate::vga::dims().0 }
pub fn rows() -> usize { crate::vga::dims().1 }
pub fn pos() -> (usize, usize) { VGA.lock(|v| v.pos()) }
pub fn set_pos(r: usize, c: usize) { VGA.lock(|v| { v.set_pos(r, c); v.cursor() }) }
pub fn save(out: &mut [u16]) -> (usize, usize) { VGA.lock(|v| { v.snapshot(out); v.pos() }) }
pub fn restore(src: &[u16], r: usize, c: usize) { VGA.lock(|v| { v.load(src, r, c); v.cursor() }) }
pub fn show_cursor(on: bool) { VGA.lock(|v| v.show_cursor(on)) }
pub fn set_attr(fg: u8, bg: u8) { VGA.lock(|v| v.set_color(fg, bg)) }
pub fn init() { serial::init(); VGA.lock(|v| { v.set_color(7, 0); v.clear() }) }
pub fn set_color(fg: u8) { VGA.lock(|v| v.set_color(fg, 0)) }
pub fn _print(a: fmt::Arguments) { let _ = Both.write_fmt(a); }
#[macro_export] macro_rules! kprint { ($($t:tt)*) => { $crate::console::_print(format_args!($($t)*)) } }
#[macro_export] macro_rules! kprintln { () => { $crate::kprint!("\n") }; ($($t:tt)*) => { { $crate::kprint!($($t)*); $crate::kprint!("\n") } } }
pub fn clear() { VGA.lock(|v| { v.clear(); v.cursor() }) }
pub fn cell(row: usize, col: usize, b: u8, attr: u8) { VGA.lock(|v| v.cell(row, col, b, attr)) }
