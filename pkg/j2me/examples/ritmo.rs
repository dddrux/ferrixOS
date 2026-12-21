//! Intervalo (ms virtuais) entre pinturas do jogo + estado da tela. uso: ritmo JOGO.jar
use j2me::midlet::Midlet;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut m = Midlet::abrir(std::fs::read(&a[1]).unwrap(), None, 0).unwrap(); m.tamanho_tela(320, 240); m.iniciar().unwrap();
    let mut ult = 0i64; let mut h = std::collections::BTreeMap::new(); let mut tot = 0;
    for i in 0..1800usize {
        if i == 400 { let _ = m.ponteiro_pressionado(120, 160); } if i == 408 { let _ = m.ponteiro_solto(120, 160); }
        if i == 700 || i == 900 || i == 1100 { let _ = m.ponteiro_pressionado(200, 150); } if i == 706 || i == 906 || i == 1106 { let _ = m.ponteiro_solto(200, 150); }
        m.passo(16, 400_000).unwrap();
        if m.quadro().unwrap() && i >= 1200 { let d = m.vm.tempo - ult; ult = m.vm.tempo; *h.entry(d / 8 * 8).or_insert(0) += 1; tot += 1 }
        if i == 1500 { let (px, w, hh) = m.tela(); let mut o = format!("P6\n{} {}\n255\n", w, hh).into_bytes(); for &c in px.iter() { o.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]) } std::fs::write("/home/claude/diag/r1500.ppm", o).unwrap(); }
    }
    println!("pinturas apos 1200: {} | histograma intervalo(ms virtuais, balde 8): {:?}", tot, h);
}
