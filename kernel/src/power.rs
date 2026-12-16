//! Energia real: desligar/reiniciar por ACPI (FADT/PM1, reset register), leitura de temperatura do C7 e ventoinha pelo EC.
//! Parsing em `kcore::acpi`/`kcore::thermal` (testado no PC); aqui so acesso a memoria fisica, portas e MSR.
//! NAO TESTADO no HP 2133. Suspender (S3) nao e feito: exige codigo de retomada em modo real + restaurar o estado do kernel.
use crate::arch::{inb, inw, outb, outw};
use crate::{tprintln, vfs};
use alloc::{format, string::String, vec::Vec};
use kcore::{acpi, thermal::{self, FanCfg, Guard, Mode}};

fn phys(p: u32, n: usize) -> &'static [u8] { unsafe { core::slice::from_raw_parts(p as usize as *const u8, n) } }
fn phys_table(p: u32) -> Option<&'static [u8]> {
    if p < 0x1000 { return None }
    let len = u32::from_le_bytes(phys(p + 4, 4).try_into().ok()?) as usize;
    if !(36..=1 << 20).contains(&len) { return None }
    Some(phys(p, len))
}
fn rsdp() -> Option<u32> {
    let ebda = (unsafe { core::ptr::read_unaligned(0x40E as *const u16) } as u32) << 4;
    for (a, b) in [(ebda, ebda + 1024), (0xE0000u32, 0x100000u32)] {
        if a < 0x400 { continue }
        let mut p = a & !15;
        while p + 20 <= b { if let Some(r) = acpi::parse_rsdp(phys(p, 20)) { return Some(r) } p += 16 }
    }
    None
}
pub struct Info { pub fadt: acpi::Fadt, pub s5: Option<(u8, u8)>, pub s3: bool }
/// Le FADT + DSDT/SSDTs. `None` = BIOS sem ACPI utilizavel.
pub fn info() -> Option<Info> {
    let rsdt = phys_table(rsdp()?)?;
    let tabs: Vec<&[u8]> = acpi::rsdt_entries(rsdt).into_iter().filter_map(phys_table).collect();
    let fadt = tabs.iter().find_map(|t| acpi::parse_fadt(t))?;
    let mut aml: Vec<&[u8]> = Vec::new();
    if let Some(d) = phys_table(fadt.dsdt) { if acpi::table(d).is_some() { aml.push(d) } }
    aml.extend(tabs.iter().filter(|t| t.starts_with(b"SSDT")));
    Some(Info { fadt, s5: aml.iter().find_map(|t| acpi::sleep_types(t, b"_S5_")), s3: aml.iter().any(|t| acpi::sleep_types(t, b"_S3_").is_some()) })
}
fn spin(n: u32) { for _ in 0..n { core::hint::spin_loop() } }
/// Habilita o modo ACPI (SCI_EN) se a BIOS ainda nao o fez.
fn enable(f: &acpi::Fadt) {
    if f.pm1a_cnt == 0 { return }
    let on = || unsafe { inw(f.pm1a_cnt as u16) } & acpi::SCI_EN != 0;
    if !on() && f.smi_cmd != 0 && f.acpi_enable != 0 { unsafe { outb(f.smi_cmd as u16, f.acpi_enable) }; for _ in 0..3000 { if on() { break } spin(20_000) } }
}
/// Tenta desligar por ACPI (S5). Volta se a BIOS nao ajudar; quem chama usa as portas de emulador depois.
pub fn acpi_off() {
    let Some(i) = info() else { return };
    let Some((a, b)) = i.s5 else { return };
    unsafe { core::arch::asm!("cli") }
    enable(&i.fadt);
    unsafe { outw(i.fadt.pm1a_cnt as u16, acpi::slp_cnt(a)); if i.fadt.pm1b_cnt != 0 { outw(i.fadt.pm1b_cnt as u16, acpi::slp_cnt(b)) } }
    spin(50_000_000);
}
/// Reinicia pelo RESET_REG do FADT (se a BIOS declara); volta se nao houver ou nao funcionar.
pub fn acpi_reset() {
    let Some(Info { fadt: acpi::Fadt { reset: Some((sp, addr, val)), .. }, .. }) = info() else { return };
    unsafe { core::arch::asm!("cli") }
    match sp { 1 if addr < 0x10000 => unsafe { outb(addr as u16, val) }, 0 if addr >= 0x1000 && addr < 0xFFFF_F000 => unsafe { core::ptr::write_volatile(addr as usize as *mut u8, val) }, _ => return }
    spin(50_000_000);
}

