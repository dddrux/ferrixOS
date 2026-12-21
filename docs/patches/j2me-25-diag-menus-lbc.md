# j2me-25 — diagnóstico do FPS nos menus do LBC (SEM ganho de FPS)
- PC (`examples/menus.rs`, LBC 240x320): título 0,3 ms/q; tutorial/diálogo sobre a cidade ~2,5 ms/q (~10 ms por quadro pintado). VM ~8 ns/bytecode, ~1,3 M bytecodes por paint de menu.
- Causa: o jogo refaz em Java, a cada paint, conversão de pixels: `s.a([I[IIIIZZ)[I` (~30% dos bytecodes), `m.a(I[BIII)Z` (~17%, decodifica sprite RLE+paleta), `m.a([IIII[I)[I` (~14%) e ~640 chamadas de tile por paint. Não é grafico.rs nem o host.
- Descartado: `Runtime.freeMemory` (limite 16 MB não mudou) e micro-otimizações do laço de `vm.rs` (sem ganho acima do ruído de ±10%; revertidas, vm.rs inalterado).
- Adicionado: `examples/menus.rs` (`TR=.. TOQUES=q:x:y,.. menus JOGO.jar N`); `api.rs` usa `fabs` próprio (compila em rustc 1.75).
- Próximo com ganho real: intrínsecos nativos dos 3 métodos acima (conferir hash dos quadros com `examples/perf`) ou interpretador mais rápido (~1000 instr por chamada de método).
- Testes: 56 ok. Não testado no HP 2133.
