//! /dev/dsp: PCM s16le estereo 48 kHz no HDA. Um dono por vez; `write` nao bloqueia.
use crate::{hal::KHal, sync::Kcell};
use hda2133::{audio::Audio, pcm::Format};
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
/// Volume mestre (0..=100) e mudo, por software: escala as amostras em `write` (curva quadratica). Controle: /proc/volume.
static VOL: AtomicU8 = AtomicU8::new(60); static MUDO: AtomicBool = AtomicBool::new(false);
fn ganho() -> i32 { if MUDO.load(Relaxed) { 0 } else { let v = VOL.load(Relaxed) as i32; v * v * 256 / 10000 } }
pub fn text() -> alloc::string::String { alloc::format!("vol {}\nmute {}\n", VOL.load(Relaxed), MUDO.load(Relaxed) as u8) }
/// Pedidos escritos em /proc/volume: set N, up, down, mute, unmute, toggle (uma linha cada).
pub fn command(t: &str) {
    for l in t.lines() {
        let mut p = l.split_whitespace(); let v = VOL.load(Relaxed);
        match p.next() {
            Some("set") => if let Some(n) = p.next().and_then(|x| x.parse::<u32>().ok()) { VOL.store(n.min(100) as u8, Relaxed); MUDO.store(false, Relaxed) },
            Some("up") => VOL.store((v + 10).min(100), Relaxed), Some("down") => VOL.store(v.saturating_sub(10), Relaxed),
            Some("mute") => MUDO.store(true, Relaxed), Some("unmute") => MUDO.store(false, Relaxed), Some("toggle") => MUDO.store(!MUDO.load(Relaxed), Relaxed),
            _ => {}
        }
    }
}
struct Som { a: Option<Audio>, aberto: bool, n: u32, ok: u32, pico: u16 }
unsafe impl Send for Som {} // CPU unica
static SOM: Kcell<Som> = Kcell::new(Som { a: None, aberto: false, n: 0, ok: 0, pico: 0 });
pub const RATE: u32 = 48_000;
const FADE: u32 = RATE * 4; // bytes de 1 s: o som entra em rampa a cada abertura
/// 0 ou errno negativo. O controlador e iniciado so na primeira abertura.
/// Ocupado em open/write/close: o tick (IRQ) nao pode mexer no anel no meio deles.
static BUSY: AtomicBool = AtomicBool::new(false);
pub fn tick() {
    if BUSY.load(Relaxed) { return }
    let s = SOM.get();
    if s.aberto { if let Some(a) = s.a.as_mut() { a.service(&KHal) } }
}
struct Guard; impl Guard { fn new() -> Guard { BUSY.store(true, Relaxed); Guard } } impl Drop for Guard { fn drop(&mut self) { BUSY.store(false, Relaxed) } }
pub fn open() -> i32 {
    let _g = Guard::new();
    let s = SOM.get();
    if s.aberto { return -16 }
    if s.a.is_none() {
        match Audio::start(&mut KHal, Format { rate: RATE, bits: 16, channels: 2 }) {
            Ok(a) => s.a = Some(a),
            Err(e) => { crate::kprintln!("som: {}", e); return -19 }
        }
    }
    s.n = 0; s.ok = 0; s.pico = 0; s.aberto = true; 0
}
pub fn write(d: &[u8]) -> i32 {
    let _g = Guard::new();
    let s = SOM.get();
    let Some(a) = s.a.as_mut() else { return -19 };
    s.n = s.n.wrapping_add(1);
    if s.n % 64 == 1 { let _ = a.poll_jack(&KHal); } // troca alto-falante/fone
    let (g, mut buf, mut r) = (ganho(), [0u8; 2048], 0i32);
    for c in d.chunks(2048) {
        let n = c.len() & !1;
        for (i, q) in c[..n].chunks_exact(2).enumerate() { let v = i16::from_le_bytes([q[0], q[1]]); s.pico = s.pico.max(v.unsigned_abs()); let f = s.ok.saturating_add(r as u32 + i as u32 * 2); let mut o = (v as i32 * g) >> 8; if f < FADE { o = o * (f >> 10) as i32 / (FADE >> 10) as i32 } /* sem divisao de 64 bits por amostra */ buf[i * 2..i * 2 + 2].copy_from_slice(&(o as i16).to_le_bytes()) }
        match a.write_pcm(&KHal, &buf[..n]) { Ok(k) => { r += k as i32; if k < n { break } } Err(_) => return -5 }
    }
    s.ok = s.ok.saturating_add(r.max(0) as u32);
    // diagnostico no log (~2 s e ~10 s): lpib parado = DMA nao anda; pico 0 = o jogo so mandou silencio
    if s.n == 120 || s.n == 600 { crate::kprintln!("som: lpib {} aceitos {} pico {}", a.stream.position(&a.ctl).unwrap_or(0), s.ok, s.pico); }
    r
}
pub fn close() {
    let _g = Guard::new();
    let s = SOM.get();
    if let Some(a) = s.a.as_mut() { let _ = a.pausa(&KHal); }
    s.aberto = false;
}