// ---- temperatura (MSR do C7) ----
fn cpu_sig() -> (u32, u32) { let (eax, ..) = crate::arch::cpuid(1); ((eax >> 8) & 0xF, ((eax >> 4) & 0xF) | ((eax >> 12) & 0xF0)) }
pub fn cpu_temp() -> Option<i32> {
    let (fam, model) = cpu_sig();
    let msr = thermal::temp_msr(&vfs::cpu_vendor(), fam, model)?;
    if crate::arch::cpuid(1).3 & (1 << 5) == 0 { return None } // sem MSR
    let lo: u32; unsafe { core::arch::asm!("rdmsr", in("ecx") msr, out("eax") lo, out("edx") _, options(nomem, nostack)) }
    thermal::c7_temp(lo)
}

// ---- Embedded Controller (portas 0x62/0x66; leitura/escrita com espera limitada) ----
fn ec_ibf_clear() -> bool { for _ in 0..200_000 { if unsafe { inb(0x66) } & 2 == 0 { return true } } false }
fn ec_obf_set() -> bool { for _ in 0..200_000 { if unsafe { inb(0x66) } & 1 != 0 { return true } } false }
pub fn ec_read(a: u8) -> Option<u8> {
    if !ec_ibf_clear() { return None } unsafe { outb(0x66, 0x80) }
    if !ec_ibf_clear() { return None } unsafe { outb(0x62, a) }
    if !ec_obf_set() { return None } Some(unsafe { inb(0x62) })
}
fn ec_write(a: u8, v: u8) -> bool {
    if !ec_ibf_clear() { return false } unsafe { outb(0x66, 0x81) }
    if !ec_ibf_clear() { return false } unsafe { outb(0x62, a) }
    if !ec_ibf_clear() { return false } unsafe { outb(0x62, v) } true
}
/// Config da ventoinha em cache: /proc/power roda DENTRO do lock do VFS (nao pode chamar vfs::read), entao so `load_cfg` (comando `ventoinha`) le o arquivo.
static CFG: crate::sync::IrqLock<Option<FanCfg>> = crate::sync::IrqLock::new(None);
fn fan_cfg() -> Option<FanCfg> { CFG.lock(|c| c.as_ref().map(|c| FanCfg { reg: c.reg, auto: c.auto, max: c.max, limit: c.limit })) }
fn load_cfg() {
    let t = vfs::read("/etc/ventoinha.conf").or_else(|_| vfs::read("/home/live/.config/ventoinha.conf")).ok();
    let c = t.and_then(|t| FanCfg::parse(&t));
    CFG.lock(|x| *x = c);
}
static GUARD: crate::sync::IrqLock<Option<Guard>> = crate::sync::IrqLock::new(None);
fn mode_now() -> (Mode, bool) { GUARD.lock(|g| g.as_ref().map(|g| (g.want(), g.tripped)).unwrap_or((Mode::Auto, false))) }
/// Aplica a trava termica (so age com o modo maximo ativo): chamada ao ler `/proc/power` e pelo comando `ventoinha`; sem VFS. Se disparar, grava o valor `auto` no EC.
fn enforce() {
    let (Some(c), t) = (fan_cfg(), cpu_temp()) else { return };
    let m = GUARD.lock(|g| g.as_mut().map(|g| g.tick(t)));
    if m == Some(Mode::Auto) && mode_now().1 { ec_write(c.reg, c.auto); }
}
fn set_fan(m: Mode) -> Result<(), String> {
    let c = fan_cfg().ok_or("sem controle de ventoinha: faltam reg/auto/max em /etc/ventoinha.conf (veja 'ventoinha ec-dump')")?;
    let t = cpu_temp().ok_or("sensor de temperatura ilegivel: mantendo automatico")?;
    if m == Mode::Max && t >= c.limit { return Err(format!("CPU a {} C, acima do limite de {} C", t, c.limit)) }
    GUARD.lock(|g| { let mut n = Guard::new(c.limit); n.request(m); *g = Some(n) });
    if ec_write(c.reg, if m == Mode::Max { c.max } else { c.auto }) { Ok(()) } else { Err("EC nao respondeu".into()) }
}

