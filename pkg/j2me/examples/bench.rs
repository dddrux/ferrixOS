//! Mede o custo por quadro de um .jar no PC: cargo run --release -p j2me --example bench -- JOGO.jar
use j2me::midlet::Midlet;
use std::time::Instant;
fn main() {
    let jar = std::env::args().nth(1).expect("uso: bench JOGO.jar");
    let mut m = match Midlet::abrir(std::fs::read(&jar).unwrap(), None, 0) { Ok(m) => m, Err(e) => return println!("nao abre: {:?}", e) };
    m.tamanho_tela(240, 320);
    if let Err(e) = m.iniciar() { return println!("startApp: {:?}", e) }
    let (mut vm, mut pior, mut pcm, mut som) = (0f64, 0f64, Vec::new(), 0f64);
    let n = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(900);
    for q in 0..n {
        if q % 40 == 20 { let k = [-5, -6, -2, -5, 53][(q / 40) % 5]; let _ = m.tecla_pressionada(k); }
        if q % 40 == 26 { let k = [-5, -6, -2, -5, 53][(q / 40) % 5]; let _ = m.tecla_solta(k); }
        let t = Instant::now();
        if let Err(e) = m.passo(33, 400_000).and_then(|_| m.quadro().map(|_| ())) { println!("quadro {}: {:?}", q, e); break }
        let d = t.elapsed().as_secs_f64(); vm += d; pior = pior.max(d);
        let t = Instant::now(); pcm.clear(); m.vm.ext.som.gerar(1600, &mut pcm); som += t.elapsed().as_secs_f64();
    }
    println!("media {:.3} ms/quadro, pior {:.1} ms, som {:.3} ms/quadro, {} APIs ignoradas", vm * 1000.0 / n as f64, pior * 1000.0, som * 1000.0 / n as f64, m.vm.ignorados.len());
}
