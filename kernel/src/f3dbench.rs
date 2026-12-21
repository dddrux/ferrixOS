//! Comando `f3dbench` (P13): mede o F3D-2 com copia de bloco escalar, MMX (movq) e SSE (movntq).
//! As rotinas usam os registradores do x87, que pertencem ao userland: IRQ desligada + fnsave/frstor.
use alloc::vec::Vec;
use crate::{tprint, tprintln};
use kcore::f3d::r2::{bench, copy_scalar, CopyFn};

type Raw = unsafe extern "C" fn(*mut u32, usize, *const u32, usize, usize, usize);
extern "C" {
    fn f3d_copia_mmx(d: *mut u32, dp: usize, s: *const u32, sp: usize, w: usize, h: usize);
    fn f3d_copia_sse(d: *mut u32, dp: usize, s: *const u32, sp: usize, w: usize, h: usize);
}
fn via(f: Raw, d: &mut [u32], dp: usize, s: &[u32], sp: usize, w: usize, h: usize) {
    if w == 0 || h == 0 { return }
    assert!(d.len() >= (h - 1) * dp + w && s.len() >= (h - 1) * sp + w);
    unsafe { f(d.as_mut_ptr(), dp * 4, s.as_ptr(), sp * 4, w, h) }
}
fn mmx(d: &mut [u32], dp: usize, s: &[u32], sp: usize, w: usize, h: usize) { via(f3d_copia_mmx, d, dp, s, sp, w, h) }
fn sse(d: &mut [u32], dp: usize, s: &[u32], sp: usize, w: usize, h: usize) { via(f3d_copia_sse, d, dp, s, sp, w, h) }

/// Compara com a copia escalar, inclusive largura impar e os pixels que nao podem ser tocados.
fn confere(f: CopyFn) -> bool {
    let s: Vec<u32> = (0..64 * 9).collect();
    let mut a: Vec<u32> = (0..80 * 10).map(|_| 7).collect();
    let mut b = a.clone();
    copy_scalar(&mut a, 80, &s, 64, 63, 9);
    f(&mut b, 80, &s, 64, 63, 9);
    a == b
}

pub fn cmd(args: &[&str]) {
    let (w, h) = match args {
        [] => (800, 480),
        ["rapido"] => (320, 240),
        _ => { tprintln!("uso: f3dbench [rapido]   (800x480; rapido = 320x240)"); return }
    };
    let edx = crate::arch::cpuid(1).3;
    let (tem_mmx, tem_sse) = (edx & 1 << 23 != 0, edx & 1 << 25 != 0);
    tprintln!("cpuid: MMX {}  SSE {}", if tem_mmx { "sim" } else { "nao" }, if tem_sse { "sim" } else { "nao" });
    let caminhos: [(&str, bool, CopyFn); 3] = [("escalar", true, copy_scalar), ("mmx", tem_mmx, mmx), ("sse", tem_sse, sse)];
    for (nome, tem, f) in caminhos {
        if !tem { continue }
        if !confere(f) { tprintln!("[{}] FALHOU na conferencia com o escalar; pulado", nome); continue }
        tprint!("[{}] {}", nome, bench::run(w, h, f, &crate::pit::micros));
    }
}
