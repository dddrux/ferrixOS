//! Perfil por fase (menu x jogo): `cargo run --release -p j2me --example menus -- JOGO.jar [quadros]`
//! Env: KEYS=quadro:codigo,... TOQUES=quadro:x:y,... DUMP=q1,q2 (grava /tmp/mN.ppm). Imprime por janela de 50 quadros: instrucoes/q, VM ms/q, paint ms/q.
use j2me::midlet::Midlet;
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let jar = std::fs::read(&a[1]).unwrap();
    let n: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1200);
    let mut m = Midlet::abrir(jar, None, 0).unwrap();
    let (tw, th) = (240, 320); m.tamanho_tela(tw, th); m.iniciar().unwrap();
    let teclas: Vec<(usize, i32)> = std::env::var("KEYS").unwrap_or_default().split(',').filter_map(|x| { let (a, b) = x.split_once(':')?; Some((a.parse().ok()?, b.parse().ok()?)) }).collect();
    let toques: Vec<(usize, i32, i32)> = std::env::var("TOQUES").unwrap_or_default().split(',').filter_map(|x| { let v: Vec<&str> = x.split(':').collect(); if v.len() < 3 { return None } Some((v[0].parse().ok()?, v[1].parse().ok()?, v[2].parse().ok()?)) }).collect();
    let arr: Vec<i32> = std::env::var("ARR").unwrap_or_default().split(':').filter_map(|x| x.parse().ok()).collect();
    let dump: Vec<usize> = std::env::var("DUMP").unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).collect();
    let (mut ti, mut tp, mut tq, mut pass) = (0usize, 0f64, 0f64, 0usize); let mut pico = 0f64;
    for i in 0..n {
        for &(q, c) in &teclas { if q == i { let _ = m.tecla_pressionada(c); } if q + 3 == i { let _ = m.tecla_solta(c); } }
        if arr.len() == 5 { let q = arr[0] as usize; if i == q { let _ = m.ponteiro_pressionado(arr[1], arr[2]); } if i > q && i <= q + 10 { let k = (i - q) as i32; let _ = m.ponteiro_arrastado(arr[1] + (arr[3] - arr[1]) * k / 10, arr[2] + (arr[4] - arr[2]) * k / 10); } if i == q + 11 { let _ = m.ponteiro_solto(arr[3], arr[4]); } }
        for &(q, x, y) in &toques { if q == i { let _ = m.ponteiro_pressionado(x, y); } if q + 3 == i { let _ = m.ponteiro_solto(x, y); } }
        if i == std::env::var("TR").ok().and_then(|s| s.parse().ok()).unwrap_or(0usize) { m.vm.tracar = true; m.vm.contagem.clear() }
        if i == usize::MAX { m.vm.tracar = true; m.vm.contagem.clear() }
        let t0 = Instant::now(); let t = Instant::now(); let k = m.passo(16, 400_000).unwrap(); tp += t.elapsed().as_secs_f64(); ti += k;
        let t = Instant::now(); if m.quadro().unwrap() { pass += 1 } tq += t.elapsed().as_secs_f64(); pico = pico.max(t0.elapsed().as_secs_f64());
        if dump.contains(&i) { let (px, w, h) = m.tela(); let mut o = format!("P6\n{} {}\n255\n", w, h).into_bytes(); for &c in px.iter() { o.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]) } std::fs::write(format!("/tmp/m{}.ppm", i), o).unwrap(); }
        if i % 50 == 49 { println!("q{:5}: instr/q={:8} VM={:.3} ms/q paint={:.3} ms/q pintados={} pico={:.1}ms bytes={}", i + 1, ti / 50, tp * 20.0, tq * 20.0, pass, pico * 1000.0, m.vm.bytes); pico = 0.0; ti = 0; tp = 0.0; tq = 0.0; pass = 0 }
    }
    println!("TOTAL_I={}", m.vm.contagem.iter().filter(|x| x.0.starts_with("I ")).map(|x| *x.1 as u64).sum::<u64>());
    let mut v: Vec<_> = m.vm.contagem.iter().collect(); v.sort_by_key(|x| std::cmp::Reverse(*x.1)); for (k, c) in v.iter().take(60) { println!("{:8} {}", c, k) }
}
