# 16 — Abrir com (associações por extensão)
**Data:** 2026-12-16 · **Plano:** P16 (parte "Abrir com"; o tema/menu Iniciar ficou em P16b)

## Problema
Duplo clique em qualquer arquivo abria as Notas (um `.gba` virava texto) e não havia como escolher outro programa.
## Solução
- Clique direito num arquivo > **Abrir com ▸** (submenu): apps que aceitam a extensão (padrão primeiro; Notas sempre no fim, "como texto"), uma linha `Sempre: <app>` por app grava a associação.
- Duplo clique/Enter/Abrir usam a associação: usuário > sistema > padrão embutido. Apps: `notas`, `gba` (`.gba`, `.agb`), `papel` (Papel de parede, só `.ppm` P6 255, máx. 8 MB: copia para `/home/live/wallpaper.ppm`, reaplica e dá `sync`).
- Arquivos: `/etc/abrir-com` (sistema, opcional) e `/home/live/.config/abrir-com` (usuário). Formato: uma linha `ext=app`, `#` comenta, extensão sem ponto e em minúsculas, sem espaços ao redor do `=`. Linha inválida é ignorada.
- Pasta ou nada selecionado: o submenu mostra "(selecione um arquivo)". Sem extensão: só Notas, sem "Sempre".
## Arquivos
`pkg/arquivos/src/assoc.h` (lógica pura) · `pkg/arquivos/src/abrircom.c` (E/S e janelas) · `arquivos.c` (`fm_open` → `ac_go`) · `pkg/openbox/src/janelas.c` (`m_ow`, item no `m_file`) · `entrada.c` (`ac_prep` ao clicar, ações 160–179) · `userland/rx.c` (include) · `tests/assoc_test.c`.
## Como testar
PC: `gcc -o /tmp/assoc_test tests/assoc_test.c && /tmp/assoc_test` (imprime `ok`). Sistema: `make userland && make run`; Arquivos, clique direito num `.gba`/`.txt`/`.ppm`; "Sempre: Notas" em `.gba`, feche e reabra: `cat /home/live/.config/abrir-com`.
## Riscos / limites
Só existem 3 apps; JPG/PNG só abrem como texto (sem visualizador, vai para P16b). Ações do menu 160–179 reservadas (wifi começa em 200). Tabela com no máx. 24 entradas por arquivo (1 KiB lido). Associação some se o `sync` falhar (status "NAO salva").
## Como reverter
Remover `abrircom.c`/`assoc.h`, o include no `rx.c`, o item "Abrir com" de `m_file`, `ac_prep` em `entrada.c` e restaurar `fm_open` (`pend=t; add_win(T_NOTES);`).
## Verificado
Testes no PC da parte pura (15 verificações). `userland/rx.c` compila sem avisos de declaração implícita. **Não verificado:** o menu e o duplo clique no QEMU/2133 (sem automação de mouse), kernel não recompilado (não mudou).
