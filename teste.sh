#!/usr/bin/env bash
# teste.sh - roda o Ferrix no QEMU numa janela redimensionavel (800x600 a 1280x720) com mouse absoluto.
# O QEMU avisa o tamanho da janela pelo EDID do VGA; o kernel (bochs.rs) e o desktop (rx) acompanham 1:1. O mouse do hospedeiro
# e o do Ferrix sao o mesmo (vmmouse, -machine vmport=on): sem captura, sem Ctrl+Alt+G.
# Som: HDA emulado (intel-hda + hda-duplex) com o 1o backend de audio do QEMU que existir (pipewire, pa, alsa, sdl); --sem-som desliga.
# Uso: ./teste.sh [LARGURAxALTURA] [--ram MB] [--sem-kvm] [--sdl] [--sem-som]     (padrao: 1280x720, 128 MB, KVM se houver)
set -euo pipefail
cd "$(dirname "$0")"
RES=1280x720; RAM=128; ACC="-accel kvm -accel tcg"; DISP=gtk; SOM=1
while [ $# -gt 0 ]; do
  case "$1" in
    [0-9]*x[0-9]*) RES=$1 ;;
    --ram) RAM=${2:?--ram precisa de um valor em MB}; shift ;;
    --sem-kvm) ACC="-accel tcg" ;;
    --sdl) DISP=sdl ;;
    --sem-som) SOM=0 ;;
    -h|--help) sed -n '2,6p' "$0"; exit 0 ;;
    *) echo "argumento desconhecido: $1 (use --help)" >&2; exit 2 ;;
  esac
  shift
done
W=${RES%x*}; H=${RES#*x}
command -v qemu-system-i386 >/dev/null || { echo "qemu-system-i386 nao encontrado (Debian/Ubuntu: sudo apt install qemu-system-x86)" >&2; exit 1; }
if [ "$DISP" = gtk ] && ! qemu-system-i386 -display help 2>&1 | grep -qw gtk; then echo "aviso: este QEMU nao tem gtk; usando sdl" >&2; DISP=sdl; fi
[ "$DISP" = gtk ] && DOPT="gtk,zoom-to-fit=on,show-menubar=off" || DOPT="sdl"
echo ">> Ferrix no QEMU: ${W}x${H}, ${RAM} MB, display ${DISP} (arraste a borda para redimensionar, 800x600 a 1280x720; o mouse e livre)"
QSOM=""
if [ "$SOM" = 1 ]; then
  AUD=""; for b in pipewire pa alsa sdl oss; do qemu-system-i386 -audiodev help 2>&1 | grep -qw "$b" && { AUD=$b; break; }; done
  if [ -n "$AUD" ]; then QSOM="-audiodev $AUD,id=snd0 -device intel-hda -device hda-duplex,audiodev=snd0"; echo ">> som: HDA emulado, backend $AUD (--sem-som desliga)"
  else echo "aviso: QEMU sem backend de audio; rodando sem som" >&2; fi
fi
exec make run QDISP="$DOPT" QRAM="$RAM" QACC="$ACC" QVGA="VGA,edid=on,vgamem_mb=64,xres=$W,yres=$H" QSOM="$QSOM" QEXTRA="-name Ferrix-teste"
