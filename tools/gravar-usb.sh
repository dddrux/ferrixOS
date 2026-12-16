#!/bin/sh
# Grava out/ferrix.img no dispositivo indicado. APAGA o dispositivo inteiro.
# Tambem cria a particao ROMS (128 MiB, FAT16) no fim do pendrive.
[ -n "$1" ] || { echo "uso: sudo $0 /dev/sdX"; exit 2; }
[ -b "$1" ] || { echo "$1 nao e um dispositivo de bloco"; exit 2; }
[ -f out/ferrix.img ] || { echo "rode make antes"; exit 2; }
printf "Gravar o Ferrix em %s e APAGAR tudo nele? digite sim: " "$1"; read r; [ "$r" = sim ] || exit 1
dd if=out/ferrix.img of="$1" bs=1M conv=fsync status=progress && sync && python3 tools/esticar-home.py "$1" && R=$(python3 tools/criar-roms.py "$1") && { [ -z "$R" ] || { command -v mkfs.vfat >/dev/null || { echo "instale dosfstools (mkfs.vfat)"; exit 1; }; mkfs.vfat -I -F 16 -n ROMS --offset "${R% *}" "$1" 131072 >/dev/null; }; } && python3 tools/home.py "$1" semear tools/semente && python3 tools/home.py "$1" semear rons && { [ ! -f out/gba ] || python3 tools/home.py "$1" colocar out/gba; } && sync && echo "particao ROMS (FAT16, 128 MiB): coloque as ROMs .gba nela pelo PC" && echo "pronto (log persistente: tools/ler-log.sh $1)"
