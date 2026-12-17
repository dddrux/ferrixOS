# 25 — uma unica particao
**Data:** 2026-12-16 · **Zip:** patch-25.zip (substitui o P24)
## Problema
O usuario quer so uma particao, com / e /home, sem ROMS.
## Solucao
MBR com uma entrada (HOME 0xDA, ativa), no Instalador, na imagem e nos scripts. O log FAT16 segue no setor 2048, fora da MBR (`klog::attach`; `tools/ler-log.sh` monta por offset). ROMs vao para o /home (`semear rons`).
## Como testar
`make -s`, `./install.sh`, `fdisk -l` (1 particao), boot, instalar, reiniciar.
## Testado de fato
`make userland`, `cargo test -p kcore`, sintaxe dos scripts. Kernel, mkimage e hardware NAO.
## Riscos e limites
BIOS do 2133 pode recusar boot USB com particao unica tipo 0xDA. O Windows nao le o pendrive. Regravar apaga tudo.
## Como reverter
Voltar os arquivos do zip.
