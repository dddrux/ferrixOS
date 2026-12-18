# 00 — Fontes suavizadas por subpixel (estilo ClearType)
**Zip:** patch-00.zip

## Problema
Texto só com antialias cinza (alfa 8 bits); pedido: suavização como a do Windows.
## Solução
- `tools/mkfont.py` (precisa `pip install freetype-py`): rasteriza com FreeType em modo LCD (hinting só vertical, filtro Harmony). Atlas = 3 bytes por pixel (cobertura R,G,B), gama 0,8 como antes.
  - `fonte-ui.bin`: 95 avanços + por glifo `avanço*16*3` bytes (33.791 B). `fonte-mono.bin`: 95 glifos 8x16x3 (36.480 B).
- `userland/rx.c`: `gal()` mistura canal a canal (`abc()`); `uadv` usa `*48`, `gch` usa `*384`. Variável `lcd`: 1 = RGB (padrão), 2 = BGR, 0 = cinza (média dos 3 canais, mesma base).
- Fora do ASCII 32..126 e escala > 1 continuam no bitmap do kernel.
## Espaço
rx.elf 336.928 → 381.984 B; pacote FXDT 432 KiB de 448 KiB (mkimage aceitou).
## Testado de fato
`make userland` ok; imagem montada com mkimage (kernel antigo + rx novo) e iniciada no QEMU 8.2: login e desktop em 1280x720 com a fonte nova. Não testado no HP 2133.
## Riscos
Fringe de cor em painel BGR (use `lcd=2`) ou captura de tela. Glifos que invadem >1 px da célula são cortados.
## Reverter
`python3 tools/mkfont.py` antigo (cinza) + `gal/uadv/gch` anteriores.
## Pendente (não feito neste patch)
Tearing (page flip via Bochs DISPI no QEMU; vsync por TSC sem `yield` no HW) e modo 1280x720 forçado via DISPI: exigem mexer em `kernel/src/fb.rs`/`fd.rs`, que não consegui compilar aqui (sem rust-src).
