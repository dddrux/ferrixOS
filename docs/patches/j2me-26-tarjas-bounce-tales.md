# j2me-26 — tarjas no Bounce Tales + ferramenta de mod de .jar
- Causa das tarjas: `frontend/src/main.rs` `mostrar` usava escala INTEIRA (k) limitada por `BUDGET_INT`; com canvas 568x320 k=1 e o quadro ficava 568x320 centrado numa tela/modo maior. O jogo em si preenche o canvas todo (conferido em 568x320 no PC, sem faixas internas).
- Correção: se k=1, preenche a tela (estica quando a proporção da tela difere <25% de 16:9; senão maior área 16:9). LBC (k>=2) não muda. `-1` e `-f` iguais. Só conferido por leitura (frontend é no_std i686, não compila no PC). **Rode `make pkg-j2me`** para gerar o binário.
- `tools/j2me-patchm.py`: troca o bytecode de um método de uma classe dentro do .jar (`patch(jar, saida, {classe: {(nome, desc): bytes}})`). Exemplo no `__main__`.
- Mod de LBC testado e NÃO entregue: `s.a([I[IIIIZZ)[I` = `aload_0; areturn` corta ~40% do paint, mas esse método é o "cinza/desabilitado" dos botões (HUD cinza no tutorial); remover mudaria também itens bloqueados no shop. Só vale para alvo medido em jogo real (precisa do save .rms).
- `examples/menus.rs`: agora com `pico=` (pior quadro por janela) e `ARR=q:x1:y1:x2:y2` (arrastar).
