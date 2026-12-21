# j2me-36 — alfa em SSE2 + escrita na VRAM com stores nao temporais
- `simd.rs`: `mistura4` (4 pixels por vez, 16 bits por canal, `pmullw`) usada nos grupos mistos de `linha_sprite`; bit a bit igual a `grafico::mistura` (alfa 255 = origem, 0 = destino intacto, senao blend com alfa final 255). Teste compara com o escalar com alfa de destino variado.
- `simd::copiar_vram` + `fim_quadro` (sfence): `mostrar` grava as faixas na VRAM (write-combining) com `movntdq` alinhado (cabeca/cauda escalares) em vez de `rep movs`. Teste: 4 alinhamentos x 7 tamanhos, sem escrever fora do trecho.
- So liga com SSE2 (`/proc/fpu` = sse2, patch 35); sem isso, caminho escalar identico ao anterior.
- PC: hash dos quadros identico (3 jogos) com e sem SIMD; `cargo test -p j2me --lib`: 62 ok. Frontend: so `cargo check` no PC (sem nightly p/ i686). **Nao medido no 2133.**
- Reverter: simd.rs, frontend/src/main.rs (copiar_vram -> copy_nonoverlapping e tirar fim_quadro).
