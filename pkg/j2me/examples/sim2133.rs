//! Simula o laco do host (host.rs) com custos do HP 2133 modelados: CPU = tempo medido no PC x K; VRAM = bytes escritos / BW.
//! uso: sim2133 JOGO.jar DWxDH K BW_MBps [ritmo%=100] [min_espera=2] [pior=0]
//!   K = quantas vezes o C7 1 GHz e mais lento que este PC; BW = banda de escrita na VRAM (MB/s); pior=1 -> todo quadro mostrado reescreve a area inteira.
use j2me::midlet::Midlet;
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let jar = std::fs::read(&a[1]).unwrap();
    let (dw, dh): (usize, usize) = { let (x, y) = a[2].split_once('x').unwrap(); (x.parse().unwrap(), y.parse().unwrap()) };
    let k: f64 = a[3].parse().unwrap(); let bw: f64 = a[4].parse().unwrap();
    let ritmo: i64 = a.get(5).map_or(100, |s| s.parse().unwrap()); let min_e: i64 = a.get(6).map_or(2, |s| s.parse().unwrap()); let pior = a.get(7).map_or(false, |s| s == "1");
    let mut m = Midlet::abrir(jar, None, 0).unwrap(); m.tamanho_tela(320, 240); m.iniciar().unwrap(); m.vm.ritmo = ritmo;
    // fase 1 (sem custo modelado): abertura + tutorial ate a cidade
    for i in 0..2500usize {
        for b in (700usize..2300).step_by(60) { if i == b { let _ = m.ponteiro_pressionado(43, 172); } if i == b + 6 { let _ = m.ponteiro_solto(43, 172); } }
        m.passo(16, 400_000).unwrap(); m.quadro().unwrap();
    }
    // fase 2: laco do host com relogio real modelado, mapa sendo arrastado
    let (mut real, mut tprev) = (0f64, 0f64); let mut atrasou = false; let mut primeiro = true;
    let mut vram = vec![0u32; 1280 * 768]; let mut ant: Vec<u32> = Vec::new(); let mut rot: Vec<u32> = Vec::new();
    let (mut mostrados, mut emu, mut pintados) = (0u32, 0u32, 0u32); let mut gasto_med = 0f64; let mut bytes_tot = 0usize;
    let mut it = 0usize; let (mut e_passo, mut e_quadro, mut e_pos, mut n_mostrado) = (0f64, 0f64, 0f64, 0u32);
    while real < 20_000.0 {
        it += 1;
        let f = (it % 80) as i32; if it % 80 == 0 { let _ = m.ponteiro_pressionado(160, 120); } let _ = m.ponteiro_arrastado(if (it / 80) % 2 == 0 { 60 + f * 3 } else { 300 - f * 3 }, 120 + (f % 20)); if it % 80 == 79 { let _ = m.ponteiro_solto(160, 120); }
        let dt = ((real - tprev) as i64).clamp(1, 200); tprev = real;
        let t = Instant::now(); m.passo(dt, 400_000).unwrap(); let mut cpu = t.elapsed().as_secs_f64() * 1e3; e_passo += cpu;
        let t = Instant::now(); let pint = m.quadro().unwrap(); let tq = t.elapsed().as_secs_f64() * 1e3; cpu += tq; e_quadro += tq;
        let mut bytes = 0usize;
        if (pint || primeiro) && (primeiro || !atrasou) {
            primeiro = false; mostrados += 1; pintados += 1;
            let (px, w, h) = m.tela(); let (w, h) = (w as usize, h as usize);
            let t = Instant::now();
            rot.clear(); rot.resize(w * h, 0); for yy in 0..w { for xx in 0..h { rot[yy * h + xx] = px[xx * w + (w - 1 - yy)] } } let (px, w, h) = (&rot[..], h, w);
            let xmap: Vec<u32> = (0..dw).map(|x| (x * w / dw) as u32).collect(); let mut linha = vec![0u32; dw];
            if ant.len() != w * h { ant = vec![0; w * h] }
            let (mut ult, mut mud) = (usize::MAX, true); let mut sp = (0, 0);
            for y2 in 0..dh {
                let y = y2 * h / dh;
                if y != ult { let src = &px[y * w..y * w + w]; let old = &ant[y * w..y * w + w];
                    let d0 = if pior { Some(0) } else { src.iter().zip(old).position(|(a, b)| a != b) }; mud = d0.is_some();
                    if let Some(i0) = d0 { let i1 = w - src.iter().rev().zip(old.iter().rev()).position(|(a, b)| a != b).unwrap_or(0); sp = (i0, i1) }
                    if mud { if dw == w { linha.copy_from_slice(src) } else { for (d, &mm) in linha.iter_mut().zip(xmap.iter()) { *d = unsafe { *src.get_unchecked(mm as usize) } } } ant[y * w..y * w + w].copy_from_slice(src) }
                    ult = y }
                if mud { let (i0, i1) = if dw == w && !pior { sp } else { (0, dw) }; if i1 > i0 { vram[y2 * 1280 + i0..y2 * 1280 + i1].copy_from_slice(&linha[i0..i1]); bytes += (i1 - i0) * 4 } }
            }
            let tp = t.elapsed().as_secs_f64() * 1e3; cpu += tp; e_pos += tp; n_mostrado += 1;
        } else if pint { pintados += 1 }
        emu += 1; bytes_tot += bytes;
        let gasto = cpu * k + bytes as f64 / (bw * 1e3); // ms (BW em MB/s = KB/ms)
        gasto_med += gasto;
        atrasou = gasto > 50.0 && !atrasou;
        let alvo = m.vm.espera_ms().map_or(16, |e| e.clamp(min_e, 16)) as f64;
        real += if gasto < alvo { alvo } else { gasto };
    }
    let s = real / 1000.0;
    println!("{}x{} k={} bw={} ritmo={}%{}: MOSTRADOS {:.1} fps | pintados {:.1}/s | iteracoes {:.0}/s | custo medio {:.1} ms/iter | VRAM {:.2} MB/s", dw, dh, k, bw, ritmo, if pior { " pior" } else { "" }, mostrados as f64 / s, pintados as f64 / s, emu as f64 / s, gasto_med / emu as f64, bytes_tot as f64 / s / 1e6);
    println!("   PC por iteracao: passo(VM) {:.3} ms | quadro(paint) {:.3} ms | por quadro MOSTRADO: rotacao+escala {:.3} ms", e_passo / emu as f64, e_quadro / emu as f64, e_pos / n_mostrado.max(1) as f64);
    let _ = it;
}
