//! /dev/dsp: PCM s16le estereo 48 kHz no HDA. Um dono por vez; `write` nao bloqueia.
use crate::{hal::KHal, sync::Kcell};
use hda2133::{audio::Audio, pcm::Format};
struct Som { a: Option<Audio>, aberto: bool, n: u32 }
unsafe impl Send for Som {} // CPU unica
static SOM: Kcell<Som> = Kcell::new(Som { a: None, aberto: false, n: 0 });
pub const RATE: u32 = 48_000;
/// 0 ou errno negativo. O controlador e iniciado so na primeira abertura.
pub fn open() -> i32 {
    let s = SOM.get();
    if s.aberto { return -16 }
    if s.a.is_none() {
        match Audio::start(&mut KHal, Format { rate: RATE, bits: 16, channels: 2 }) {
            Ok(a) => s.a = Some(a),
            Err(e) => { crate::kprintln!("som: {}", e); return -19 }
        }
    }
    s.aberto = true; 0
}
pub fn write(d: &[u8]) -> i32 {
    let s = SOM.get();
    let Some(a) = s.a.as_mut() else { return -19 };
    s.n = s.n.wrapping_add(1);
    if s.n % 64 == 1 { let _ = a.poll_jack(&KHal); } // troca alto-falante/fone
    match a.write_pcm(&KHal, d) { Ok(n) => n as i32, Err(_) => -5 }
}
pub fn close() {
    let s = SOM.get();
    if let Some(a) = s.a.as_mut() { let _ = a.pausa(&KHal); }
    s.aberto = false;
}
