//! Diagnostico: roda N quadros SEM teclas, salva capturas e mostra o que cada fio faz. uso: diag JOGO.jar [quadros]
use j2me::midlet::Midlet;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let jar = std::fs::read(&a[1]).unwrap();
    let n: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(900);
    let mut m = Midlet::abrir(jar, None, 0).unwrap();
    m.tamanho_tela(320, 240); m.iniciar().unwrap();
    let mut ant = 0u64;
    for i in 0..n {
        if i == 400 { let _ = m.ponteiro_pressionado(120, 160); } if i == 408 { let _ = m.ponteiro_solto(120, 160); }
        let t0 = m.vm.tempo;
        m.passo(16, 400_000).unwrap(); m.quadro().unwrap();
        let (px, w, h) = m.tela();
        let hs = px.iter().fold(0xcbf29ce484222325u64, |h, &c| (h ^ c as u64).wrapping_mul(0x100000001b3));
        if i % 150 == 0 || i == 700 || (i > 0 && i % 10 == 0 && false) {
            let mut o = format!("P6\n{} {}\n255\n", w, h).into_bytes();
            for &c in px.iter() { o.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]) }
            std::fs::write(format!("/home/claude/diag/q{:04}.ppm", i), o).unwrap();
            println!("q{} tempo+{} fios={:?}", i, m.vm.tempo - t0, m.vm.dbg_fios());
        }
        ant = hs;
    }
    let _ = ant;
}
