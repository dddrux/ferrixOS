//! Diagnóstico no PC: `cargo run -p j2me --example rodar -- JOGO.jar [quadros]` roda o MIDlet sem tela e imprime o 1º erro.
//! Env: KEYS=quadro:codigo,... (teclas MIDP), DUMP=q1,q2 (grava /tmp/qN.ppm).
use j2me::midlet::Midlet;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let jar = std::fs::read(&a[1]).unwrap();
    let n: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(300);
    let mut m = match Midlet::abrir(jar, None, 0) { Ok(m) => m, Err(e) => { println!("abrir: {:?}", e); return } };
    let (tw, th): (i32, i32) = std::env::var("SIZE").ok().and_then(|s| { let (a, b) = s.split_once('x')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((240, 320)); m.tamanho_tela(tw, th);
    println!("abrir ok: {}", m.nome);
    if let Err(e) = m.iniciar() { println!("startApp: {:?}\n  rastro: {:#?}\n  capturadas: {:#?}", e, m.vm.rastro, m.vm.capturadas); return }
    println!("startApp ok");
    let teclas: Vec<(usize, i32)> = std::env::var("KEYS").unwrap_or_default().split(',').filter_map(|x| { let (a, b) = x.split_once(':')?; Some((a.parse().ok()?, b.parse().ok()?)) }).collect();
    let clr: usize = std::env::var("CLR").ok().and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    for i in 0..n {
        if i == clr { m.vm.saida.clear(); m.vm.tracar = true }
        if i == clr.saturating_add(std::env::var("WIN").ok().and_then(|s| s.parse().ok()).unwrap_or(2)) { for (k, v) in &m.vm.contagem { println!("{} {}", v, k) } return }
        for &(q, c) in &teclas {
            if q == i { if let Err(e) = m.tecla_pressionada(c) { println!("tecla: {:?}", e) } }
            if q + 3 == i { if let Err(e) = m.tecla_solta(c) { println!("tecla solta: {:?}", e) } }
        }
        if let Err(e) = m.passo(std::env::var("MS").ok().and_then(|s| s.parse().ok()).unwrap_or(16), 400_000) { println!("quadro {} passo: {:?}\n  rastro: {:#?}\n  capturadas: {:#?}\n  ausente: {}", i, e, m.vm.rastro, m.vm.capturadas, m.vm.ausente); return }
        if let Ok(d) = std::env::var("DUMP") { if d.split(',').any(|x| x.parse::<usize>() == Ok(i)) { let (px, w, h) = m.tela(); let mut o = format!("P6\n{} {}\n255\n", w, h).into_bytes(); for c in px.iter() { o.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]) } std::fs::write(format!("/tmp/q{}.ppm", i), o).unwrap(); } }
        match m.quadro() {
            Ok(p) => if i < 5 || i % 100 == 0 { let (px, w, h) = m.tela(); println!("quadro {} pintou={} px_nao_pretos={} ({}x{})", i, p, px.iter().filter(|&&c| c & 0xFFFFFF != 0).count(), w, h) },
            Err(e) => { println!("quadro {} paint: {:?}", i, e); return }
        }
    }
    println!("fios (tempo={}): {:#?}", m.vm.tempo, m.vm.dbg_fios());
    println!("fim sem erro\n  capturadas: {:#?}\n  ausente: {}\n  saida: {}", m.vm.capturadas, m.vm.ausente, m.vm.saida);
}
