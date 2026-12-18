#!/usr/bin/env bash
# teste.sh - roda o Ferrix no QEMU numa janela redimensionavel (800x600 a 1280x720) com mouse absoluto.
# O QEMU avisa o tamanho da janela pelo EDID do VGA; o kernel (bochs.rs) e o desktop (rx) acompanham 1:1. O mouse do hospedeiro
# e o do Ferrix sao o mesmo (vmmouse, -machine vmport=on): sem captura, sem Ctrl+Alt+G.
# Uso: ./teste.sh [LARGURAxALTURA] [--ram MB] [--sem-kvm] [--sdl]     (padrao: 1280x720, 128 MB, KVM se houver)
set -euo pipefail
cd "$(dirname "$0")"
RES=1280x720; RAM=128; ACC="-accel kvm -accel tcg"; DISP=gtk
while [ $# -gt 0 ]; do
  case "$1" in
    [0-9]*x[0-9]*) RES=$1 ;;
    --ram) RAM=${2:?--ram precisa de um valor em MB}; shift ;;
    --sem-kvm) ACC="-accel tcg" ;;
    --sdl) DISP=sdl ;;
    -h|--help) sed -n '2,5p' "$0"; exit 0 ;;
    *) echo "argumento desconhecido: $1 (use --help)" >&2; exit 2 ;;
  esac
  shift
done
W=${RES%x*}; H=${RES#*x}
command -v qemu-system-i386 >/dev/null || { echo "qemu-system-i386 nao encontrado (Debian/Ubuntu: sudo apt install qemu-system-x86)" >&2; exit 1; }
if [ "$DISP" = gtk ] && ! qemu-system-i386 -display help 2>&1 | grep -qw gtk; then echo "aviso: este QEMU nao tem gtk; usando sdl" >&2; DISP=sdl; fi
[ "$DISP" = gtk ] && DOPT="gtk,zoom-to-fit=on,show-menubar=off" || DOPT="sdl"
echo ">> Ferrix no QEMU: ${W}x${H}, ${RAM} MB, display ${DISP} (arraste a borda para redimensionar, 800x600 a 1280x720; o mouse e livre)"
exec make run QDISP="$DOPT" QRAM="$RAM" QACC="$ACC" QVGA="VGA,edid=on,vgamem_mb=64,xres=$W,yres=$H" QEXTRA="-name Ferrix-teste"
