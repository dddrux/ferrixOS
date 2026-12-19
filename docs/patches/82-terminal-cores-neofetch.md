# 82 — Terminal gráfico: cores ANSI, blocos e largura (neofetch)
**Data:** 2026-12-19 · **Zip:** patch-82.zip

## Problema
`neofetch` no terminal do rdesk saía feio: tudo em uma cor só, a paleta de cores (`█`) virava `???` e a janela de 600 px (73 colunas) quebrava as linhas do logo (logo 42 col + info).
## Causa
`pkg/app-terminal` (`Term::escrever`) descartava toda sequência `ESC[...m`, trocava qualquer UTF-8 que não fosse `U+00C0..FF` por `?` e a janela padrão era estreita. O kernel já entrega o texto cru (com ESC) pela syscall 503.
## Solução — como funciona
- `Term` guarda um atributo de cor por caractere (`a`, paralelo a `l`). Parser de `ESC[` acumula parâmetros e em `m` aplica SGR: 0 reset, 1 negrito (= brilhante), 22, 30-37, 90-97, 39. Outras sequências (`K`, `H`, 38;5;n…) são ignoradas sem lixo.
- Atributo: 0 = cor padrão, 1..=16 = `PAL[atr-1]` (paleta ANSI 8+8).
- UTF-8 de 3 bytes (`E2 xx yy`): `U+2580..259F` viram glifos internos `G_CHEIO/G_CIMA/G_BAIXO` (bytes 1-3, desenhados como retângulos 8×16 / 8×8); `U+2500..257F` viram `- | +`; o resto vira `?`.
- `janela()` agora chama `f(texto, cores, tipo)`; `desenhar` pinta trechos de mesma cor e os glifos de bloco.
- Prompt/entrada/Tab não herdam cor (`sgr_zera` em `ecoa`/`completa`/fim de `rodar`).
- Janela padrão do terminal: 840×420 (103 colunas), cabe o neofetch inteiro (o rdesk limita ao tamanho da tela).
## Arquivos
| Arquivo | O que mudou |
|---|---|
| pkg/app-terminal/src/lib.rs | SGR, UTF-8 3 bytes, glifos, `PAL`, desenho colorido, tamanho 840×420, testes `cores_e_blocos` e `neofetch_cabe` |
## Como testar
`cargo test -q -p app-terminal` (8 testes). No Ferrix: `make` e abrir Terminal (Ctrl+Alt+T) → `neofetch`.
## Testado de fato
Lógica (`Term`) testada no PC. A parte gráfica (`cfg(target_arch="x86")`) só foi type-checada num crate com stubs de `libferrix`; NÃO compilada em i686 nem vista na tela.
## Riscos e limites
Sem cursor/`ESC[H`/fundo colorido/256 cores. Janela mais estreita que 98 colunas ainda quebra as linhas do neofetch.
## Como reverter
Restaurar `pkg/app-terminal/src/lib.rs` da versão anterior.
