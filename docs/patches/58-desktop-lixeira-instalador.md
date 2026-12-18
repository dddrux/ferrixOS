# 58 — Area de trabalho: Lixeira e Instalador na grade
**Data:** 2026-12-17 · **Zip:** patch-58.zip (aplicar depois do 57)

## Problema
O icone do Instalador ficava fixo no canto superior direito, fora da grade; nao havia Lixeira na area de trabalho.
## Solucao
- Icones da area de trabalho: `ND=5` (janelas.c): Home, Terminal, Notas, Lixeira, Instalador. Mesmo arrastar/encaixe na grade (`snap`), selecao e duplo clique dos outros.
- Instalador so existe no live (`DOK(k)`: indice 4 depende de `ilive`); nao ocupa celula nem entra no encaixe quando ausente. Abre ou traz a janela existente (antigo clique de canto removido de entrada.c).
- Lixeira: icone desenhado por codigo (`dtrash`); duplo clique abre o Rnemo ja na lixeira (`fm_gop(f,9)`). Funcao `dopen(k)` em entrada.c concentra os duplos cliques.
## Arquivos
janelas.c (tabela, `dtrash`), wallpaper.c (desenho, guarda/volta posicoes), desenho.c (`snap`), entrada.c (clique, `dopen`).
## Testado de fato
rx.c compila (gcc -m32). Nao rodado no QEMU. Lixeira nao muda o desenho quando cheia (limite).
## Como reverter
Voltar os 4 arquivos do patch 57.
