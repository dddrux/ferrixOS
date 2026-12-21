//! Perfil no PC: `cargo run --release -p j2me --example perf -- JOGO.jar [quadros]` mede ms/quadro em VM (passo) x render (quadro).
use j2me::midlet::Midlet;
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let jar = std::fs::read(&a[1]).unwrap();
    let n: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(600);
    if std::env::var("SIMD").is_ok() { j2me::simd::ativar(true) }
    let mut m = Midlet::abrir(jar, None, 0).unwrap(); let (tw, th): (i32, i32) = std::env::var("SIZE").ok().and_then(|s| { let (a, b) = s.split_once('x')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((240, 320)); m.tamanho_tela(tw, th); m.iniciar().unwrap();
    let mut hs = 0xcbf29ce484222325u64; let (mut tp, mut tq) = (0f64, 0f64); let mut pint = 0;
    for i in 0..n {
        if i % 20 == 5 { let _ = m.tecla_pressionada(-5); } if i % 20 == 8 { let _ = m.tecla_solta(-5); }
        if i % 20 == 12 { let _ = m.tecla_pressionada(-4); } if i > 150 && i % 20 == 18 { let _ = m.tecla_solta(-4); }
        let t = Instant::now(); m.passo(16, 400_000).unwrap(); tp += t.elapsed().as_secs_f64();
        let t = Instant::now(); if m.quadro().unwrap() { pint += 1 } { let (px, _, _) = m.tela(); for &c in px.iter() { hs = (hs ^ c as u64).wrapping_mul(0x100000001b3) } } tq += t.elapsed().as_secs_f64();
    }
    println!("hash={:x}", hs); println!("quadros={} pintados={} passo(VM)={:.3} ms/q  quadro(paint)={:.3} ms/q", n, pint, tp * 1000.0 / n as f64, tq * 1000.0 / n as f64);
}
