//! Shell do kernel (ainda sem processos): comandos internos, aspas, `>` e `>>`. Cada TTY tem a sua `Session`.
use crate::{arch, console, diag, keyboard, klog, kmod, mem, pci, pit, rtc, sync::IrqLock, tprint, tprintln, vfs};
use alloc::{format, string::{String, ToString}, vec::Vec};
use core::fmt::Write;
macro_rules! w { ($($t:tt)*) => {{ let _ = write!($($t)*); }} }
macro_rules! wl { ($($t:tt)*) => {{ let _ = writeln!($($t)*); }} }

const NEOFETCH_LOGO: [&str; 21] = [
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

#[derive(Clone)] pub struct BootInfo { pub cmdline: String, pub st: (u32, u32), pub ram_kib: u32, pub heap_kib: u32 }
static BOOT: IrqLock<BootInfo> = IrqLock::new(BootInfo { cmdline: String::new(), st: (0, 0), ram_kib: 0, heap_kib: 0 });
pub fn set_boot(b: BootInfo) { BOOT.lock(|x| *x = b) }
pub fn boot() -> BootInfo { BOOT.lock(|x| x.clone()) }

/// KiB -> "100 MiB" ou "1.00 GiB" (estilo neofetch).
fn fmt_kib(k: u32) -> String { if k >= 1 << 20 { format!("{}.{:02} GiB", k >> 20, (k & ((1 << 20) - 1)) as u64 * 100 >> 20) } else { format!("{} MiB", k >> 10) } }
pub const COMMANDS: &[&str] = &["cat", "cd", "clear", "cp", "date", "ntp", "dhcp", "diag", "dmesg", "somteste", "echo", "exit", "fpk", "pkg", "epe", "lshw", "ventoinha", "acpi", "accel", "f3dbench", "init", "runlevel", "telinit", "free", "halt", "help", "history", "hostname", "id", "ifconfig", "loadkeys", "log", "logout", "ls", "lscpu", "lsmod", "lspci", "mkdir", "mv", "neofetch", "nslookup", "ping", "poweroff", "ps", "pwd", "reboot", "rm", "shutdown", "sleep", "sudo", "top", "startx", "touch", "tty", "uname", "uptime", "usertest", "version", "whoami", "wifi", "wallpaper", "view", "browse"];

pub struct Session { pub uid: u32, pub user: String, pub home: String, pub cwd: String, pub tty: usize, pub hist: Vec<String> }
#[derive(PartialEq, Eq)] pub enum Flow { Continue, Logout }

pub fn prompt(s: &Session) -> (String, String) {
    let cwd = if s.cwd == s.home { "~".to_string() } else if s.cwd.starts_with(&format!("{}/", s.home)) { format!("~{}", &s.cwd[s.home.len()..]) } else { s.cwd.clone() };
    (format!("{}@ferrix", s.user), format!(":{}{} ", cwd, if s.uid == 0 { '#' } else { '$' }))
}

fn tokenize(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut q, mut any) = (Vec::new(), String::new(), None::<char>, false);
    for c in line.chars() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some(_), c) => cur.push(c),
            (None, '"') | (None, '\'') => { q = Some(c); any = true }
            (None, c) if c.is_whitespace() => { if any || !cur.is_empty() { out.push(core::mem::take(&mut cur)); any = false } }
            (None, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() { out.push(cur) }
    out
}

