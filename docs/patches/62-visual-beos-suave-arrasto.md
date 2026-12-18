# 62 — visual: sem sublinhados azuis, Personalizar, cantos suaves, arrasto rapido, icones BeOS

- `pkg/tarefas`: removido o sublinhado azul da aba ativa. `desenho.c draw_panel`: realce de janela aberta e opcional (padrao: sem).
- Ajustes > Personalizar (pagina 12, opcoes `forma`, `barra_cor`, `jan_real` em `config.c`): cantos (retos/cortados/redondos/suaves), cor da barra, realce na barra.
- `rx.c rbox`: modo 3 = cantos com antialiasing (raio 3, tabela `rq`); e o padrao.
- Arrasto de janela (`entrada.c dcap/dend`, `wallpaper.c dpaste`): a janela vira bitmap em cache durante o arrasto e so e colada (sem redesenhar o conteudo, sem vsync).
- Icones: `tools/mkicons.py <pasta>` agora usa o tema BeOS R5 (aliases em `ALIAS`; tamanhos ausentes sao reduzidos de um maior).
- Limpeza: removidos `userland/lago.565`, `userland/wall.bin` (orfaos), `tools/semente/wallpaper.png`, `tools/imgtest`, `untrack-azip.sh`.
