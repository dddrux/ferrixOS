use j2me::midlet::Midlet;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let jar = std::fs::read(&a[1]).unwrap();
    let (tw, th): (i32, i32) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let mut m = Midlet::abrir(jar, None, 0).unwrap();
    m.tamanho_tela(tw, th); m.iniciar().unwrap();
    for i in 0..400 {
        if i % 20 == 5 { let _ = m.tecla_pressionada(-5); } if i % 20 == 8 { let _ = m.tecla_solta(-5); }
        m.passo(16, 400_000).unwrap(); m.quadro().unwrap();
    }
    let (px, w, h) = m.tela();
    let mut o = format!("P6\n{} {}\n255\n", w, h).into_bytes();
    for &c in px.iter() { o.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8]) }
    std::fs::write("/tmp/q.ppm", o).unwrap();
    println!("{}x{}", w, h);
}
