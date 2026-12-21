// Harness de PC: rodar JAR LARG ALT QUADROS [tecla@quadro,...] [ptr@quadro:x:y,...] -> /tmp/q_N.ppm
use crate::host::{self, Sis};
use std::collections::HashMap;
struct P { n: u32, max: u32, t: i64, keys: HashMap<u32, Vec<(u16, u8)>>, ptr: HashMap<u32, Vec<(u8, i32, i32)>>, wh: (i32, i32), q: u32, ult: Vec<u32>, logs: String }
impl Sis for P {
    fn ler(&mut self, c: &str) -> Option<Vec<u8>> { std::fs::read(c).ok() }
    fn gravar(&mut self, _: &str, _: &[u8]) -> bool { true }
    fn agora(&mut self) -> i64 { self.t += 8; self.t }
    fn dormir(&mut self, _: u32) {}
    fn teclas(&mut self, s: &mut Vec<(u16, u8)>) { self.n += 1; if let Some(v) = self.keys.get(&self.n) { s.extend(v) } if self.n > self.max { s.push((1, 1)) } }
    fn ponteiro(&mut self, s: &mut Vec<(u8, i32, i32)>) { if let Some(v) = self.ptr.get(&self.n) { s.extend(v) } }
    fn mostrar(&mut self, px: &[u32], w: i32, h: i32) { self.wh = (w, h); self.ult = px.to_vec(); self.q += 1; }
    fn log(&mut self, m: &str) { eprint!("{}", m); self.logs.push_str(m) }
}
#[test]
#[ignore]
fn rodar() {
    let a: Vec<String> = std::env::var("RODAR").unwrap().split(' ').map(String::from).collect(); let a: Vec<String> = std::iter::once(String::new()).chain(a).collect();
    
    let (w, h, max): (i32, i32, u32) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let mut keys = HashMap::new(); let mut ptr = HashMap::new();
    for e in a.get(5).map(|s| s.as_str()).unwrap_or("").split(',').filter(|s| !s.is_empty()) { let (k, f) = e.split_once('@').unwrap(); let f: u32 = f.parse().unwrap(); let k: u16 = k.parse().unwrap(); let v = keys.entry(f).or_insert(vec![]); v.push((k, 1)); keys.entry(f + 3).or_insert(vec![]).push((k, 0)); }
    for e in a.get(6).map(|s| s.as_str()).unwrap_or("").split(',').filter(|s| !s.is_empty()) { let p: Vec<i32> = e.split(|c| c == '@' || c == ':').map(|x| x.parse().unwrap()).collect(); ptr.entry(p[0] as u32).or_insert(vec![]).push((0, p[1], p[2])); ptr.entry(p[0] as u32 + 3).or_insert(vec![]).push((1, p[1], p[2])); }
    let mut p = P { n: 0, max, t: 0, keys, ptr, wh: (0, 0), q: 0, ult: vec![], logs: String::new() };
    let c = host::executar(&mut p, &a[1], 0, w, h);
    eprintln!("codigo={} quadros={} tam={:?}", c, p.q, p.wh);
    let mut o = format!("P6\n{} {}\n255\n", p.wh.0, p.wh.1).into_bytes();
    for px in &p.ult { o.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, *px as u8]) }
    std::fs::write("/tmp/q.ppm", o).unwrap();
}
