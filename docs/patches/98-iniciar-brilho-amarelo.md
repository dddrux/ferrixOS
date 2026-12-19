# 98 — Botao Iniciar: brilho amarelo no hover (sem o quadrado translucido)
`Tela::brilho(cx, cy, r, cor, forca)` (brilho circular, queda quadratica) em `libferrix/src/tela.rs`; `rdesk::painel` troca o quadrado branco por brilho amarelo (0xffd24a) de raio 30 sob o logo: 190 no hover, 235 com o menu aberto, preso a barra.
Testar: `make` e passar o mouse no Iniciar. cargo check do rdesk ok com cfg trocado; nao compilado em i686. (VIS)
