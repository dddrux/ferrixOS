# 09 — Jogos sem lag na janela do rx
**Data:** 2026-12-16 · **Zip:** patch-09.zip (sobre 05 e 06) · **Plano:** P09 (removido de PLANO.md), feito antes de P07/P08

## Problema
GBA lagando na janela. Por pedido do usuário, sem tela cheia exclusiva.
## Causa
Teto de ~20 quadros/s no modo janela; rx recompunha a janela inteira a cada volta, mesmo com quadro igual, e esperava vsync.
## Solução — como funciona
- `userland/quadro.h`: compara o quadro novo com o anterior e marca só as linhas que mudaram.
- `render_jogo()`: janela do jogo no topo e área suja dentro dela -> desenha só o jogo, sem wallpaper/ícones/barra e sem vsync.
- mGBA: até ~30 quadros/s na janela (15 quando muito atrasado).
## Arquivos
userland/{rx.c,quadro.h}, pkg/openbox/src/{gerente,entrada,wallpaper}.c, pkg/mgba/src/ferrix.c, tests/quadro_test.c
## Como testar
`make userland && make gba-bin && make run`. Medir com `/tmp/gba.fps`.
## Testado de fato
quadro_test passa; rx.c e gba compilam. FPS e atraso não medidos.
## Riscos e limites
Pode haver tearing. Se o C7 não der conta de emular, o FPS continua baixo. Janela superposta ou menu aberto usam o caminho completo. Do plano original ficaram de fora: modo exclusivo e superfície compartilhada (segue /tmp/gba.fb).
## Como reverter
Restaurar os arquivos do patch-06.
