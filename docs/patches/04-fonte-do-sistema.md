# 04 — Fonte do sistema
**Data:** 2026-12-16 · **Zip:** patch-04.zip · **Plano:** P04 (removido de PLANO.md)

## Problema
Toda a UI e o terminal usavam a fonte bitmap 8x16 do kernel (sem antialias, largura fixa).

## Solução — como funciona
- `tools/mkfont.py` (Pillow/FreeType) rasteriza fontes livres em atlas de **alfa 8 bits**, ASCII 32..126, celula de 16 linhas, linha de base na linha 12:
  - `userland/fonte-ui.bin`: 95 bytes de avanço + para cada glifo `avanço*16` bytes (UI, largura variável). Padrão: Inter Regular 13 px.
  - `userland/fonte-mono.bin`: 95 glifos 8x16 (terminal, notas). Padrão: DejaVu Sans Mono 13 px.
  - Alfa com leve gama (0,8) para não afinar em fundo escuro. Para trocar de fonte: `python3 tools/mkfont.py UI.ttf TAM MONO.ttf TAM` (coloque os `.ttf` em `tools/fontes/`) e rode `make userland`.
- `userland/rx.c`: os atlas entram por `.incbin`. `gal()` mistura o glifo no `scn` (`ab()` = lerp por canal), respeitando o clip. `gch()` (grade de caracteres: terminal, notas, botões da janela) usa o atlas mono; `text()` usa o UI com avanço proporcional; `txw(str)` devolve a largura em pixels.
- **Caracteres fora de 32..126 e texto com escala s>1** (relógio grande etc.) continuam na fonte bitmap do kernel (largura 8 por escala), então nada some.
- Larguras que eram `8*strlen` viraram `txw()`: botões e abas (calc, config, tarefas), linha de status das notas, menu de contexto, relógio da barra, rótulos de ícones e a mensagem de desligamento.

## Arquivos
`tools/mkfont.py`, `userland/fonte-ui.bin`, `userland/fonte-mono.bin`, `userland/rx.c`, `pkg/{calculadora,configuracoes,notas,tarefas}`, `pkg/openbox/src/{entrada,desenho,wallpaper}.c`, `kcore/src/datapack.rs` (FXDT movido p/ LBA 1152, 448 KiB: o rx subiu para ~262 KB), docs.

## Como testar
`make userland && make -s 2>&1 | tail -20`. Visual: janelas, menu Iniciar, Configurações, Tarefas, calculadora e terminal com a fonte nova, sem textos cortados ou sobrepostos. Prévia offline dos atlas: gere com `mkfont.py` e confira o PNG (usado aqui).

## Testado de fato
`rx.c` compila (`gcc -m32`, sem erros); atlas gerados e conferidos numa prévia em PNG (blend igual ao do rx); `cargo test -p kcore` (62). **Não rodei a GUI** (sem QEMU/hardware): alinhamentos podem pedir ajuste fino.

## Riscos e limites
Só ASCII ganha a fonte nova (acentos caem no bitmap antigo). Pontos que ainda assumem 8 px por caractere fora do terminal podem ter escapado (me mande foto). Desenho com alfa é mais lento que o bitmap: texto grande (janelas cheias de texto) pesa no C7; se travar, voltar `text()` ao bitmap.

## Como reverter
Restaurar `gch`/`text` do `rx.c` anterior e os `8*len` das chamadas; apagar os `.bin`.
