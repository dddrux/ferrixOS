#![no_std]
#![no_main]

use core::fmt::{self, Write};
use font8x8::{UnicodeFonts, BASIC_FONTS};
use kcore::{
    bootinfo::{BootInfo, Video},
    e820::E820Entry,
};
use uefi::{
    boot,
    mem::memory_map::MemoryMap,
    prelude::*,
    proto::console::gop::{GraphicsOutput, PixelFormat},
    system,
    table::cfg::ConfigTableEntry,
};
mod platform;
#[path = "../../kernel/src/arch/ports.rs"]
mod ports;
use ports::{inb, outb};

fn video() -> Option<Video> {
    let h = boot::get_handle_for_protocol::<GraphicsOutput>().ok()?;
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(h).ok()?;
    let mode = gop.current_mode_info();
    let rgb = match mode.pixel_format() {
        PixelFormat::Rgb => true,
        PixelFormat::Bgr => false,
        _ => return None,
    };
    let (width, height) = mode.resolution();
    let mut fb = gop.frame_buffer();
    let v = Video {
        base: fb.as_mut_ptr() as u64,
        width,
        height,
        stride: mode.stride(),
        rgb,
    };
    v.fits(fb.size()).then_some(v)
}

fn guide(ram: &mut ferrix_uefi::Ram) -> Option<()> {
    use uefi::proto::media::file::{File, FileAttribute, FileMode};
    let mut fs = boot::get_image_file_system(boot::image_handle()).ok()?;
    let mut root = fs.open_volume().ok()?;
    let mut file = root
        .open(
            uefi::cstr16!("FERRIX.TXT"),
            FileMode::Read,
            FileAttribute::empty(),
        )
        .ok()?
        .into_regular_file()?;
    let mut data = [0; 513];
    let mut n = 0;
    while n < data.len() {
        let count = file.read(&mut data[n..]).ok()?;
        if count == 0 {
            break;
        }
        n += count;
    }
    ram.import(&data[..n]).ok()
}

// Exclusivo do X64. O programa e parte da imagem EFI, nunca lido de
// armazenamento externo. A memoria LOADER_CODE fica fora do mapa livre.
#[cfg(target_arch = "x86_64")]
fn load_probe() -> Option<usize> {
    let obj = include_bytes!(concat!(env!("OUT_DIR"), "/probe.elf"));
    let (text, offset) = kcore::elf64::Image::parse(obj).ok()?.flat_rx().ok()?;
    let code = boot::allocate_pages(
        boot::AllocateType::AnyPages,
        boot::MemoryType::LOADER_CODE,
        1,
    )
    .ok()?;
    unsafe {
        core::ptr::copy_nonoverlapping(text.as_ptr(), code.as_ptr(), text.len());
        Some(code.as_ptr().add(offset) as usize)
    }
}
#[entry]
fn main() -> Status {
    if uefi::helpers::init().is_err() {
        return Status::ABORTED;
    }
    let mut info = BootInfo::new(0xff);
    info.video = video();
    if info.video.is_none() {
        return Status::UNSUPPORTED;
    }
    info.rsdp = system::with_config_table(|tables| {
        [ConfigTableEntry::ACPI2_GUID, ConfigTableEntry::ACPI_GUID]
            .iter()
            .find_map(|guid| {
                tables
                    .iter()
                    .find(|t| t.guid == *guid)
                    .map(|t| t.address as u64)
            })
    });
    let mut ram = ferrix_uefi::Ram::default();
    let _ = guide(&mut ram);
    let mut stamp = heapless::String::<32>::new();
    if let Ok(t) = uefi::runtime::get_time() {
        let _ = write!(
            stamp,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            t.year(),
            t.month(),
            t.day(),
            t.hour(),
            t.minute(),
            t.second()
        );
    }
    // Todos os protocolos foram fechados. Depois desta chamada não há alocação,
    // retorno ao firmware ou acesso ao console UEFI.
    #[cfg(target_arch = "x86_64")]
    let probe = load_probe();
    #[cfg(not(target_arch = "x86_64"))]
    let probe = None;
    let map = unsafe { boot::exit_boot_services(None) };
    unsafe { core::arch::asm!("cli", options(nostack)) };
    let mut free = 0u64;
    for d in map.entries() {
        if d.ty != boot::MemoryType::CONVENTIONAL {
            continue;
        }
        let len = d.page_count.saturating_mul(4096);
        free = free.saturating_add(len);
        info.adiciona(E820Entry {
            base: d.phys_start,
            len,
            kind: 1,
            acpi: 0,
        });
    }
    shell(&info, free, &stamp, &mut ram, probe)
}

