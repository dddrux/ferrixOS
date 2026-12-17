#!/usr/bin/env bash
# Roda o Ferrix no QEMU em 1280x720 (o kernel escolhe esse modo quando o BIOS de video e o do QEMU).
# Usa `make run`: builda, estica a imagem, cria o HOME e coloca gba, xrandr, f3ddemo e as ROMs (rons/) antes de abrir o QEMU.
set -euo pipefail
cd "$(dirname "$0")/.."
exec make run
