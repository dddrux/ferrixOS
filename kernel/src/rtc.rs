//! Relogio de tempo real (CMOS): data e hora do hardware, em UTC (sem fuso).
use crate::arch::{inb, outb};
fn rd(r: u8) -> u8 { let was = crate::arch::irq_save(); let v = unsafe { outb(0x70, r); inb(0x71) }; crate::arch::irq_restore(was); v }   // sem IRQs: o IRQ8 do timer fino (pit.rs) tambem usa 0x70/0x71
pub struct Time { pub y: u32, pub mo: u8, pub d: u8, pub h: u8, pub mi: u8, pub s: u8 }
fn wr(r: u8, v: u8) { let was = crate::arch::irq_save(); unsafe { outb(0x70, r); outb(0x71, v) }; crate::arch::irq_restore(was); }
/// Grava data e hora (UTC) no CMOS, no formato que o chip ja usa (BCD/binario, 12/24 h).
pub fn set(epoch: u32) {
    let (y, mo, d, h, mi, s) = kcore::clock::civil(epoch);
    let b = rd(0x0B);
    let f = |v: u8| if b & 4 == 0 { v / 10 * 16 + v % 10 } else { v };
    let hour = if b & 2 == 0 { f((h + 11) % 12 + 1) | if h >= 12 { 0x80 } else { 0 } } else { f(h) };
    wr(0x0B, b | 0x80);                                   // SET: para a atualizacao enquanto grava
    for (r, v) in [(0x00, f(s)), (0x02, f(mi)), (0x04, hour), (0x07, f(d)), (0x08, f(mo)), (0x09, f((y % 100) as u8)), (0x32, f((y / 100) as u8))] { wr(r, v) }
    wr(0x0B, b);
}
pub fn now() -> Time {
    for _ in 0..100_000 { if rd(0x0A) & 0x80 == 0 { break } }
    let b = rd(0x0B);
    let f = |v: u8| if b & 4 == 0 { (v & 0x0F) + (v >> 4) * 10 } else { v };
    let mut h = rd(0x04); let pm = h & 0x80 != 0; h = f(h & 0x7F);
    if b & 2 == 0 && pm { h = (h + 12) % 24 }
    let c = f(rd(0x32)) as u32; let y = f(rd(0x09)) as u32;
    Time { y: if (19..=21).contains(&c) { c * 100 + y } else { 2000 + y }, mo: f(rd(0x08)), d: f(rd(0x07)), h, mi: f(rd(0x02)), s: f(rd(0x00)) }
}
impl Time {
    /// Segundos desde 1970-01-01 (UTC).
    pub fn epoch(&self) -> u32 {
        let (y, m, d) = (self.y as i64 - (self.mo <= 2) as i64, self.mo as i64, self.d as i64);
        let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400)); let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
        (days * 86400 + self.h as i64 * 3600 + self.mi as i64 * 60 + self.s as i64) as u32
    }
    pub fn weekday(&self) -> usize { // Sakamoto: 0 = domingo
        let t = [0u32, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4]; let m = (self.mo.clamp(1, 12) - 1) as usize;
        let y = if self.mo < 3 { self.y - 1 } else { self.y };
        ((y + y / 4 - y / 100 + y / 400 + t[m] + self.d as u32) % 7) as usize
    }
    pub fn fmt(&self) -> alloc::string::String {
        const D: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        alloc::format!("{} {} {:2} {:02}:{:02}:{:02} UTC {}", D[self.weekday()], M[(self.mo.clamp(1, 12) - 1) as usize], self.d, self.h, self.mi, self.s, self.y)
    }
}
pub fn epoch(t: &Time) -> u32 { t.epoch() }
