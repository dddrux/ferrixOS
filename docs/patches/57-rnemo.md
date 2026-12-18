# 57 — Rnemo: gerenciador de arquivos com layout do Nemo
**Data:** 2026-12-17 · **Zip:** patch-57.zip

## Problema
O app Arquivos era uma lista simples com 5 atalhos fixos; o pedido foi um visual/layout como o do Nemo.
## Causa
Só camada visual: `dfiles` (desenho), cliques em `cliques.c`, teclas em `apps.c`. A lógica (copiar, lixeira, histórico, ordenar) ja estava pronta e foi mantida.
## Solução — como funciona
- Janela (client): barra de menus (Arquivo, Editar, Ver, Ir) · barra de ferramentas (voltar, avancar, acima, pessoal, caminho em migalhas clicaveis, botoes grade/lista) · sidebar por secoes (Meu computador / Dispositivos) · area de itens · status.
- Itens em grade de icones grandes (pasta azul, pagina com extensao, nome em ate 2 linhas) ou lista com cabecalho clicavel (Nome/Tamanho/Tipo ordena). `Fm.view` 0 grade, 1 lista; `Fm.cols/vr` guardam colunas/linhas visiveis (`fm_geo`).
- Sidebar: pastas Desktop/Documents/Music/Pictures/Videos/Downloads do home sao criadas no 1o clique se faltarem (plano de docs/06-ARQUIVOS.md §1).
- Menus novos usam as acoes 181..194 (`menu_act` aceita 150..159 e 180..199); 150..158 reaproveitadas.
- Teclas: setas movem na grade, Ctrl+1 grade, Ctrl+2 lista. Roda rola 1 linha (grade) ou 3 (lista).
- Logica pura testavel em `fmlogic.h`: `fm_split`, `fm_cols`, `fm_clamp`, `fm_follow`, `fm_cellidx`, `fm_kind`.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| pkg/arquivos/src/arquivos.c | `dfiles` novo + menus, sidebar, migalhas, `fm_click`, `fm_hit`, `fm_nav` |
| pkg/arquivos/src/fmlogic.h | geometria pura (acima) |
| pkg/calculadora/src/calc.c | struct `Fm`: `view,cols,vr` |
| pkg/openbox/src/cliques.c | clique -> `fm_click`; roda -> `fm_wheel` |
| pkg/openbox/src/entrada.c | botao direito usa `fm_hit`; tamanho minimo 480x300; faixa de acoes 180..199 |
| pkg/openbox/src/apps.c | titulo "Rnemo", tamanho inicial 700x430, teclas de grade |
| pkg/arquivos/FPKINFO, tests/fmlogic_test.c | descricao; testes novos |
## Como testar
`gcc -o /tmp/t tests/fmlogic_test.c && /tmp/t` · `make userland` · `make run` e abrir Arquivos.
## Testado de fato
Testes de logica pura passam; rx.c compila (gcc -m32). NAO rodado no QEMU/HP 2133: conferir visual (inclusive tema claro).
## Riscos e limites
Sem "espaco livre" no status (nao ha statfs). Sem zoom, sem Favoritos/Ajuda/Rede. Menu/sidebar em ASCII (sem acentos, como o resto da UI). Migalhas: ate 24 niveis.
## Como reverter
Desfazer os arquivos da tabela (zip do patch 56).
