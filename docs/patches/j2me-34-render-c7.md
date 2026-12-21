# j2me-34 — render/video ajustados para o C7-M (HP 2133)
- Achado (callgrind, Bounce Tales, PC): o render ja nao e o gargalo (paint ~0,12 ms/q x VM ~0,30 ms/q). Sem SSE/MMX em userland (o kernel nao salva o estado FPU por tarefa) e o engine 2D da Chrome9 nao esta validado, entao o ganho seguro e inteiro/menos memoria.
- `grafico.rs`: `draw_regiao` (trans 0/1) em grupos de 8 px: transparente = pula, opaco = copia, misto = pixel a pixel (menos desvio imprevisivel). `mistura` SWAR (R+B juntos, sem divisao), identica a formula antiga (teste com 52 mil casos).
- `frontend mostrar`: escala so as faixas que vao para a VRAM; 1:1 copia direto do quadro (sem linha de trabalho).
- PC: hash dos quadros identico nos 3 jogos; `cargo test -p j2me --lib`: 61 ok. Paint no PC quase igual (nao e o gargalo la). **Frontend i686 nao compilado aqui (sem nightly); nao medido no 2133.**
- Medir: `make pkg-j2me`, jogo aberto, `cat /tmp/j2me.fps`. Reverter: grafico.rs, testes_grafico.rs, frontend/src/main.rs.
