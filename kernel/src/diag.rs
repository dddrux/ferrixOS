//! Tela de status enxuta (sem repeticao), testes de video e som e menu do live boot.
use crate::{arch, console, installer, keyboard, klog, kmod::{self, Kind, St}, pit};
use crate::{kprint, kprintln};
use alloc::string::String;
use kcore::scancode::Key;

static HEADER: crate::sync::IrqLock<String> = crate::sync::IrqLock::new(String::new());
pub fn set_header(s: String) { HEADER.lock(|h| *h = s) }

pub fn screen(selftest: (u32, u32)) {
    console::clear(); console::set_color(11); HEADER.lock(|h| kprintln!("{}", h)); console::set_color(7);
    kprintln!("selftest  {}/{}", selftest.1 - selftest.0, selftest.1);
    let (ok, ab, fa) = kmod::counts();
    kprint!("modulos   {} ativos", ok); if ab > 0 { kprint!(", {} sem hardware", ab) } if fa > 0 { kprint!(", {} com erro", fa) } kprintln!();
    kmod::rows(|rows| for r in rows {
        let (c, tag) = match r.st { St::Ok => (10, "ok"), St::Absent => (8, "--"), St::Fail => (12, "ERRO") };
        console::set_color(c); kprint!("  {:<5} {:<11} {:<4}", r.kind, r.name, tag); console::set_color(7); kprintln!(" {}", r.info);
    });
    kprintln!("\n[v] video  [s] som  [m] pci  [a] acpi  [l] log  [i] instalar (nao implementado)  [q] login  [r] reiniciar");
}

fn key() -> char { loop { match keyboard::read_key() { Some(Key::Char(c)) => return c, Some(_) => {} None => arch::hlt() } } }

/// Teste de video: modulo da GPU (se houver) + 16 cores em modo texto (vale para qualquer placa).
pub fn video() {
    let r = kmod::run_test(Kind::Video);
    console::clear();
    for row in 0..8 { for col in 0..80 { console::cell(row + 2, col, 0xDB, (col / 5) as u8) } }                 // 16 blocos, cor = fg
    for row in 0..3 { for col in 0..80 { console::cell(row + 11, col, if (col / 2 + row) % 2 == 0 { 0xB1 } else { 0xB2 }, 0x0F) } }
    console::cell(0, 0, 0, 0); console::set_color(7);
    for (i, ch) in b"TESTE DE VIDEO - 16 cores e padroes. Se algo estiver cortado ou torto, anote.".iter().enumerate() { console::cell(0, i, *ch, 0x0E) }
    let msg = match r { Some((n, Ok(s))) => alloc::format!("{}: {}", n, s), Some((n, Err(e))) => alloc::format!("{}: FALHOU - {}", n, e), None => "nenhum modulo de GPU ativo (usando VGA padrao)".into() };
    for (i, ch) in msg.bytes().take(80).enumerate() { console::cell(15, i, ch, 0x07) }
    let n = crate::pci::all().iter().filter(|d| d.class >> 16 == 3).count();
    for (i, ch) in alloc::format!("controladores de video no PCI: {}   (qualquer tecla volta)", n).bytes().take(80).enumerate() { console::cell(17, i, ch, 0x07) }
    key();
}

/// Teste de som: modulo HDA (se houver) senao alto-falante do PC (PIT canal 2).
pub fn sound() {
    kprintln!();
    match kmod::run_test(Kind::Audio) {
        Some((n, Ok(s))) => { kprintln!("som: {}: {}", n, s); return }
        Some((n, Err(e))) => kprintln!("som: {}: FALHOU - {} (tentando alto-falante do PC)", n, e),
        None => kprintln!("som: sem modulo de audio ativo (tentando alto-falante do PC)"),
    }
    unsafe {
        let d = 1_193_182 / 440; arch::outb(0x43, 0xB6); arch::outb(0x42, d as u8); arch::outb(0x42, (d >> 8) as u8);
        let v = arch::inb(0x61); arch::outb(0x61, v | 3);
        let t0 = pit::ticks(); while pit::ticks().wrapping_sub(t0) < 30 { arch::hlt() }
        arch::outb(0x61, v & !3);
    }
    kprintln!("som: bip de 440 Hz no alto-falante do PC");
}

fn pci_list() {
    kprintln!();
    for d in crate::pci::all() { kprintln!("  {:02x}:{:02x}.{} {:04x}:{:04x} classe {:04x}", d.bus, d.dev, d.func, d.vendor, d.device, d.class >> 8) }
}

