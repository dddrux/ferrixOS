//! Escrita parcial na VRAM: so os blocos de 16 pixels que mudaram.

/// Compara a linha nova com a anterior (mesma largura, ate 2048) e chama `escrever(a, b)` com cada faixa de destino [a, b)
/// (linha esticada para `dw` pixels por vizinho mais proximo) a reescrever. Retorna false se nada mudou.
pub fn trechos(nova: &[u32], velha: &[u32], dw: usize, forcar: bool, mut escrever: impl FnMut(usize, usize)) -> bool {
    let w = nova.len();
    let (mut ini, mut mudou) = (None, false);
    let mut fechar = |ini: &mut Option<usize>, fim: usize| if let Some(i) = ini.take() { escrever((i * dw + w - 1) / w, (fim * dw + w - 1) / w) };
    for (t, (n, v)) in nova.chunks(16).zip(velha.chunks(16)).enumerate() {
        // XOR acumulado: o memcmp do compiler_builtins compara byte a byte
        if forcar || n.iter().zip(v).fold(0, |a, (x, y)| a | (x ^ y)) != 0 { ini.get_or_insert(t * 16); mudou = true } else { fechar(&mut ini, t * 16) }
    }
    fechar(&mut ini, w);
    mudou
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn cobre_todo_pixel_alterado() {
        for (w, dw) in [(400, 800), (320, 800), (240, 800), (568, 800), (800, 800), (17, 40)] {
            for x in 0..w {
                let (v, mut n) = (alloc::vec![0u32; w], alloc::vec![0u32; w]);
                n[x] = 1;
                let mut r = alloc::vec![false; dw];
                assert!(trechos(&n, &v, dw, false, |a, b| r[a..b].fill(true)));
                assert!((0..dw).all(|d| d * w / dw != x || r[d]), "w={w} dw={dw} x={x}");
            }
            let v = alloc::vec![0u32; w];
            assert!(!trechos(&v, &v, dw, false, |_, _| panic!()));
            let mut tot = 0;
            trechos(&v, &v, dw, true, |a, b| tot += b - a);
            assert_eq!(tot, dw);
        }
    }
}
