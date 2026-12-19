//! /usr/bin/neofetch: programa de terminal separado do kernel (patch 5). Le /proc/{cpuinfo,meminfo,uptime}; sem libc. Build: `make neofetch`.
#![no_std]
#![no_main]
use core::{arch::global_asm, fmt::Write};
use libferrix::sys;

global_asm!(".globl _start", "_start:", "xor ebp,ebp", "mov eax,esp", "and esp,-16", "sub esp,12", "push eax", "call inicio");

const LOGO: [&str; 21] = [
    r"             /===========\",
    r"            ==+$HM####@H%;=",
    r"          /H###############M\",
    r"          ,@################+",
    r"           .H##############+",
    r"             X############/",
    r"              $##########/",
    r"               %########/",
    r"                /X/;;+X/",
    r"",
    r"                 -XHHX-",
    r"                ,######,",
    r"#############X  .M####M.  X#############",
    r"##############-   -//-   -##############",
    r"X##############%,      ,+##############X",
    r"-##############X        X##############-",
    r" %############%          %############%",
    r"  %##########;            ;##########%",
    r"   ;#######M=              =M#######;",
    r"    .+M###@,                ,@###M+.",
    r"       :XH.                  .HX:",
];

/// Buffer de saida em pilha (o terminal do rdesk so captura o stdout).
struct Saida { b: [u8; 4096], n: usize }
impl Write for Saida { fn write_str(&mut self, s: &str) -> core::fmt::Result { for &c in s.as_bytes() { if self.n == self.b.len() { self.baixa() } self.b[self.n] = c; self.n += 1 } Ok(()) } }
impl Saida { fn baixa(&mut self) { sys::write(1, &self.b[..self.n]); self.n = 0 } }

fn proc<'a>(p: &[u8], buf: &'a mut [u8; 1024]) -> &'a str { let n = sys::ler(p, buf); core::str::from_utf8(&buf[..n]).unwrap_or("") }
/// Valor de `chave` (ate o fim da linha) num texto "chave: valor".
fn campo<'a>(t: &'a str, chave: &str) -> Option<&'a str> { t.lines().find_map(|l| l.strip_prefix(chave)).map(|v| v.trim_start_matches(|c| c == ':' || c == ' ' || c == '\t').trim()) }
fn kib(k: u32) -> (u32, &'static str) { if k >= 1024 { (k / 1024, "MiB") } else { (k, "KiB") } }

#[no_mangle]
unsafe extern "C" fn inicio(_sp: *const usize) -> ! { sys::exit(rodar()) }

fn rodar() -> u32 {
    let (mut bc, mut bm, mut bu) = ([0u8; 1024], [0u8; 1024], [0u8; 1024]); // um buffer por arquivo: sem alocador
    let cpu = { let t = proc(b"/proc/cpuinfo\0", &mut bc); let c = campo(t, "model name").unwrap_or(""); if c.is_empty() { campo(t, "vendor_id").unwrap_or("?") } else { c } };
    let t = proc(b"/proc/meminfo\0", &mut bm);
    let n = |k| campo(t, k).and_then(|v| v.split_whitespace().next()).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let (total, heap_livre, frames) = (n("MemTotal"), n("HeapFree"), n("FramesFree"));
    let usado = total.saturating_sub(heap_livre + frames);
    let up = { let t = proc(b"/proc/uptime\0", &mut bu); t.split('.').next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0) };
    let user = if sys::getuid() == 0 { "root@ferrix" } else { "live@ferrix" };
    let (y, r) = ("\x1b[1;33m", "\x1b[0m");
    let mut o = Saida { b: [0; 4096], n: 0 };
    for i in 0..LOGO.len() {
        let mut cur = 0u8;
        for ch in LOGO[i].chars() {
            if ch != ' ' { let k = if ch == '#' { 2 } else { 1 }; if k != cur { cur = k; let _ = o.write_str(if k == 2 { "\x1b[1;33m" } else { "\x1b[22;33m" }); } }
            let _ = o.write_char(ch);
        }
        let _ = o.write_str("\x1b[0m");
        if i <= 10 { for _ in LOGO[i].chars().count()..42 { let _ = o.write_char(' '); } let _ = o.write_str("  "); }
        let (u, un) = kib(usado); let (t, tn) = kib(total);
        let _ = match i {
            0 => write!(o, "{y}{user}{r}"),
            1 => { for _ in 0..user.len() { let _ = o.write_char('-'); } Ok(()) }
            2 => write!(o, "{y}OS{r}: Ferrix i686"),
            3 => write!(o, "{y}Kernel{r}: Ferrix"),
            4 => write!(o, "{y}Uptime{r}: {} min {} s", up / 60, up % 60),
            5 => write!(o, "{y}Shell{r}: ferrix-sh"),
            6 => write!(o, "{y}CPU{r}: {}", cpu),
            7 => write!(o, "{y}Memory{r}: {} {} / {} {} ({}%)", u, un, t, tn, usado as u64 * 100 / (total as u64).max(1)),
            9 => { for c in [90u8, 31, 32, 33, 34, 35, 36, 37] { let _ = write!(o, "\x1b[{}m\u{2588}\u{2588}\u{2588}", c); } o.write_str(r) }
            _ => Ok(()),
        };
        let _ = o.write_char('\n');
    }
    o.baixa(); 0
}

#[panic_handler]
fn panico(_: &core::panic::PanicInfo) -> ! { sys::exit(1) }