pub fn exec(s: &mut Session, line: &str) -> Flow {
    let l = line.trim_start();
    // comandos que levam senha: registra so o nome
    let secreto = l.contains("wifi") || l.contains("passwd");
    klog::event("shell", format_args!("{}: {}", s.user, if secreto { l.split(' ').next().unwrap_or("") } else { l }));
    if l == "sudo" || l.starts_with("sudo ") {   // roda o comando como root (so root e o usuario live 1000 estao no sudoers)
        let rest = l[4..].trim_start();
        if rest.is_empty() { tprintln!("uso: sudo comando [args]"); return Flow::Continue }
        if s.uid != 0 && !sudo_ok(&s.user) { tprintln!("sudo: {} nao esta no arquivo sudoers", s.user); return Flow::Continue }
        let (u, user, home) = (s.uid, core::mem::replace(&mut s.user, String::from("root")), core::mem::replace(&mut s.home, String::from("/root")));
        s.uid = 0; let f = exec(s, rest); s.uid = u; s.user = user; s.home = home; return f;
    }
    let mut t = tokenize(line);
    let mut redir = None;
    if let Some(i) = t.iter().position(|x| x == ">" || x == ">>") {
        if i + 1 >= t.len() { tprintln!("sh: syntax error near unexpected token `newline'"); return Flow::Continue }
        redir = Some((t[i + 1].clone(), t[i] == ">>")); t.truncate(i);
    }
    if t.is_empty() { return Flow::Continue }
    let a: Vec<&str> = t[1..].iter().map(|x| x.as_str()).collect();
    let mut o = String::new();
    let flow = run(s, &t[0], &a, &mut o);
    match redir {
        Some((f, app)) => {
            let p = vfs::norm(&s.cwd, &f);
            if !vfs::can_write(s.uid, &p) { tprintln!("sh: {}: Permission denied", f) } else if let Err(e) = vfs::write(&p, &o, app) { tprintln!("sh: {}: {}", f, e) }
        }
        None => tprint!("{}", o),
    }
    crate::home::save_quiet();
    flow
}

fn class_name(c: u16) -> String {
    match c { 0x0600 => "Host bridge", 0x0601 => "ISA bridge", 0x0604 => "PCI bridge", 0x0680 => "Bridge", 0x0101 => "IDE interface", 0x0106 => "SATA controller", 0x0200 => "Ethernet controller", 0x0280 => "Network controller",
        0x0300 => "VGA compatible controller", 0x0401 => "Multimedia audio controller", 0x0403 => "Audio device", 0x0c03 => "USB controller", 0x0c05 => "SMBus", 0x0805 => "SD Host controller", _ => return format!("Class {:04x}", c) }.to_string()
}

/// `/etc/sudoers` (um usuario por linha); root sempre pode.
fn sudo_ok(user: &str) -> bool { vfs::read("/etc/sudoers").map(|t| kcore::sudoers::allowed(t.as_bytes(), user)).unwrap_or(false) }

fn path_op(s: &Session, cmd: &str, arg: &str, what: &str) -> Option<String> {
    let p = vfs::norm(&s.cwd, arg);
    if !vfs::can_write(s.uid, &p) { tprintln!("{}: cannot {} '{}': Permission denied", cmd, what, arg); None } else { Some(p) }
}

