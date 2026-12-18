# 55 — Interface 2.0
**Data:** 2026-12-18 · **Zip:** patch-55.zip (cumulativo sobre 51–54 nos arquivos tocados)

## Mudanças
- **Janelas:** cantos de 2 px arredondados (`wbord`, reta quando maximizada), título com degradê do acento, botões desenhados por linhas.
- **Cartões e botões:** `grp` (Configurações), abas do Gerenciador de Tarefas e amostras de cor de destaque com cantos cortados; barra lateral de Ajustes com item selecionado arredondado.
- **Barra de tarefas/menu/slider:** paleta nova (ver patch 54), largura dos botões dinâmica.
- **Tema claro (bugs reais, achados ao renderizar):**
  - `box()` mudava o fundo de referência do texto (`lf`) → números da calculadora e outros textos ficavam brancos sobre cinza claro; agora `box` preserva `lf`.
  - relógio da barra branco sobre barra clara; itens do menu/sidebar depois do selecionado e título da página Ajustes herdavam `lf=acc` (texto branco); agora `lf` é redefinido antes do texto.

## Arquivos
`userland/rx.c` (`box`), `pkg/openbox/src/desenho.c`, `pkg/openbox/src/entrada.c`, `pkg/configuracoes/src/config.c`, `pkg/tarefas/src/tarefas.c`.

## Testado de fato
`rx.c` compila e linka com as flags do Makefile (`gcc -m32 -static -nostdlib`, +strip). Além disso rodei o `rx` real (32 bits) no PC com um harness que simula as syscalls (fb 1024x768, mmap, ioctl) e salva o framebuffer: renderizei desktop, várias janelas, menu aberto, Ajustes, Tarefas, Arquivos, Notas, Calculadora e terminal, nos temas escuro e claro, e conferi as imagens. Janela maximizada mantém cantos retos. **Não rodei no QEMU/HP 2133** (mouse, teclado, animação, tempo real).

## Limites
Conteúdo interno de alguns apps (terminal, notas) mantém as cores antigas. Sem sombras de janela (exigiria ampliar o damage). Só ASCII na fonte nova (como no patch 04).

## Reverter
Restaurar os 5 arquivos do patch 54.
