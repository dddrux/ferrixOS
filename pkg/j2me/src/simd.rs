//! SSE2 opcional (x86/x86_64). So liga com `ativar(true)`: o frontend le `/proc/fpu` (o kernel salva o estado SSE por tarefa) e a CPU precisa ter SSE2.
//! Cada rotina tem o equivalente escalar (testes comparam os dois no PC).
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
static ON: AtomicBool = AtomicBool::new(false);
pub fn ativar(b: bool) { ON.store(b, Relaxed) }
#[inline] pub fn ligado() -> bool { cfg!(any(target_arch = "x86", target_arch = "x86_64")) && ON.load(Relaxed) }

#[cfg(target_arch = "x86")] use core::arch::x86::*;
#[cfg(target_arch = "x86_64")] use core::arch::x86_64::*;

/// Preenche `d` com `c` (4 pixels por store).
pub fn preencher(d: &mut [u32], c: u32) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if ligado() { unsafe { return preencher_sse2(d, c) } }
    d.fill(c)
}
/// Blocos de 16 pixels iguais?
pub fn iguais16(a: &[u32], b: &[u32]) -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if ligado() && a.len() == 16 && b.len() == 16 { return unsafe { iguais16_sse2(a.as_ptr(), b.as_ptr()) } }
    a.iter().zip(b).fold(0, |x, (p, q)| x | (p ^ q)) == 0
}
/// Uma linha de sprite (`n` pixels ARGB) sobre `d`: grupos de 8 todos opacos = copia, todos transparentes = pula, misto = alfa pixel a pixel.
/// Safety: `sp` e `d` validos para `n` pixels, sem sobreposicao.
pub unsafe fn linha_sprite(sp: *const u32, d: *mut u32, n: usize) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if ligado() { return linha_sprite_sse2(sp, d, n) }
    linha_sprite_esc(sp, d, n)
}
#[inline] unsafe fn px(sp: *const u32, d: *mut u32) { let c = *sp; let a = c >> 24; if a == 255 { *d = c } else if a != 0 { *d = crate::grafico::mistura(*d, c) } }
pub unsafe fn linha_sprite_esc(mut sp: *const u32, mut d: *mut u32, n: usize) {
    let mut k = 0usize;
    while k + 8 <= n {
        let (mut e, mut o) = (0xFFFF_FFFFu32, 0u32);
        for j in 0..8 { let c = *sp.add(j); e &= c; o |= c }
        if e >> 24 == 255 { core::ptr::copy_nonoverlapping(sp, d, 8) } else if o >> 24 != 0 { for j in 0..8 { px(sp.add(j), d.add(j)) } }
        sp = sp.add(8); d = d.add(8); k += 8;
    }
    while k < n { px(sp, d); sp = sp.add(1); d = d.add(1); k += 1 }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse2")]
unsafe fn preencher_sse2(d: &mut [u32], c: u32) {
    let v = _mm_set1_epi32(c as i32); let (mut p, n) = (d.as_mut_ptr(), d.len()); let mut k = 0;
    while k + 8 <= n { _mm_storeu_si128(p as *mut __m128i, v); _mm_storeu_si128(p.add(4) as *mut __m128i, v); p = p.add(8); k += 8 }
    while k < n { *p = c; p = p.add(1); k += 1 }
}
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse2")]
unsafe fn iguais16_sse2(a: *const u32, b: *const u32) -> bool {
    let mut x = _mm_setzero_si128();
    for i in 0..4 { x = _mm_or_si128(x, _mm_xor_si128(_mm_loadu_si128(a.add(i * 4) as *const __m128i), _mm_loadu_si128(b.add(i * 4) as *const __m128i))) }
    _mm_movemask_epi8(_mm_cmpeq_epi8(x, _mm_setzero_si128())) == 0xFFFF
}
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse2")]
unsafe fn linha_sprite_sse2(mut sp: *const u32, mut d: *mut u32, n: usize) {
    let (z, ff) = (_mm_setzero_si128(), _mm_set1_epi32(255));
    let mut k = 0usize;
    while k + 8 <= n {
        let (a, b) = (_mm_loadu_si128(sp as *const __m128i), _mm_loadu_si128(sp.add(4) as *const __m128i));
        let e = _mm_srli_epi32(_mm_and_si128(a, b), 24); let o = _mm_srli_epi32(_mm_or_si128(a, b), 24);
        if _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpeq_epi32(e, ff))) == 0xF { _mm_storeu_si128(d as *mut __m128i, a); _mm_storeu_si128(d.add(4) as *mut __m128i, b) }
        else if _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpeq_epi32(o, z))) != 0xF { mistura4(a, d); mistura4(b, d.add(4)) }
        sp = sp.add(8); d = d.add(8); k += 8;
    }
    while k < n { px(sp, d); sp = sp.add(1); d = d.add(1); k += 1 }
}

