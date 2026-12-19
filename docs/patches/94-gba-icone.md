# 94 — Icone do GBA (recorte do PNG) no .desktop, menu Iniciar e Desktop
## O que mudou
- `tools/gba.png`: foto do GBA recortada (fundo branco removido, 256 px, alfa). Nova entrada `GBA` (id 19) em `tools/mkoxygen.py`; `tools/addicone.py GBA gba.png 48 32` acrescenta so ela ao `userland/oxygen.dat` sem o repo oxygen-icons (ids antigos nao mudam).
- `libferrix`: `oxygen_ids::GBA`, `N_ICONES=20`; `Icon=gba|mgba|gba-emulator` vira o icone novo; `desktop::GBA` (`GBA.desktop`, `Exec=gba`).
- `rdesk`: `GBA.desktop` em `/home/live/.apps` (acrescentado tambem em home antigo) e no Desktop (marca `3`; marcas `1`/`2` so ganham o que falta).
- `pkg/gba/rootfs/usr/share/icons/hicolor/{48x48,256x256}/apps/gba.png` (icone para o `gba.desktop` do pacote).
## Testar
`cargo test -q -p libferrix` (passa, 33). `make` e abrir o rdesk: Desktop e Iniciar. (VIS)
## Limites
rdesk nao compilado em i686 (sem target aqui). `Exec=gba` sem ROM so imprime o uso: a janela estilo mGBA (File/Emulation, Abrir ROM) ainda nao existe.
