//! Diagnostico no PC: `cargo run --release -p gba --example rodar -- ROM.gba [quadros]` roda sem tela, imprime o 1o Trap e o estado do video.
use gba::Gba;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let rom = std::fs::read(&a[1]).unwrap(); let n: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(600);
    let mut g = match Gba::new(&rom) { Ok(g) => g, Err(e) => { println!("cabecalho: {:?}", e); return } };
    let sav = format!("{}.sav", a[1]); if let Ok(d) = std::fs::read(&sav) { g.save_load(&d); println!("save carregado: {} bytes", d.len()) }
    for i in 0..n {
        if let Some(d) = g.save_take() { std::fs::write(&sav, &d).unwrap(); println!("quadro {}: save gravado ({} bytes)", i, d.len()) }
        let k: Vec<(usize, u16)> = std::env::var("K").unwrap_or_default().split(',').filter_map(|x| { let (f, m) = x.split_once(':')?; Some((f.parse().ok()?, m.parse().ok()?)) }).collect();
        g.set_keys(k.iter().filter(|&&(f, _)| i >= f && i < f + 6).fold(0, |a, &(_, m)| a | m));
        if let Err(e) = g.run_frame() { println!("quadro {}: {:?}\n pc={:08x} cpsr={:08x} r={:08x?}", i, e, g.cpu.r[15], g.cpu.cpsr, g.cpu.r); return }
        if std::env::var("DUMP").map_or(false, |d| d.split(',').any(|x| x.parse::<usize>() == Ok(i))) { let mut o = format!("P6\n{} {}\n255\n", gba::W, gba::H).into_bytes(); for &p in &g.fb { let e = |v: u16| ((v & 31) as u8) << 3 | ((v & 31) as u8) >> 2; o.extend_from_slice(&[e(p), e(p >> 5), e(p >> 10)]) } std::fs::write(format!("/tmp/g{}.ppm", i), o).unwrap() }
        if std::env::var("REGS").ok().and_then(|x| x.parse::<usize>().ok()) == Some(i) { println!("r={:08x?}", g.cpu.r); if let Ok(x) = std::env::var("PEEK") { for a in x.split(',') { let a = u32::from_str_radix(a, 16).unwrap(); println!("[{:08x}]={:02x} {:08x}", a, g.bus.read8(a), g.bus.read32(a & !3)) } } let t = g.cpu.r[4]; println!("tabela@{:08x}: {:04x?}", t, (0..16).map(|k| g.bus.read16(t + k * 2)).collect::<Vec<_>>()); }
        if i % 100 == 0 || i == n - 1 { print!("bld={:04x} bldy={:04x} win={:04x} ", g.bus.io16(0x50), g.bus.io16(0x54), g.bus.io16(0x40)); let nz = g.fb.iter().filter(|&&p| p != 0).count(); println!("quadro {} DISPCNT={:04x} pc={:08x} fb_nao_pretos={}", i, g.bus.io16(0), g.cpu.r[15], nz) }
    }
}
