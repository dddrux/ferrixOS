#!/usr/bin/env bash
# Ferrix: escolhe o pendrive, builda o projeto e grava a imagem bootavel (live boot, BIOS/CSM). APAGA o pendrive inteiro.
# Uso: ./install.sh                 (menu de pendrives)      ./install.sh /dev/sdX      (direto)
#      ./install.sh --sem-build ..  (usa out/ferrix.img)     ./install.sh --teste ARQ   (grava num arquivo, para testar)
set -euo pipefail
cd "$(dirname "$0")"
BUILD=1; TESTE=0; DEV=""
for a in "$@"; do case "$a" in --sem-build) BUILD=0;; --teste) TESTE=1;; -h|--help) sed -n 2,4p "$0"; exit 0;; *) DEV="$a";; esac; done
[ "$TESTE" -eq 1 ] || DEV="${DEV:-/dev/sdb}"   # padrao: /dev/sdb
die() { echo "erro: $*" >&2; exit 1; }
SUDO=""; [ "$(id -u)" -eq 0 ] || SUDO="sudo"

if [ "$BUILD" -eq 1 ]; then
  for c in cargo rustc ld objcopy make; do command -v "$c" >/dev/null || die "falta '$c' (precisa de rust 1.75+ com rust-src, binutils e make)"; done
  echo "==> compilando o Ferrix"
  [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_USER:-}" ] && echo "aviso: rode sem sudo; o script pede sudo so na hora de gravar"
  make -s all gba-bin f3d || die "o build falhou (confira: rustup component add rust-src; use rustc 1.75+ ou nightly)"
  [ -n "${FERRIX_NO_PUSH:-}" ] || tools/publicar.sh --sem-build || echo "aviso: nao consegui atualizar o repositorio (FERRIX_NO_PUSH=1 desliga)"
fi
IMG=out/ferrix.img; [ -f "$IMG" ] || die "$IMG nao existe (rode sem --sem-build)"
SIZE=$(stat -c %s "$IMG")

if [ "$TESTE" -eq 1 ]; then
  [ -n "$DEV" ] || die "--teste precisa de um arquivo de destino"
  dd if="$IMG" of="$DEV" bs=1M conv=fsync status=none; cmp -n "$SIZE" "$IMG" "$DEV" && echo "ok: imagem gravada em $DEV (modo teste)"; exit 0
fi

# discos removiveis/USB, menos o disco do sistema
ROOTDISK=$(lsblk -no PKNAME "$(findmnt -no SOURCE / 2>/dev/null || echo /dev/null)" 2>/dev/null | head -1 || true)
mapfile -t LIST < <(lsblk -dpno NAME,SIZE,MODEL,TRAN,RM,TYPE | awk -v r="/dev/$ROOTDISK" '$NF=="disk" && $1!=r && ($(NF-1)=="1" || $0 ~ /usb/) {print}')
if [ -z "$DEV" ]; then
  [ "${#LIST[@]}" -gt 0 ] || die "nenhum pendrive encontrado (conecte e rode de novo, ou passe /dev/sdX)"
  echo "Pendrives encontrados:"; for i in "${!LIST[@]}"; do echo "  $((i+1))) ${LIST[$i]}"; done
  if [ "${#LIST[@]}" -eq 1 ]; then n=1; else read -rp "Numero do pendrive: " n; fi
  [[ "$n" =~ ^[0-9]+$ ]] && [ "$n" -ge 1 ] && [ "$n" -le "${#LIST[@]}" ] || die "escolha invalida"
  DEV=$(echo "${LIST[$((n-1))]}" | awk '{print $1}')
fi
[ -b "$DEV" ] || die "$DEV nao e um dispositivo de bloco"
[ "$DEV" != "/dev/$ROOTDISK" ] || die "$DEV e o disco do sistema; recusado"
case "$DEV" in *[0-9]) [[ "$DEV" == /dev/nvme* || "$DEV" == /dev/mmcblk* ]] || die "use o disco inteiro (ex.: /dev/sdb), nao uma particao";; esac
echo; lsblk -po NAME,SIZE,MODEL,FSTYPE,MOUNTPOINT "$DEV"
echo "Gravando em $DEV (apaga tudo)..."

lsblk -lnpo NAME,MOUNTPOINT "$DEV" | awk '$2!=""{print $1}' | xargs -r $SUDO umount
echo "==> gravando"
$SUDO dd if="$IMG" of="$DEV" bs=1M conv=fsync status=progress
$SUDO sync
echo "==> verificando"
$SUDO cmp -n "$SIZE" "$IMG" "$DEV" || die "a verificacao falhou: grave de novo (ou troque o pendrive)"
echo "==> criando HOME esticado e particao ROMS (FAT16, 128 MiB)"
$SUDO env FERRIX_DISCO_MIB="${FERRIX_DISCO_MIB:-}" python3 tools/esticar-home.py "$DEV" || die "nao consegui esticar o HOME"
R=$($SUDO python3 tools/criar-roms.py "$DEV") || die "nao consegui criar a particao ROMS"
if [ -n "$R" ]; then
  command -v mkfs.vfat >/dev/null || die "instale dosfstools (mkfs.vfat)"
  $SUDO partprobe "$DEV" 2>/dev/null || true; command -v udevadm >/dev/null && $SUDO udevadm settle || sleep 2
  RP=$(lsblk -lnpo NAME,START "$DEV" | awk -v s="${R% *}" '$2==s{print $1}' | head -1)
  [ -b "$RP" ] || die "nao achei a particao ROMS (setor ${R% *}) em $DEV"
  $SUDO mkfs.vfat -F 16 -n ROMS "$RP" >/dev/null || die "mkfs.vfat falhou em $RP"
fi
$SUDO python3 tools/home.py "$DEV" semear tools/semente
$SUDO python3 tools/home.py "$DEV" semear rons
if [ -f out/gba ]; then $SUDO python3 tools/home.py "$DEV" colocar out/gba; else echo "aviso: out/gba nao existe (rode make pkg-gba); o menu GBA nao abrira jogos"; fi
if [ -f out/f3ddemo ]; then $SUDO python3 tools/home.py "$DEV" colocar out/f3ddemo; else echo "aviso: out/f3ddemo nao existe (rode make f3d)"; fi
if [ -f out/xrandr ]; then $SUDO python3 tools/home.py "$DEV" colocar out/xrandr; else echo "aviso: out/xrandr nao existe (rode make xrandr)"; fi
$SUDO sync
$SUDO partprobe "$DEV" 2>/dev/null || true
echo "ROMS: monte a particao ROMS no PC e copie os .gba nela"
echo "pronto. Dê boot pelo pendrive em modo BIOS/Legacy (CSM). No HP 2133: F9 e escolha o USB."
echo "Log persistente: o pendrive tem a particao FERRIXLOG (FAT16) com FERRIX.LOG; depois de testar, leia com: tools/ler-log.sh $DEV"
