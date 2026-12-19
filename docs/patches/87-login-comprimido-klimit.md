# 87 — Kernel estourava o KLIMIT: login.dat comprimido
**Data:** 2026-12-19

## Problema
`make` parava com `kernel + reserva de modulos = 634656 bytes passa de 585728`. O patch 86 (login v3) embutiu `userland/login.dat` (75 204 bytes) dentro do kernel via `pkg/lightdm/src/dm.rs`, 48 928 bytes acima do teto do modo padrao (KLIMIT 0x9F000).

## Solucao
- `tools/zlogin.py`: `login.dat` -> `userland/login.z` (PackBits, sem perdas, cabecalho u32 com o tamanho cru): 75 204 -> 20 378 bytes. `tools/mklogin.py` chama no fim.
- `dm.rs`: embute `login.z`; `login_dat()` descompacta uma vez no heap (Box::leak, cache em `LOGIN_P/LOGIN_N`); `blk(n)` le dali. Mesmos blocos, mesmo desenho.
- `login.dat` continua no repo como fonte (nao e mais embutido).
- Economia ~54,8 KB (kernel fica ~580 KB de 585 728; folga ~5 KiB). Se estourar de novo: `make ALTO=1` (ver patch 70) ou comprimir outros dados.

## Verificacao
Decodificador compilado no PC e comparado com `login.dat`: 22 blocos, bytes identicos. Kernel completo NAO compilado aqui (sem rust-src): rode `./teste.sh`; o `make` mostra `kernel: N de 585728 bytes (X KiB livres)`.
