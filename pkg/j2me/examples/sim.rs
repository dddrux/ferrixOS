//! Simula o laco do host num processador mais lento e conta FPS exibido (60 s virtuais):
//! cargo run --release -p j2me --example sim -- JOGO.jar [fator de lentidao, padrao 15]
use j2me::host::{executar, Sis};
use std::time::Instant;
struct S { jar: Vec<u8>, nome: String, ms: f64, ult: Instant, fator: f64, tela: u32, fim: bool, k: u32, tq: u32, amostras: usize }
impl S { fn anda(&mut self) { self.ms += self.ult.elapsed().as_secs_f64() * 1000.0 * self.fator; self.ult = Instant::now(); } }
impl Sis for S {
    fn ler(&mut self, c: &str) -> Option<Vec<u8>> { if c == self.nome { Some(self.jar.clone()) } else { None } }
    fn gravar(&mut self, _: &str, _: &[u8]) -> bool { true }
    fn agora(&mut self) -> i64 { self.anda(); self.ms as i64 }
    fn dormir(&mut self, ms: u32) { self.anda(); self.ms += ms as f64; }
    fn teclas(&mut self, v: &mut Vec<(u16, u8)>) {
        self.anda(); if self.ms > 60_000.0 { self.fim = true; v.push((1, 1)); return }
        // Enter a cada ~1 s para sair de menus
        let k = (self.ms / 250.0) as u32; if k != self.k { self.k = k; v.push((28, 1 - (k & 1) as u8)) }
    }
    fn ponteiro(&mut self, v: &mut Vec<(u8, i32, i32)>) {
        self.anda(); let k = (self.ms / 300.0) as u32; if k != self.tq { self.tq = k;
            let p = [(120, 160), (120, 130), (200, 300), (120, 200), (120, 160), (225, 305)][(k / 2) as usize % 6]; v.push(((k & 1) as u8, p.0, p.1)) }
    }
    fn mostrar(&mut self, px: &[u32], w: i32, h: i32) {
        self.anda(); self.ms += 8.0; self.tela += 1;
        // SIM_PPM=prefixo: salva uma tela a cada 5 s virtuais
        if let Ok(p) = std::env::var("SIM_PPM") { let q = (self.ms / 10000.0) as u32; let n = format!("{p}{q}.ppm");
            if !std::path::Path::new(&n).exists() { let mut d = format!("P6\n{w} {h}\n255\n").into_bytes(); for c in &px[..(w * h) as usize] { d.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]) } std::fs::write(n, d).unwrap() } }
        self.ult = Instant::now();
    }
    fn audio(&mut self, p: &[i16]) { self.amostras += p.len() / 2 }
    fn log(&mut self, m: &str) { eprint!("LOG {m}") }
}
fn main() {
    let mut a = std::env::args().skip(1);
    let nome = a.next().expect("uso: sim JOGO.jar [fator]");
    let fator = a.next().and_then(|x| x.parse().ok()).unwrap_or(15.0);
    let mut s = S { jar: std::fs::read(&nome).unwrap(), nome: nome.clone(), ms: 0.0, ult: Instant::now(), fator, tela: 0, fim: false, k: 0, tq: 0, amostras: 0 };
    executar(&mut s, &nome, 0, 240, 320);
    println!("{:.1} fps exibidos", s.tela as f64 / (s.ms / 1000.0));
    eprintln!("audio {}", s.amostras);
}