/// Conteudo de /proc/power (chave: valor).
pub fn proc_power() -> String {
    enforce();
    let temp = cpu_temp().map(|t| format!("{} C", t)).unwrap_or("indisponivel".into());
    let (m, trip) = mode_now();
    let fan = match fan_cfg() { None => "somente leitura (EC nao mapeado)".into(), Some(_) => format!("{}{}", if m == Mode::Max { "maximo" } else { "automatico" }, if trip { " (trava termica)" } else { "" }) };
    let ac = match info() { None => "sem ACPI".into(), Some(i) => format!("{}{}", if i.s5.is_some() { "desligar ok" } else { "sem _S5_" }, if i.s3 { ", S3 na BIOS (nao usado)" } else { "" }) };
    format!("cpu_temp: {}\nfan: {}\nacpi: {}\n", temp, fan, ac)
}
pub fn run(uid: u32, args: &[&str]) {
    let root = uid == 0;
    load_cfg();
    let r: Result<(), String> = match args {
        [] | ["status"] => { enforce(); tprintln!("{}", proc_power().trim_end()); Ok(()) }
        ["auto"] if root => set_fan(Mode::Auto).map(|_| tprintln!("ventoinha: automatico")),
        ["max"] if root => set_fan(Mode::Max).map(|_| tprintln!("ventoinha: maximo (volta ao automatico se passar do limite)")),
        ["auto" | "max" | "ec-dump"] if !root => Err("precisa de root (use sudo)".into()),
        ["ec-dump"] => {
            tprintln!("EC (leitura via 0x62/0x66); mande este quadro para mapear a ventoinha:");
            for row in 0..16u8 { let mut l = format!("{:02x}:", row * 16); for c in 0..16u8 { match ec_read(row * 16 + c) { Some(v) => l += &format!(" {:02x}", v), None => l += " --" } } tprintln!("{}", l) }
            Ok(())
        }
        _ => { tprintln!("uso: ventoinha [status] | sudo ventoinha auto|max|ec-dump   (energia: 'acpi')"); Ok(()) }
    };
    if let Err(e) = r { tprintln!("ventoinha: {}", e) }
}
pub fn acpi_cmd() {
    match info() {
        None => tprintln!("acpi: BIOS sem ACPI utilizavel (desligar usa so portas de emulador)"),
        Some(i) => tprintln!("acpi: PM1a_CNT={:#x} PM1b_CNT={:#x} SMI_CMD={:#x} reset={}\n_S5_ (desligar): {}\n_S3_ (suspender): {}", i.fadt.pm1a_cnt, i.fadt.pm1b_cnt, i.fadt.smi_cmd,
            i.fadt.reset.map(|r| format!("{:?}", r)).unwrap_or("nao declarado".into()), i.s5.map(|(a, b)| format!("tipos {},{}", a, b)).unwrap_or("nao achado".into()), if i.s3 { "existe na BIOS, mas o kernel nao sabe retomar: nao usado" } else { "nao achado" }),
    }
}
