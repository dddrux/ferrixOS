# 20 — Fechamento
**Data:** 2026-12-16 · **Zip:** patch-20.zip · **Plano:** P20 (parte; sobra P20b em PLANO.md)

## Problema
Documentação defasada (README falava em "etapa 1", ESTADO listava como pendente o que já existe) e nenhuma conferência geral depois de 19 patches.
## Causa
Cada patch atualizou só a sua linha; ninguém revisou o conjunto. Parte do fechamento (medir fps/RAM, `make test`, imagem) exige o HP 2133, QEMU e toolchain do kernel, que não existem no ambiente do Claude.
## Solução — como funciona
Revisão e limpeza de documentação, sem mudar código: README reescrito; `docs/05-ESTADO.md` com a seção "Falta" atual; `docs/01-MAPA.md` e `06-ARQUIVOS.md` com USB/pendrive; `docs/04-BUILD-TESTE.md` com os comandos de teste certos (`--workspace` falha porque boot/kernel são no_std); `prompt.md` e `PLANO.md` (agora só continuações). O P20b registra o que sobrou para o hardware.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| README.md, PLANO.md, prompt.md | reescritos/atualizados |
| docs/01-MAPA.md, 04-BUILD-TESTE.md, 05-ESTADO.md, 06-ARQUIVOS.md | atualizados |
| docs/patches/INDEX.md, 20-fechamento.md | índice e este documento |
## Como testar
Cada crate: `cargo test -q --offline -p <crate>`; `make userland`; no PC com toolchain completa: `make -s 2>&1 | tail -20` e `make test 2>&1 | tail -15`.
## Testado de fato
Passaram no PC: kcore 105, knet 3, kwifi 9, tplink_wifi 8, hda2133 31, tg3_eth 6, viachrome9 38, gba 14, libferrix 2. `make userland` compila `rx.c`. `pkg/f3d` não tem testes próprios no PC (os de F3D estão em `kcore::f3d`). **Não rodado:** `make -s` (kernel completo), `make test` (QEMU), medições de fps/RAM/tamanho do kernel, imagem de release.
## Riscos e limites
O kernel completo ainda não foi compilado com o P19 (usb.rs/discos.rs só foram type-checados com stubs): o primeiro `make -s` pode mostrar erros, cole-os de volta. Não existe `docs/patches/08-*.md` (o P08 só tem linha no INDEX).
## Como reverter
Restaurar os arquivos de documentação do patch-19.
