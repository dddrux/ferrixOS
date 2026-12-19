# 78 — rdesk: moldura de vidro mais transparente e mais leve
- Antes: `degrade_alfa` sobre a janela INTEIRA (titulo + miolo) + 2a camada no titulo + 3 caixas de botao com alfa. Agora so as faixas da moldura sao misturadas (titulo, 2 px de cada lado e base): ~15x menos pixels com blend numa janela 640x460.
- Opacidade ~185/256 -> 140 (com foco) e 112 (sem foco); ainda mais opaca que nada, menos que a barra de tarefas. Ajuste fino: `al` e `cb` em `janela()` (rdesk/src/main.rs).
- Botoes: contorno de 1 px; o realce com alfa so aparece no hover do fechar.
## Riscos
- Nao visto em tela nem compilado em i686 (cargo check no host).