// ---- ACPI: despeja DSDT/SSDT em hex no log (limite do log: 20 KB por boot => pedacos de 6 KB) ----
fn rd32(p: usize) -> u32 { unsafe { core::ptr::read_unaligned(p as *const u32) } }
fn rd8(p: usize) -> u8 { unsafe { core::ptr::read_volatile(p as *const u8) } }
fn acpi_rsdp() -> Option<usize> {
    let ebda = (unsafe { core::ptr::read_unaligned(0x40E as *const u16) } as usize) << 4;
    for (a, b) in [(ebda, ebda + 1024), (0xE0000usize, 0x100000usize)] {
        if a < 0x400 { continue }
        let mut p = a & !15;
        while p + 20 <= b { if (0..8).all(|i| rd8(p + i) == b"RSD PTR "[i]) { return Some(p) } p += 16 }
    }
    None
}
fn acpi_tables() -> alloc::vec::Vec<(String, usize, usize)> {
    let mut v = alloc::vec::Vec::new();
    let Some(r) = acpi_rsdp() else { kprintln!("acpi: RSDP nao encontrado"); return v };
    let rsdt = rd32(r + 16) as usize;
    let len = rd32(rsdt + 4) as usize;
    kprintln!("acpi: rsdp {:#x} rsdt {:#x} len {}", r, rsdt, len);
    if len < 36 || len > 4096 { return v }
    let mut fadt = 0usize;
    for i in 0..(len - 36) / 4 {
        let t = rd32(rsdt + 36 + i * 4) as usize;
        let sig: String = (0..4).map(|k| rd8(t + k) as char).collect();
        let tl = rd32(t + 4) as usize;
        if sig == "FACP" { fadt = t }
        if sig == "SSDT" { v.push((sig, t, tl)) } else if sig != "FACP" { kprintln!("acpi: {} {:#x} len {} (nao despejada)", sig, t, tl) }
    }
    if fadt != 0 { let d = rd32(fadt + 40) as usize; let dl = rd32(d + 4) as usize; v.insert(0, (String::from("DSDT"), d, dl)) }
    v
}
fn acpi_dump() {
    let t = acpi_tables();
    let mut total = 0usize;
    for (n, a, l) in &t { kprintln!("acpi: {} {:#x} len {}", n, a, l); if *l > 1 << 20 { return } total += l }
    kprintln!("acpi: total {} bytes = {} pedacos de 6144; aperte 0-9 para despejar o pedaco (outra tecla sai)", total, (total + 6143) / 6144);
    loop {
        let c = key();
        let Some(n) = c.to_digit(10) else { return };
        let (ini, fim) = (n as usize * 6144, (n as usize * 6144 + 6144).min(total));
        if ini >= total { kprintln!("acpi: pedaco {} alem do fim", n); continue }
        kprintln!("acpi: pedaco {} bytes {}..{}", n, ini, fim);
        let mut off = 0usize; let mut line = String::new(); let mut sum = 0u32;
        for (_, a, l) in &t {
            for i in 0..*l {
                let g = off + i;
                if g < ini || g >= fim { continue }
                if (g - ini) % 32 == 0 { if !line.is_empty() { kprintln!("{}", line); line.clear() } line = alloc::format!("{:06x}:", g) }
                let b = rd8(a + i); sum = sum.wrapping_add(b as u32); line.push_str(&alloc::format!("{:02x}", b));
            }
            off += l;
        }
        if !line.is_empty() { kprintln!("{}", line) }
        kprintln!("acpi: fim pedaco {} soma {:#x}", n, sum);
        klog::flush_quiet();
    }
}

pub fn menu(st: (u32, u32)) {
    kprintln!("pronto - aperte uma tecla:");
    loop {
        match key() {
            'v' => { kprintln!("\n> video: testando..."); video(); screen(st) }
            's' => { kprintln!("\n> som: testando (~1 s)..."); sound(); kprintln!("som: fim do teste") }
            'm' => { kprintln!("\n> pci:"); pci_list() }
            'a' => { kprintln!("\n> acpi:"); acpi_dump() }
            'i' => kprintln!("\n> instalar: {}", installer::run().unwrap_err()),
            'l' => {
                kprintln!("\n> log:");
                let (tot, pend, perd, disco) = klog::status();
                match klog::flush() { Ok(n) => kprintln!("log: {} bytes gravados no pendrive agora ({} no total, {} descartados)", n, tot, perd), Err(e) => kprintln!("log: {} ({} bytes pendentes, disco {})", e, pend, if disco { "ok" } else { "ausente" }) }
            }
            'q' => return,
            'r' => { kprintln!("\n> reiniciando..."); klog::flush_quiet(); arch::reboot() }
            c => kprintln!("\n(tecla '{}' sem funcao)", c),
        }
        klog::flush_quiet();
    }
}