fn run(s: &mut Session, cmd: &str, a: &[&str], o: &mut String) -> Flow {
    let flags: Vec<&str> = a.iter().copied().filter(|x| x.starts_with('-') && x.len() > 1).collect();
    let args: Vec<&str> = a.iter().copied().filter(|x| !(x.starts_with('-') && x.len() > 1)).collect();
    let has = |c: char| flags.iter().any(|f| f.contains(c));
    match cmd {
        "f3dbench" => crate::f3dbench::cmd(&args),
        "accel" => crate::accel::cmd(s.uid, &args),
        "ventoinha" => crate::power::run(s.uid, &args),
        "acpi" => crate::power::acpi_cmd(),
        "fpk" | "pkg" => crate::fpk::run(s.uid, &s.cwd, &args),
        "epe" => crate::epe::run(&s.cwd, &args),
        "lshw" => crate::hwprofile::lshw(args.first() == Some(&"-s")),
        "runlevel" => tprintln!("{}", crate::tty::runlevel()),
        "init" | "telinit" => match args.first().copied() {
            _ if s.uid != 0 => tprintln!("{}: precisa de root (use sudo)", cmd),
            Some("0") => { klog::shutdown("desligar"); arch::poweroff() }
            Some("6") => { klog::shutdown("reiniciar"); arch::reboot() }
            Some(n @ ("3" | "5")) => if !crate::tty::set_runlevel(n == "5") { tprintln!("{}: feche o desktop antes (ou sem framebuffer)", cmd) },
            _ => tprintln!("uso: {} 0|3|5|6", cmd),
        },
        "startx" => {
            if crate::dm::active() { tprintln!("startx: ja ha um desktop aberto (Ctrl+Alt+F7)") } else
            if !crate::fb::active() { tprintln!("startx: sem framebuffer (modo texto). Boote sem 'nofb' em uma placa com VBE 32 bpp.") }
            else {
                console::set_quiet(true);
                let r = crate::task::run_wait_as(if crate::uland::arquivo("rdesk").is_some() { "/bin/rdesk" } else { "/bin/startx" }, &[alloc::string::String::from("startx")], s.uid, s.home.clone());
                console::set_quiet(false); keyboard::drain(); crate::fb::redraw();
                match r { Ok(0) => {} Ok(st) => tprintln!("startx: terminou com status {}", st >> 8), Err(e) => tprintln!("startx: erro {}", e) }
            }
        }
        "usertest" => match crate::task::run_wait("/init-demo", &[]) { Ok(st) => wl!(o, "exit status {}", st), Err(e) => wl!(o, "usertest: error {}", e) },
        "wallpaper" | "view" => {
            if !crate::fb::active() { wl!(o, "{}: framebuffer indisponivel", cmd) }
            else if args.first().copied()==Some("clear") { crate::fb::clear_wallpaper(); wl!(o, "Wallpaper removido.") }
            else if let Some(path)=args.first() {
                let full=vfs::norm(&s.cwd,path);
                match vfs::read_bytes_limited(&full, crate::image::MAX_INPUT_BYTES).and_then(|b| crate::image::decode(&b)) {
                    Ok(img) => match crate::fb::set_wallpaper(img.width,img.height,&img.pixels) {
                        Ok(()) => wl!(o, "Imagem aplicada: {} ({}x{}; maximo 1280x720)", full,img.width,img.height),
                        Err(e) => wl!(o, "{}: {}",cmd,e),
                    },
                    Err(e) => wl!(o, "{}: {}: {}",cmd,full,e),
                }
            } else { wl!(o, "uso: wallpaper <arquivo> | wallpaper clear"); wl!(o, "view <arquivo> abre a imagem como fundo da tela.") }
        },
        "help" => { wl!(o, "Ferrix built-in commands:\n  {}", COMMANDS.join(" ")); wl!(o, "\nTab completes commands and paths, Up/Down browse history, Alt+F1..F6 switch terminals.") }
        "echo" => { w!(o, "{}{}", args.join(" "), if has('n') { "" } else { "\n" }) }
        "clear" => console::clear(),
        "pwd" => { wl!(o, "{}", s.cwd) }
        "cd" => {
            let p = vfs::norm(&s.cwd, args.first().copied().unwrap_or(&s.home.clone()));
            match vfs::kind(&p) { Some(vfs::Kind::Dir) => s.cwd = p, Some(_) => tprintln!("cd: {}: Not a directory", args[0]), None => tprintln!("cd: {}: No such file or directory", args.first().copied().unwrap_or("")) }
        }
        "ls" => {
            let targets = if args.is_empty() { alloc::vec!["."] } else { args.clone() };
            for (n, t) in targets.iter().enumerate() {
                let p = vfs::norm(&s.cwd, t);
                let mut ents = match vfs::kind(&p) { None => { tprintln!("ls: cannot access '{}': No such file or directory", t); continue } Some(vfs::Kind::Dir) => vfs::list(&p).unwrap_or_default(), Some(k) => alloc::vec![(t.to_string(), k)] };
                ents.sort_by(|x, y| x.0.cmp(&y.0));
                if targets.len() > 1 { wl!(o, "{}{}:", if n > 0 { "\n" } else { "" }, t) }
                for (name, k) in ents.iter().filter(|(n, _)| has('a') || !n.starts_with('.')) {
                    if has('l') {
                        let full = if vfs::kind(&p) == Some(vfs::Kind::Dir) { vfs::norm(&p, name) } else { p.clone() };
                        let size = if *k == vfs::Kind::File { vfs::read(&full).map_or(0, |x| x.len()) } else { 0 };
                        wl!(o, "{}rw-r--r-- {:<5} {:>6} {}{}", match k { vfs::Kind::Dir => 'd', vfs::Kind::Dev => 'c', _ => '-' }, if full.starts_with("/home/live") { "live" } else { "root" }, size, name, if *k == vfs::Kind::Dir { "/" } else { "" });
                    } else { w!(o, "{}{}  ", name, if *k == vfs::Kind::Dir { "/" } else { "" }) }
                }
                if !has('l') { wl!(o) }
            }
        }
        "cat" => {
            if args.is_empty() { tprintln!("cat: missing file operand") }
            for f in &args { match vfs::read(&vfs::norm(&s.cwd, f)) { Ok(t) => o.push_str(&t), Err(e) => tprintln!("cat: {}: {}", f, e) } }
        }
        "mkdir" => for f in &args { if let Some(p) = path_op(s, cmd, f, "create directory") { if let Err(e) = vfs::mkdir(&p) { tprintln!("mkdir: cannot create directory '{}': {}", f, e) } } },
        "touch" => for f in &args { if let Some(p) = path_op(s, cmd, f, "touch") { if vfs::kind(&p).is_none() { if let Err(e) = vfs::write(&p, "", false) { tprintln!("touch: cannot touch '{}': {}", f, e) } } } },
        "rm" => for f in &args { if let Some(p) = path_op(s, cmd, f, "remove") { if let Err(e) = vfs::rm(&p, has('r') || has('R')) { if !has('f') { tprintln!("rm: cannot remove '{}': {}", f, e) } } } },
        "cp" | "mv" => {
            if args.len() != 2 { tprintln!("{}: usage: {} SOURCE DEST", cmd, cmd) } else {
                let (src, mut dst) = (vfs::norm(&s.cwd, args[0]), vfs::norm(&s.cwd, args[1]));
                if vfs::kind(&dst) == Some(vfs::Kind::Dir) { dst = vfs::norm(&dst, src.rsplit('/').next().unwrap_or("x")) }
                match vfs::read_bytes(&src) {
                    Err(e) => tprintln!("{}: cannot stat '{}': {}", cmd, args[0], e),
                    Ok(d) => if !vfs::can_write(s.uid, &dst) || (cmd == "mv" && !vfs::can_write(s.uid, &src)) { tprintln!("{}: cannot create '{}': Permission denied", cmd, args[1]) }
                        else if let Err(e) = vfs::write_bytes(&dst, &d, false) { tprintln!("{}: {}", cmd, e) } else if cmd == "mv" { let _ = vfs::rm(&src, false); },
                }
            }
        }
        "uname" => {
            let v = crate::VERSION;
            if has('a') { wl!(o, "Ferrix ferrix {} #1 Live i686 Ferrix", v) } else if has('r') { wl!(o, "{}", v) } else if has('m') { wl!(o, "i686") } else if has('n') { wl!(o, "ferrix") } else { wl!(o, "Ferrix") }
        }
        "whoami" => { wl!(o, "{}", s.user) }
        "id" => { wl!(o, "uid={0}({1}) gid={0}({1}) groups={0}({1})", s.uid, s.user) }
        "ifconfig" => { w!(o, "{}", crate::net::info()) }
        "dhcp" => { w!(o, "{}", crate::net::cmd_dhcp()) }
        "ping" => { w!(o, "{}", crate::net::cmd_ping(args.first().copied().unwrap_or(""))) }
        "wifi" => { w!(o, "{}", crate::net::cmd_wifi(a)) }
        "nslookup" => { w!(o, "{}", crate::net::cmd_nslookup(args.first().copied().unwrap_or(""))) }
        "get" | "curl" => { w!(o, "{}", crate::net::cmd_get(args.first().copied().unwrap_or(""))) }
        "route" => { w!(o, "{}", crate::net::cmd_route()) }
        "browse" => { w!(o, "{}", crate::net::cmd_browse(args.first().copied().unwrap_or(""))) }
        "neofetch" => {
            let b = boot();
            let t = pit::ticks() / pit::HZ;
            let used_kib = b.ram_kib.saturating_sub((mem::heap_free() / 1024) as u32 + mem::free_frames() * 4); // RAM util - (heap livre + quadros livres)
            let cpu = vfs::cpu_brand();
            let cpu = if cpu.trim().is_empty() { vfs::cpu_vendor() } else { cpu.trim().to_string() };
            let (y, r) = ("\x1b[1;33m", "\x1b[0m");
            let user = format!("{}@ferrix", s.user);
            let sep = "-".repeat(user.len());
            let mut pal = String::new();
            for c in [90u8, 31, 32, 33, 34, 35, 36, 37] { pal.push_str(&format!("\x1b[{}m\u{2588}\u{2588}\u{2588}", c)) }
            pal.push_str(r);
            let info: Vec<String> = alloc::vec![
                format!("{}{}{}", y, user, r), sep,
                format!("{y}OS{r}: Ferrix {} i686", crate::VERSION, y = y, r = r),
                format!("{y}Kernel{r}: Ferrix {}", crate::VERSION, y = y, r = r),
                format!("{y}Uptime{r}: {} min {} s", t / 60, t % 60, y = y, r = r),
                format!("{y}Shell{r}: ferrix-sh", y = y, r = r),
                format!("{y}Terminal{r}: /dev/tty{}", s.tty + 1, y = y, r = r),
                format!("{y}CPU{r}: {}", cpu, y = y, r = r),
                format!("{y}Memory{r}: {} / {} ({}%)", fmt_kib(used_kib), fmt_kib(b.ram_kib), used_kib as u64 * 100 / (b.ram_kib as u64).max(1), y = y, r = r),
                String::new(), pal,
            ];
            for (i, l) in NEOFETCH_LOGO.iter().enumerate() {
                let mut ln = String::new();
                let mut cur = 0u8;
                for ch in l.chars() {
                    if ch != ' ' {
                        let k = if ch == '#' { 2 } else { 1 };
                        if k != cur { cur = k; ln.push_str(if k == 2 { "\x1b[1;33m" } else { "\x1b[22;33m" }) }
                    }
                    ln.push(ch);
                }
                ln.push_str("\x1b[0m");
                if let Some(x) = info.get(i) { for _ in l.chars().count()..42 { ln.push(' ') } ln.push_str("  "); ln.push_str(x) }
                wl!(o, "{}", ln);
            }
        }
        "hostname" => { wl!(o, "ferrix") }
        "tty" => { wl!(o, "/dev/tty{}", s.tty + 1) }
        "version" => { wl!(o, "Ferrix {} (i686, live)", crate::VERSION) }
        "date" => { wl!(o, "{}", rtc::now().fmt()) }
        "ntp" => {
            if s.uid != 0 { wl!(o, "ntp: ajustar o relogio exige root (use sudo ntp)") }
            else { match crate::net::ntp(args.first().copied().unwrap_or("")) { Ok(t) => { rtc::set(t); wl!(o, "relogio ajustado: {}", rtc::now().fmt()) } Err(e) => wl!(o, "{}", e) } }
        }
        "uptime" => { let t = pit::ticks() / pit::HZ; wl!(o, "up {} min {} s", t / 60, t % 60) }
        "ps" | "top" => {
            let rows = crate::task::snapshot();
            wl!(o, "{:<6} {:<6} {:<6} {:<5} {:<5} {:<6} {:<16} CWD", "TID", "TGID", "PPID", "UID", "GID", "STATE", "NAME");
            for t in rows {
                let state = match t.state { crate::task::State::Ready => "READY", crate::task::State::Running => "RUN", crate::task::State::Waiting => "SLEEP", crate::task::State::Zombie => "ZOMBIE" };
                wl!(o, "{:<6} {:<6} {:<6} {:<5} {:<5} {:<6} {:<16} {}", t.tid, t.tgid, t.ppid, t.uid, t.gid, state, t.name, t.cwd);
            }
        }
        "sleep" => { let n: u32 = args.first().and_then(|x| x.parse().ok()).unwrap_or(1); keyboard::sleep_ms(n.min(600) * 1000) }
        "free" => {
            let b = boot();
            wl!(o, "{:<8}{:>10}{:>10}{:>10}", "", "total", "used", "free");
            let hf = (mem::heap_free() / 1024) as u32;
            wl!(o, "{:<8}{:>10}{:>10}{:>10}", "Heap:", b.heap_kib, b.heap_kib.saturating_sub(hf), hf);
            wl!(o, "{:<8}{:>10}{:>10}{:>10}", "RAM:", b.ram_kib, "-", "-");
            wl!(o, "{:<8}{:>10}{:>10}{:>10}   (kB, free frames x 4 kB)", "Frames:", "-", "-", mem::free_frames() * 4);
        }
        "lscpu" => { w!(o, "{}", vfs::read("/proc/cpuinfo").unwrap_or_default()) }
        "lspci" => for d in pci::all() { wl!(o, "{:02x}:{:02x}.{} {}: {:04x}:{:04x}", d.bus, d.dev, d.func, class_name((d.class >> 8) as u16), d.vendor, d.device) },
        "lsmod" => {
            wl!(o, "{:<12}{:<7}{}", "Module", "Type", "Status");
            kmod::rows(|rows| for r in rows { wl!(o, "{:<12}{:<7}{}", r.name, r.kind, match r.st { kmod::St::Ok => "Live", kmod::St::Absent => "No hardware", kmod::St::Fail => "Error" }); })
        }
        "dmesg" => {
            let n: usize = args.first().and_then(|x| x.parse().ok()).unwrap_or(20);
            let txt = klog::text(); let lines: Vec<&str> = txt.lines().collect();
            let from = lines.len().saturating_sub(n);
            if from > 0 { wl!(o, "(last {} of {} lines; use 'dmesg N' for more)", n, lines.len()) }
            for l in &lines[from..] { wl!(o, "{}", l) }
        }
        "somteste" => {
            use core::sync::atomic::Ordering::Relaxed;
            crate::hal::FLUSH_TRACE.store(true, Relaxed);
            wl!(o, "somteste: log gravado a cada passo; se travar, reinicie e leia LOG.TXT");
            let mut h = crate::hal::KHal;
            match hda2133::audio::Audio::start(&mut h, hda2133::pcm::Format::CD) {
                Err(e) => { wl!(o, "som: falhou: {}", e) }
                Ok(mut a) => {
                    if let Err(e) = a.dump(&h) { wl!(o, "dump: {}", e) }
                    for (n, (eapd, g1)) in [(2u8, 0u8), (2, 1), (3, 0), (3, 1)].into_iter().enumerate() {
                        crate::kprintln!("fase {}: eapd 0x16={} gpio1={}", n + 1, eapd, g1);
                        if let Err(e) = a.set_eapd(&h, 0x16, eapd) { crate::kprintln!("eapd: {}", e) }
                        if let Err(e) = a.set_gpio(&h, 0x02, g1 << 1) { crate::kprintln!("gpio: {}", e) }
                        if let Err(e) = a.tone(&h, 440, 12000) { crate::kprintln!("tone: {}", e) }
                        let t0 = pit::ticks();
                        while pit::ticks().wrapping_sub(t0) < 150 { arch::hlt() }
                        if n == 0 { if let Err(e) = a.diag(&h) { crate::kprintln!("diag: {}", e) } }
                        klog::flush_quiet();
                    }
                    for (n, (nome, mask, dac4)) in [("0x16 pelo DAC 0x04 (0x0f->1)", 8u8, true), ("todos os pinos de saida", 0xFF, false), ("SO FONE 0x11 (plugue um fone)", 1, false)].into_iter().enumerate() {
                        crate::kprintln!("fase {}: {}", 5 + n, nome);
                        if let Err(e) = a.abre_tudo(&h, mask) { crate::kprintln!("abre_tudo: {}", e) }
                        let _ = a.set_sel(&h, 0x0F, dac4 as u8);
                        let _ = a.set_gpio(&h, 0x02, 0x02);
                        if let Err(e) = a.tone(&h, 440, 12000) { crate::kprintln!("tone: {}", e) }
                        let t0 = pit::ticks();
                        while pit::ticks().wrapping_sub(t0) < 150 { arch::hlt() }
                        klog::flush_quiet();
                    }
                    if let Err(e) = a.diag(&h) { wl!(o, "diag: {}", e) }
                    let _ = a.stop(&h);
                    wl!(o, "somteste: fim (ouviu o tom de 440 Hz?)");
                }
            }
            crate::hal::FLUSH_TRACE.store(false, Relaxed);
            klog::flush_quiet();
        }
        "history" => for (i, h) in s.hist.iter().enumerate() { wl!(o, "{:>4}  {}", i + 1, h) },
        "loadkeys" => match args.first().copied() {
            Some("us") => { keyboard::set_layout(true); wl!(o, "Keyboard layout: us") }
            Some("br") | Some("br-abnt2") | Some("abnt2") => { keyboard::set_layout(false); wl!(o, "Keyboard layout: br-abnt2") }
            _ => tprintln!("usage: loadkeys us|br"),
        },
        "log" => match klog::flush() { Ok(n) => { wl!(o, "log: {} bytes written to the USB stick", n) } Err(e) => { wl!(o, "log: {}", e) } },
        "diag" => { let st = boot().st; diag::screen(st); diag::menu(st); console::clear() }
        "reboot" => { tprintln!("Rebooting..."); klog::shutdown("reiniciar"); arch::reboot() }
        "poweroff" | "halt" | "shutdown" => { tprintln!("Powering off..."); klog::shutdown("desligar"); arch::poweroff() }
        "exit" | "logout" => return Flow::Logout,
        _ => {
            // Executa ELF pelo VFS, permitindo portar utilitarios sem criar
            // um novo builtin para cada programa. A busca segue um PATH fixo
            // correspondente ao PATH exportado no ambiente inicial.
            let mut candidates = Vec::new();
            if cmd.contains('/') {
                candidates.push(vfs::norm(&s.cwd, cmd));
            } else {
                for dir in ["/bin", "/usr/bin", "/sbin", "/usr/sbin", "/home/live"] {
                    candidates.push(format!("{}/{}", dir, cmd));
                }
            }
            if let Some(path) = candidates.into_iter().find(|p| vfs::kind(p) == Some(vfs::Kind::File)) {
                let mut argv = Vec::with_capacity(args.len() + 1);
                argv.push(cmd.to_string());
                argv.extend(a.iter().map(|x| (*x).to_string()));
                match crate::task::run_wait_as(&path, &argv, s.uid, s.cwd.clone()) {
                    Ok(status) if status == 0 => {},
                    Ok(status) => wl!(o, "{}: exited with status {}", cmd, status >> 8),
                    Err(err) => wl!(o, "{}: execution failed ({})", cmd, err),
                }
            } else {
                wl!(o, "{}: command not found", cmd);
            }
        },
    }
    Flow::Continue
}
