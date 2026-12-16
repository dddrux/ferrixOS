# 05 — Troca de resolução sem artefato nem crash
**Data:** 2026-12-16 · **Zip:** patch-05.zip · **Plano:** P05 (removido de PLANO.md)

## Problema
Listras/ladrilhos no wallpaper e travamento ao trocar a resolução em Configurações > Tela.
## Causa
- `apply_res` mantinha a área suja antiga (`dx0..dy1`); `damage()` faz união, então `render()` podia escrever além da tela nova.
- `mmap` sem checagem de erro; falha na consulta deixava as dimensões antigas com o modo novo.
- Console do kernel mantinha o cursor do tamanho antigo (índice fora de `cells`).
- Hipótese (não confirmada): o VBIOS VIA usa passo de linha diferente do informado no modo, causando as listras. O bug da foto não foi reproduzido aqui.
## Solução — como funciona
- `mode_set()` (`wallpaper.c`): desmapeia, troca o modo, relê, remapeia; em falha volta ao anterior; zera a área suja, reencaixa janelas, refaz o wallpaper.
- Confirmação: Manter (Enter) / Voltar (Esc); sem resposta em 15 s volta. Lógica em `userland/modo.h`.
- Kernel: `set_mode` valida na lista, volta ao modo anterior se a BIOS recusar, e usa o passo de linha do VBE 4F06 (também no boot). `FBIOPUT_VSCREENINFO` agora troca o modo.
## Arquivos
`userland/rx.c`, `userland/modo.h`, `pkg/openbox/src/{wallpaper,entrada}.c`, `kernel/src/{fb,fd}.rs`, `tests/modo_test.c`
## Como testar
`gcc -Wall -o /tmp/modo_test tests/modo_test.c && /tmp/modo_test`; `make userland && make -s`; no HP 2133, trocar entre todos os modos 20 vezes.
## Testado de fato
rx.c compila com gcc; modo_test passa. Kernel não compilado; nada testado em QEMU/hardware.
## Riscos e limites
A confirmação é do `rx`; um programa que use o ioctl direto não a tem.
## Como reverter
Restaurar os arquivos acima do zip anterior.
