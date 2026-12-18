# 53 — Logo "Ferrix" em Configurações > Sobre
**Data:** 2026-12-17 · **Zip:** patch-53.zip

## Mudança
A página Sobre mostrava "Ferrix" na fonte bitmap escala 4. Agora mostra o nome do logo (ferrixos_logo_azul.svg) em azul #1D6FEB, sem o hexágono com F e sem o "OS".

## Como funciona
- `tools/mklogo.py` rasteriza "Ferrix" (Liberation Sans Bold 56 px, equivalente métrico da Helvetica do SVG, letter-spacing -1, supersampling 4x) em `userland/logo.bin`: w u16, h u16, alfa 8 bits (148x43, 6 368 B).
- `rx.c`: `.incbin` do `logo.bin` (símbolo `flogo`).
- `config.c`: `logo_draw(x,y)` mistura o alfa com `ab()` respeitando o clip; a página Sobre centraliza o logo na área à direita da barra lateral (y = cy+34).

## Arquivos
`tools/mklogo.py`, `userland/logo.bin`, `userland/rx.c`, `pkg/configuracoes/src/config.c`.

## Testar
`make userland && make -s 2>&1 | tail -20`; Configurações > Sobre: nome azul centralizado, sem sobrepor "Nome do dispositivo". Conferir nos temas claro e escuro.

## Testado de fato
`rx.c` passa em `gcc -m32 -fsyntax-only`. Não rodei a GUI. rx.elf cresce ~6 KB (FXDT tem pouca folga: se `mkimage` reclamar, é isso).

## Reverter
Voltar a linha `text(px,cy+44,"Ferrix",acc,-1,4)` e remover `logo_draw`, o `.incbin` e `logo.bin`.