struct Console {
    v: Video,
    x: usize,
    y: usize,
    dirty: usize,
}
impl Console {
    fn clear(&mut self) {
        for i in 0..self.v.stride * self.dirty {
            unsafe { (self.v.base as *mut u32).add(i).write_volatile(0x111111) }
        }
        self.dirty = 0;
        self.x = 0;
        self.y = 0;
    }
    fn put(&mut self, b: u8) {
        unsafe {
            for _ in 0..4096 {
                if inb(0x3fd) & 32 != 0 {
                    outb(0x3f8, b);
                    break;
                }
            }
        }
        if b == 10 || self.x + 8 > self.v.width {
            self.y += 16;
            self.x = 0;
            if self.y + 16 > self.v.height {
                self.clear()
            }
            if b == 10 {
                return;
            }
        }
        if b == 8 {
            self.x = self.x.saturating_sub(8)
        }
        self.dirty = self.dirty.max(self.y + 16);
        let glyph = BASIC_FONTS.get(b as char).unwrap_or([0; 8]);
        for y in 0..16 {
            for x in 0..8 {
                let color = if glyph[y / 2] & (1 << x) != 0 {
                    0xeeeeee
                } else {
                    0x111111
                };
                let offset = (self.y + y) * self.v.stride + self.x + x;
                unsafe { (self.v.base as *mut u32).add(offset).write_volatile(color) }
            }
        }
        if b != 8 {
            self.x += 8
        }
    }
}
impl Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for b in s.bytes() {
            self.put(b)
        }
        Ok(())
    }
}

fn key(shift: &mut u8) -> u8 {
    const ROWS: &[u8] =
        b"\0\x1b1234567890-=\x08\tqwertyuiop[]\r\0asdfghjkl;'\x60\0\\zxcvbnm,./\0*\0 ";
    loop {
        unsafe {
            let lsr = inb(0x3fd);
            if lsr != 255 && lsr & 1 != 0 {
                return inb(0x3f8);
            }
            if inb(0x64) & 0x21 == 1 {
                let scan = inb(0x60);
                match scan {
                    42 => *shift |= 1,
                    54 => *shift |= 2,
                    170 => *shift &= !1,
                    182 => *shift &= !2,
                    _ => {
                        if let Some(&b) = ROWS.get(scan as usize) {
                            if *shift == 0 {
                                return b;
                            }
                            let plain = b"1234567890-=[];',./";
                            let upper = b"!@#$%^&*()_+{}:\"<>?";
                            return plain
                                .iter()
                                .position(|&v| v == b)
                                .map_or(b.to_ascii_uppercase(), |i| upper[i]);
                        }
                    }
                }
            }
            core::hint::spin_loop();
        }
    }
}

