# 56 — Menu de contexto não acende o botão Menu
**Data:** 2026-12-18 · **Zip:** patch-56.zip

## Problema
Botão direito na barra (menu "Gerenciador de Tarefas") deixava o botão Menu (Iniciar) destacado, como se o menu Iniciar estivesse aberto.

## Causa
`draw_panel` destacava o botão com `menu_open` (qualquer menu aberto), e os menus de contexto (barra, título de janela, área de trabalho, wifi) usam o mesmo estado.

## Solução
`janelas.c`: novo `menu_start`. `open_menu_w` (entrada.c) o define como `it==m_root && y<0`, isto é, só o menu raiz ancorado à barra (botão Menu e Alt+F1). `desenho.c`: destaque só se `menu_open&&menu_start`. O menu raiz aberto por clique direito na área de trabalho (y>=0) também não acende o botão.

## Arquivos
`pkg/openbox/src/janelas.c`, `pkg/openbox/src/entrada.c`, `pkg/openbox/src/desenho.c`.

## Testado de fato
Compila e linka (flags do Makefile). No harness de render (rx real no PC, framebuffer salvo): cor do botão Menu = neutra com menu da barra, neutra com menu da área de trabalho, neutra sem menu, e acento com o menu Iniciar. Sem QEMU/hardware.

## Reverter
Remover `menu_start` e voltar `menu_open?acc:...` em `draw_panel`.
