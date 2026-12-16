//! Autoteste de boot: heap, quadros, excecoes (int3) e timer. Cada falha vira uma linha FAIL; o total decide a saida.
use crate::{arch, idt, kprintln, mem, pit};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::sync::atomic::Ordering;

/// Silencioso: so imprime as falhas. Devolve (falhas, total).
pub fn run() -> (u32, u32) {
    let (mut fails, mut total) = (0u32, 0u32);
    let mut check = |name: &str, ok: bool| { total += 1; if !ok { kprintln!("FALHOU: {}", name); fails += 1 } };

    let before = mem::heap_free();
    {
        let mut v: Vec<u32> = Vec::new(); for i in 0..10_000 { v.push(i) }
        check("heap: Vec de 10000 itens", v.iter().map(|&x| x as u64).sum::<u64>() == 49_995_000);
        let b = Box::new([0xA5u8; 4096]);
        let mut s = String::from("ferrix"); s.push_str("-ok");
        check("heap: Box e String", b.iter().all(|&x| x == 0xA5) && s == "ferrix-ok");
    }
    check("heap: tudo devolvido (sem vazamento)", mem::heap_free() == before);

    let f0 = mem::free_frames();
    let (a, b) = (mem::frame_alloc(), mem::frame_alloc());
    check("quadros: dois alocados e distintos", matches!((a, b), (Some(x), Some(y)) if x != y && x % 4096 == 0));
    if let (Some(a), Some(b)) = (a, b) { check("quadros: liberar", mem::frame_free(a) && mem::frame_free(b) && !mem::frame_free(a)); }
    check("quadros: contagem volta ao inicio", mem::free_frames() == f0);

    let n = idt::BREAKPOINTS.load(Ordering::SeqCst);
    unsafe { core::arch::asm!("int3") };
    check("excecao: int3 tratado e retomado", idt::BREAKPOINTS.load(Ordering::SeqCst) == n + 1);

    let t0 = pit::ticks();
    while pit::ticks().wrapping_sub(t0) < 5 { arch::hlt() }
    check("timer: 5 ticks de 100 Hz", pit::ticks().wrapping_sub(t0) >= 5);

    let (max_leaf, ..) = arch::cpuid(0);
    check("cpuid: folha 0 responde", max_leaf >= 1);
    (fails, total)
}
