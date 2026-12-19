# 90 — Login: papel de parede, moldura igual a do rdesk, sem barra inferior
**Data:** 2026-12-19

## Problema
O login mostrava so o azul de reserva: `uland::foto()` procurava o JPEG dentro do `rx` (C), que foi removido. A janela nao tinha os botoes de legenda do rdesk e havia uma barra inferior.

## Solucao
- `Makefile`: `userland/wall.jpg` (118 KB) entra no pacote de dados da imagem (`@wall.jpg=...`); cabe em `kcore::datapack` (rdesk 163 KB + firmwares ~60 KB + foto < 384 KB). Nada disso vai para dentro do kernel.
- `kernel/src/uland.rs`: `foto()` le `wall.jpg` do pacote (e cai no JPEG do `rx` antigo, se existir).
- `pkg/lightdm/src/dm.rs`: barra inferior removida (dica, relogio, botao de desligar); janela com a moldura completa do rdesk: titulo de vidro + minimizar/maximizar/fechar (`botao_vidro` portado: mesmas larguras 26/26/40, altura 18, icones brancos com sombra), sem sombra externa. Minimizar/maximizar nao fazem nada; **fechar desliga** (substitui o botao de desligar). Papel de parede sem escurecer.

## Verificacao
`dm.rs` compilado e executado no PC com a `wall.jpg` real decodificada por `kcore::image` (prévia conferida). Kernel/imagem completos NAO compilados aqui: rode `./teste.sh`; se a foto nao aparecer, `make` precisa ter incluido `@wall.jpg` (mkimage lista "N item(ns) de dados").