fn shell(
    info: &BootInfo,
    free: u64,
    stamp: &str,
    ram: &mut ferrix_uefi::Ram,
    _probe: Option<usize>,
) -> ! {
    unsafe {
        for (p, v) in [(1, 0), (3, 128), (0, 1), (1, 0), (3, 3), (2, 7), (4, 3)] {
            outb(0x3f8 + p, v)
        }
    }
    let mut c = Console {
        v: info.video.unwrap(),
        x: 0,
        y: 0,
        dirty: info.video.unwrap().height,
    };
    c.clear();
    let mut shift = 0;
    let _ = writeln!(
        c,
        "FerrixOS UEFI {} bits - kernel experimental (help)",
        usize::BITS
    );
    loop {
        let _ = write!(c, "ferrix> ");
        let mut buf = [0u8; 96];
        let mut overflow = false;
        let mut n = 0;
        loop {
            match key(&mut shift) {
                10 | 13 => break,
                8 | 127 if n > 0 => {
                    n -= 1;
                    c.put(8)
                }
                b @ 32..=126 if n < buf.len() => {
                    buf[n] = b;
                    n += 1;
                    c.put(b)
                }
                32..=126 => overflow = true,
                21 => {
                    while n > 0 {
                        n -= 1;
                        c.put(8)
                    }
                    overflow = false
                }
                _ => {}
            }
        }
        c.put(10);
        if overflow {
            let _ = writeln!(c, "linha excede 96 bytes");
            continue;
        }
        match &buf[..n] {
            b"uname" => {
                let _ = writeln!(c, "FerrixOS UEFI x86-{}", usize::BITS);
            }
            b"lscpu" => platform::cpu(&mut c),
            b"lspci" | b"lsusb" | b"lsblk" | b"lsnet" => {
                platform::devices(&mut c, core::str::from_utf8(&buf[..n]).unwrap_or(""))
            }
            b"bootdate" => {
                let _ = writeln!(
                    c,
                    "RTC no boot: {}",
                    if stamp.is_empty() {
                        "indisponivel"
                    } else {
                        stamp
                    }
                );
            }
            b"mmap" => {
                for e in info.mapa() {
                    let _ = writeln!(c, "base {:#x} tamanho {:#x}", e.base, e.len);
                }
            }
            b"fbinfo" => {
                let v = c.v;
                let _ = writeln!(
                    c,
                    "GOP {}x{} stride={} RGB={} base={:#x}",
                    v.width, v.height, v.stride, v.rgb, v.base
                );
            }
            b"acpi" => {
                let _ = writeln!(c, "ACPI RSDP: {:?}", info.rsdp);
            }
            b"features" => {
                let p = if usize::BITS == 32 {
                    kcore::plataforma::Plataforma::UefiIa32
                } else {
                    kcore::plataforma::Plataforma::UefiX86_64
                };
                for f in kcore::plataforma::faltando(p) {
                    let _ = writeln!(c, "pendente: {f:?}");
                }
            }
            b"elf64" => {
                #[cfg(target_arch = "x86_64")]
                if let Some(entry) = _probe {
                    // SAFETY: entrada System V do probe.rs confiavel, copiada antes do ExitBootServices.
                    let run: extern "sysv64" fn(u64) -> u64 =
                        unsafe { core::mem::transmute(entry) };
                    let _ = writeln!(c, "ELF64 Rust: {} primos ate 1000", run(1000));
                } else {
                    let _ = writeln!(c, "falha ao carregar ELF64");
                }
                #[cfg(not(target_arch = "x86_64"))]
                let _ = writeln!(c, "ELF64 requer UEFI X64");
            }
            b"help" => {
                let _=writeln!(c,"cat guia (se FERRIX.TXT estiver presente)\nUEFI: elf64 uname lscpu lspci lsusb lsblk lsnet bootdate mmap fbinfo acpi features\nmem lshw clear halt | RAM temporaria: pwd cd mkdir rmdir ls find df du touch\nwrite append cp mv rm stat cat wc head tail grep cut tr nl tac rev uniq sort\nfold hexdump cmp paste diff echo basename dirname seq expr set unset env history");
            }
            b"clear" => c.clear(),
            b"mem" => {
                let _ = writeln!(
                    c,
                    "RAM livre: {} MiB, {} regioes registradas",
                    free >> 20,
                    info.mapa().len()
                );
            }
            b"lshw" => {
                let v = c.v;
                let _ = writeln!(
                    c,
                    "x86 {} bits | GOP {}x{} | RSDP {:?} | PS/2 + COM1",
                    usize::BITS,
                    v.width,
                    v.height,
                    info.rsdp
                );
            }
            b"halt" => loop {
                unsafe { core::arch::asm!("hlt") }
            },
            _ => {
                if let Ok(line) = core::str::from_utf8(&buf[..n]) {
                    if let Err(err) = ram.run(line, &mut c) {
                        let _ = writeln!(c, "erro: {err}");
                    }
                }
            }
        }
    }
}
