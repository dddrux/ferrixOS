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
    // Todos os protocolos foram fechados. Depois desta chamada não há alocação,
    // retorno ao firmware ou acesso ao console UEFI.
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
    shell(&info, free)
}

struct Console {
    v: Video,
    x: usize,
    y: usize,
}
impl Console {
    fn clear(&mut self) {
        for i in 0..self.v.stride * self.v.height {
            unsafe { (self.v.base as *mut u32).add(i).write_volatile(0x111111) }
        }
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

fn key() -> u8 {
    const ROWS: &[u8] =
        b"\0\x1b1234567890-=\x08\tqwertyuiop[]\r\0asdfghjkl;'\x60\0\\zxcvbnm,./\0*\0 ";
    loop {
        unsafe {
            let lsr = inb(0x3fd);
            if lsr != 255 && lsr & 1 != 0 {
                return inb(0x3f8);
            }
            if inb(0x64) & 0x21 == 1 {
                if let Some(&b) = ROWS.get(inb(0x60) as usize) {
                    return b;
                }
            }
            core::hint::spin_loop();
        }
    }
}

fn shell(info: &BootInfo, free: u64) -> ! {
    unsafe {
        for (p, v) in [(1, 0), (3, 128), (0, 1), (1, 0), (3, 3), (2, 7), (4, 3)] {
            outb(0x3f8 + p, v)
        }
    }
    let mut c = Console {
        v: info.video.unwrap(),
        x: 0,
        y: 0,
    };
    c.clear();
    let _ = writeln!(
        c,
        "FerrixOS UEFI {} bits - kernel experimental (help)",
        usize::BITS
    );
    loop {
        let _ = write!(c, "ferrix> ");
        let mut buf = [0u8; 32];
        let mut n = 0;
        loop {
            match key() {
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
                _ => {}
            }
        }
        c.put(10);
        match &buf[..n] {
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
                let _ = writeln!(c, "help  mem  lshw  clear  halt");
            }
        }
    }
}
