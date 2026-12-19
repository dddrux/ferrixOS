//! Ferrix - kernel Unix-like em Rust para o HP 2133 (VIA C7-M, i686). Base: boot, memoria, interrupcoes, console.
#![allow(unused_unsafe)]
#![no_std]
#![no_main]
extern crate alloc;

mod home;
mod discos;
mod usb; mod uhci;
mod arch;
mod bios;
mod console;
mod diag;
mod drv; mod e1000;
mod hal;
mod installer;
#[path = "../../abi/kapi.rs"] pub mod kapi;
mod kelf;
mod klog;
mod kmod;
mod pci;
mod gdt;
mod grub;
mod rtc;
mod som;
mod shell;
mod tty;
mod fpk; mod epe; mod hwprofile;
mod f3dbench;
mod power;
mod accel; mod bochs;
#[path = "../../pkg/lightdm/src/dm.rs"] mod dm;
mod vfs;
mod idt;
mod keyboard;
mod exec;
mod fb;
mod fd;
mod input;
mod image;
mod uland;
mod usock;
mod mem;
mod net;
mod paging;
mod syscall; mod syscall_ext;
mod task;
mod pic;
mod pit;
mod selftest;
mod serial;
mod sync;
mod testexit;
mod vga;

use core::arch::global_asm;
use core::panic::PanicInfo;

pub const NAME: &str = "Ferrix";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

global_asm!(r#"
.section .text._start, "ax"
.global _start
_start:
    cli
    cld
    movl $kstack_top, %esp
    xorl %ebp, %ebp
    movl $__bss_start, %edi
    movl $__bss_end, %ecx
    subl %edi, %ecx
    xorl %eax, %eax
    rep stosb
    call kmain
1:  cli
    hlt
    jmp 1b
.section .bss.kstack, "aw", @nobits
.align 16
kstack: .skip 65536
.global kstack_top
kstack_top:
"#, options(att_syntax));

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    console::set_quiet(false);
    kprintln!("\n*** PANIC DO KERNEL: {} ***", info);
    klog::flush_quiet();
    testexit::fail()
}

