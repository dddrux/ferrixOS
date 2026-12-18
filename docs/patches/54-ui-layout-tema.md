# 54 — Layout da barra/janelas e repaginada da UI (tema claro corrigido)
**Data:** 2026-12-18 · **Zip:** patch-54.zip

## Problemas (foto do HP 2133)
- Barra de tarefas: botões fixos de 120 px (passo 124) invadiam a bandeja (wifi/volume/relógio) com 5 janelas; título cortado por nº de caracteres (`scpy`), que não vale com fonte proporcional.
- Título de janela também cortado por caracteres (`(w-90)/8`).
- Tema claro: texto branco sobre barra de título inativa cinza média (ilegível); no menu, itens depois do selecionado ficavam brancos sobre fundo claro (`lf` ficava = acc).

## Solução
- `rx.c`: `tfit()` (trunca por pixels, com "..."), `mix()` (interpola cores), `rbox()` (cantos cortados). `th()` ganhou tabela dark→light para a nova paleta (7 cores); `fcol()` agora escolhe texto escuro/branco pela luminância do fundo realmente pintado (antes: lista fixa de cores).
- `desenho.c`: `pb_w()` calcula a largura dos botões da barra (48..150 px) para caber entre o lançador (x=164) e a bandeja (W-140); `draw_panel` usa-a e `entrada.c` usa a mesma função no clique. Janelas: barra de título com degradê do acento, borda escurecida, inativa neutra; botões minimizar/maximizar/fechar desenhados por linhas (sem depender de glifo), fechar vermelho só na janela ativa. Barra: fundo mais escuro, linha superior, botões de cantos cortados, sublinhado de acento nas janelas visíveis não focadas, minimizadas apagadas. Menu e slider de volume na mesma paleta, seleção com cantos cortados; `lf` redefinido nos itens não selecionados (bug do tema claro).
- `config.c`: `abtn` (botões) com borda e cantos cortados.

Paleta escura nova: barra 1e232b · botão 2d343f · linha 3a424f · menu 252a33 · borda de menu 434c5a · título inativo 3a404a · borda inativa 14181e.

## Arquivos
`userland/rx.c`, `pkg/openbox/src/desenho.c`, `pkg/openbox/src/entrada.c`, `pkg/configuracoes/src/config.c`. (Cumulativo: inclui os patches 52 e 53 nesses arquivos.)

## Testar
`make userland && make -s 2>&1 | tail -20`. Abrir 8+ janelas: botões encolhem e "..." no título, sem tocar no wifi/volume/relógio. Alternar tema (Configurações > Aparência): título inativo, barra, menu Iniciar (passar o mouse nos itens) e slider legíveis.

## Testado de fato
`rx.c` compila (`gcc -m32 -fsyntax-only`). **Não rodei a GUI**: confira alinhamento dos glifos de min/max/fechar e a cor do degradê.

## Limites
Janelas internas (Tarefas, Arquivos, Notas, terminal) mantêm as cores antigas, só a moldura/barra/menus mudaram. Em tema claro o texto de listas dentro de janelas ainda depende do último `fill` antes do `text`.

## Reverter
Restaurar os 4 arquivos do patch anterior.