/// 2 pixels em 16 bits por canal [B G R A B G R A]: (s*a + d*(255-a)), +1 + (x>>8), >>8 (mesma conta de `grafico::mistura`).
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse2")]
#[inline]
unsafe fn canais(s16: __m128i, d16: __m128i) -> __m128i {
    let a = _mm_shufflehi_epi16(_mm_shufflelo_epi16(s16, 0xFF), 0xFF);
    let ia = _mm_sub_epi16(_mm_set1_epi16(255), a);
    let x = _mm_add_epi16(_mm_mullo_epi16(s16, a), _mm_mullo_epi16(d16, ia));
    _mm_srli_epi16(_mm_add_epi16(_mm_add_epi16(x, _mm_set1_epi16(1)), _mm_srli_epi16(x, 8)), 8)
}
/// 4 pixels `s` sobre `d` (4 pixels): bit a bit igual a `grafico::mistura` por pixel (alfa 255 = origem, alfa 0 = destino intacto, senao (s*a + d*(255-a))/255 com alfa final 255).
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse2")]
#[inline]
unsafe fn mistura4(s: __m128i, d: *mut u32) {
    let z = _mm_setzero_si128();
    let dst = _mm_loadu_si128(d as *const __m128i);
    let al = _mm_srli_epi32(s, 24);
    let (m255, m0) = (_mm_cmpeq_epi32(al, _mm_set1_epi32(255)), _mm_cmpeq_epi32(al, z));
    let r_lo = canais(_mm_unpacklo_epi8(s, z), _mm_unpacklo_epi8(dst, z));
    let r_hi = canais(_mm_unpackhi_epi8(s, z), _mm_unpackhi_epi8(dst, z));
    let mix = _mm_or_si128(_mm_packus_epi16(r_lo, r_hi), _mm_set1_epi32(0xFF00_0000u32 as i32));
    let nada = _mm_or_si128(m255, m0);
    let r = _mm_or_si128(_mm_or_si128(_mm_and_si128(s, m255), _mm_and_si128(dst, m0)), _mm_andnot_si128(nada, mix));
    _mm_storeu_si128(d as *mut __m128i, r);
}

/// Copia `n` pixels para a VRAM (memoria write-combining): stores nao temporais de 16 bytes alinhados (rajadas cheias de WC).
/// Chame `fim_quadro()` uma vez depois de todas as copias do quadro. Safety: `dst`/`src` validos para `n` pixels, sem sobreposicao.
pub unsafe fn copiar_vram(dst: *mut u32, src: *const u32, n: usize) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if ligado() { return copiar_vram_sse2(dst, src, n) }
    core::ptr::copy_nonoverlapping(src, dst, n)
}
/// sfence: torna visiveis os stores nao temporais (so faz algo se SSE2 esta ligado).
pub fn fim_quadro() {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if ligado() { unsafe { _mm_sfence() } }
}
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "sse2")]
unsafe fn copiar_vram_sse2(mut d: *mut u32, mut s: *const u32, mut n: usize) {
    while n > 0 && (d as usize) & 15 != 0 { *d = *s; d = d.add(1); s = s.add(1); n -= 1 }
    while n >= 8 {
        let (a, b) = (_mm_loadu_si128(s as *const __m128i), _mm_loadu_si128(s.add(4) as *const __m128i));
        _mm_stream_si128(d as *mut __m128i, a); _mm_stream_si128(d.add(4) as *mut __m128i, b);
        d = d.add(8); s = s.add(8); n -= 8;
    }
    while n > 0 { *d = *s; d = d.add(1); s = s.add(1); n -= 1 }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn rnd(r: &mut u32) -> u32 { *r = r.wrapping_mul(1664525).wrapping_add(1013904223); *r }
    #[test]
    fn sse2_igual_ao_escalar() {
        ativar(true); let mut r = 7u32;
        for n in [0usize, 1, 7, 8, 9, 31, 64, 100] { for modo in 0..4 {
            let s: Vec<u32> = (0..n).map(|_| { let v = rnd(&mut r); match modo { 0 => v | 0xFF00_0000, 1 => v & 0x00FF_FFFF, 2 => if v & 1 == 0 { v | 0xFF00_0000 } else { v & 0x00FF_FFFF } _ => v } }).collect();
            let base: Vec<u32> = (0..n).map(|_| if modo & 1 == 0 { rnd(&mut r) | 0xFF00_0000 } else { rnd(&mut r) }).collect();
            let (mut a, mut b) = (base.clone(), base.clone());
            unsafe { linha_sprite(s.as_ptr(), a.as_mut_ptr(), n); linha_sprite_esc(s.as_ptr(), b.as_mut_ptr(), n) }
            assert_eq!(a, b, "n={n} modo={modo}");
        } }
        let mut d = vec![0u32; 37]; preencher(&mut d, 0xFF123456); assert!(d.iter().all(|&x| x == 0xFF123456));
        let x: Vec<u32> = (0..16).map(|_| rnd(&mut r)).collect(); let mut y = x.clone(); assert!(iguais16(&x, &y));
        for i in 0..16 { y[i] ^= 1 << (i * 2); assert!(!iguais16(&x, &y)); y[i] = x[i] }
        for off in 0..4 { for n in [0usize, 1, 5, 8, 9, 33, 100] {
            let src: Vec<u32> = (0..n).map(|_| rnd(&mut r)).collect(); let mut dst = vec![0u32; n + 8];
            unsafe { copiar_vram(dst.as_mut_ptr().add(off), src.as_ptr(), n) } fim_quadro();
            assert_eq!(&dst[off..off + n], &src[..]); assert!(dst[..off].iter().all(|&x| x == 0) && dst[off + n..].iter().all(|&x| x == 0));
        } }
        ativar(false);
    }
}