#[no_mangle]
pub extern "C" fn kmain() -> ! {
    console::init();
    let (_, b, c, d) = arch::cpuid(0);
    let mut v = [0u8; 12];                                  // ainda sem heap: nada de alocar aqui
    for (i, w) in [b, d, c].iter().enumerate() { v[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes()) }
    gdt::init(); idt::init(); pic::init();
    let m = mem::init();
    paging::init(m.heap_start + m.heap_kib * 1024, mem::ram_top());
    task::init();
    pit::init(); keyboard::init();
    arch::sti();
    bios::init();
    arch::cli(); input::init(); arch::sti();
    if !cfg!(feature = "qemu-exit") { fb::init() }
    let opts = if cfg!(feature = "qemu-exit") { grub::Opts::default() } else { grub::run() };   // seletor de boot (estilo GRUB)
    if opts.us { keyboard::set_layout(true) }
    console::set_quiet(opts.quiet);
    diag::set_header(alloc::format!("{} {} live | cpu {} | ram {} MiB | heap {} MiB", NAME, VERSION, core::str::from_utf8(&v).unwrap_or("?"), m.ram_kib / 1024, m.heap_kib / 1024));
    unit_banner();
    starting("PCI Bus Enumeration"); pci::init(); started("PCI Bus Enumeration", None);
    if opts.nofb { fb::disable() }
    starting("Persistent Log (LOG.TXT)");
    match klog::attach() { Ok(r) => started("Persistent Log (LOG.TXT)", Some(&alloc::format!("{}", r))), Err(e) => failed("Persistent Log (LOG.TXT)", &alloc::format!("{}", e)) }
    starting("Home Filesystem");
    match home::attach() { Ok(r) => started("Home Filesystem", Some(&alloc::format!("{}", r))), Err(e) => failed("Home Filesystem (memory only)", &alloc::format!("{}", e)) }
    starting("ROM Storage");
    match home::attach_roms() { Ok(r) => started("ROM Storage", Some(&alloc::format!("{}", r))), Err(e) => failed("ROM Storage", &alloc::format!("{}", e)) }
    starting("Removable Disk Manager");
    discos::init(opts.cmdline.split_whitespace().any(|t| t == "usbnativo"));                                         // pendrives vistos pela BIOS -> /mnt
    started("Removable Disk Manager", None);
    starting("Userland Package (FXDT)");
    match uland::load() { Ok(n) => started("Userland Package (FXDT)", Some(&alloc::format!("rx {} KiB", n / 1024))), Err(e) => failed("Userland Package (FXDT)", &alloc::format!("{}", e)) }
    starting("Kernel Self-test");
    let st = selftest::run();
    if st.0 == 0 { started("Kernel Self-test", Some(&alloc::format!("{}/{}", st.1, st.1))) } else { failed("Kernel Self-test", &alloc::format!("{}/{} falharam", st.0, st.1)) }
    starting("Built-in Kernel Modules");
    kmod::load_builtin();                                   // drivers internos (drv.rs)
    started("Built-in Kernel Modules", None);
    starting("External Kernel Modules (.ko)");
    kelf::load_pack();                                      // modulos externos (.ko) anexados na imagem
    started("External Kernel Modules (.ko)", None);
    klog::flush_quiet();
    if st.0 != 0 { console::set_quiet(false); testexit::fail() }
    if cfg!(feature = "qemu-exit") { if !matches!(task::run_wait("/init-demo", &[]), Ok(0)) { console::set_quiet(false); kprintln!("usertest falhou"); testexit::fail() } kprintln!("selftest {}/{}", st.1 - st.0, st.1); kprintln!("ram {} MiB", m.ram_kib / 1024); testexit::pass() }
    shell::set_boot(shell::BootInfo { cmdline: opts.cmdline.clone(), st, ram_kib: m.ram_kib, heap_kib: m.heap_kib });
    if opts.diag { console::set_quiet(false); diag::screen(st); diag::menu(st) }
    if !opts.quiet { boot_report(st) }
    tty::run(&opts)
}

// ---- Linhas de boot em estilo systemd, impressas ao vivo a cada etapa real do kmain ----
fn unit_banner() { console::set_color(7); kprintln!("\nWelcome to {} {}!\n", NAME, VERSION) }
fn starting(n: &str) { console::set_color(7); kprintln!("         Starting {}...", n) }
fn started(n: &str, d: Option<&str>) {
    console::set_color(7); kprint!("[ "); console::set_color(10); kprint!(" OK "); console::set_color(7);
    match d { Some(x) => kprintln!(" ] Started {}. ({})", n, x), None => kprintln!(" ] Started {}.", n) }
}
fn failed(n: &str, e: &str) {
    console::set_color(7); kprint!("[ "); console::set_color(12); kprint!("FAILED"); console::set_color(7);
    kprintln!(" ] Failed to start {}: {}", n, e)
}

/// Resumo do boot em estilo systemd (so o que de fato aconteceu: autoteste e modulos carregados).
fn boot_report(_st: (u32, u32)) {
    let ok = |m: &str| { console::set_color(7); kprint!("[ "); console::set_color(10); kprint!(" OK "); console::set_color(7); kprintln!(" ] {}", m) };
    let bad = |m: &str| { console::set_color(7); kprint!("[ "); console::set_color(12); kprint!("FAILED"); console::set_color(7); kprintln!(" ] {}", m) };
    kprintln!();
    kmod::rows(|rows| for r in rows { match r.st { kmod::St::Ok => ok(&alloc::format!("Loaded {} module {}.", r.kind, r.name)), kmod::St::Fail => bad(&alloc::format!("Loading {} module {}.", r.kind, r.name)), kmod::St::Absent => {} } });
    ok("Mounted tmpfs on /."); ok("Reached target Multi-User System.");
    ok("Started Getty on tty1-tty6.");
    if fb::active() { ok("Started Display Manager on tty7."); }
    keyboard::sleep_ms(600);
}
