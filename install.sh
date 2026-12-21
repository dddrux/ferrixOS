#!/usr/bin/env bash
# Ferrix: escolhe o pendrive, builda o projeto e grava a imagem bootavel (live boot, BIOS/CSM). APAGA o pendrive inteiro.
# Uso: ./install.sh                 (menu de pendrives)      ./install.sh /dev/sdX      (direto)
#      ./install.sh --sem-build ..  (usa out/ferrix.img)     ./install.sh --teste ARQ   (grava num arquivo, para testar)
set -euo pipefail
cd "$(dirname "$0")"
BUILD=1; TESTE=0; DEV=""
for a in "$@"; do case "$a" in --sem-build) BUILD=0;; --teste) TESTE=1;; -h|--help) sed -n 2,4p "$0"; exit 0;; *) DEV="$a";; esac; done
[ "$TESTE" -eq 1 ] || DEV="${DEV:-/dev/sdb}"   # padrao: /dev/sdb
die() { printf '\n  ERRO: %s\n' "$*" >&2; [ ! -s "${LOG:-}" ] || { echo "  ultimas linhas ($LOG):" >&2; tail -15 "$LOG" >&2; }; exit 1; }
mkdir -p out; LOG=out/install.log; : > "$LOG"
passo() { printf '  [%s] %-34s' "$1" "$2"; }
feito() { echo "ok${1:+  ($1)}"; }
SUDO=""; [ "$(id -u)" -eq 0 ] || SUDO="sudo"

if [ "$BUILD" -eq 1 ]; then
  for c in cargo rustc ld objcopy make; do command -v "$c" >/dev/null || die "falta '$c' (precisa de rust 1.75+ com rust-src, binutils e make)"; done
  [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_USER:-}" ] && echo "aviso: rode sem sudo; o script pede sudo so na hora de gravar"
  passo 1/4 "Compilando o Ferrix"
  make -s all gba-bin j2me-bin xrandr neofetch cmds >>"$LOG" 2>&1 || die "o build falhou (confira: rustup component add rust-src)"
  feito "$(grep -o 'kernel: .*livres)' "$LOG" | tail -1)"
  if [ -z "${FERRIX_NO_PUSH:-}" ]; then
    passo 1/4 "Publicando no repositorio"
    if tools/publicar.sh --sem-build >>"$LOG" 2>&1; then feito; else echo "falhou (ver $LOG)"; fi
  fi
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
echo; lsblk -po NAME,SIZE,MODEL,FSTYPE,LABEL,MOUNTPOINT "$DEV"
echo; echo "  Gravando em $DEV"
for c in mkfs.vfat mcopy; do command -v $c >/dev/null || die "falta $c: sudo apt install dosfstools mtools"; done
$SUDO -v 2>/dev/null || true
lsblk -lnpo NAME,MOUNTPOINT "$DEV" | awk '$2!=""{print $1}' | xargs -r $SUDO umount
# pendrive no formato antigo (particoes HOME/ROMS): copia os arquivos antes de apagar
BK=""
if $SUDO head -c 512 "$DEV" | python3 -c 'import sys;m=sys.stdin.buffer.read(512);sys.exit(0 if any(m[450+16*i]==0xDA for i in range(4)) else 1)'; then
  BK="out/backup-$(date +%Y%m%d-%H%M%S)"; passo 2/4 "Salvando arquivos antigos"
  $SUDO python3 tools/home.py "$DEV" extrair "$BK" >>"$LOG" 2>&1 || die "nao consegui ler o HOME antigo; nada foi apagado"
  R=$($SUDO head -c 512 "$DEV" | python3 -c 'import sys,struct;m=sys.stdin.buffer.read(512);print(next((struct.unpack("<I",m[454+16*i:458+16*i])[0]*512 for i in range(4) if m[450+16*i] in (6,14)),""))')
  if [ -n "$R" ]; then mkdir -p "$BK/home/live/roms"; $SUDO env MTOOLS_SKIP_CHECK=1 mcopy -s -n -i "$DEV@@$R" '::*' "$BK/home/live/roms" >>"$LOG" 2>&1 || die "nao consegui copiar a particao ROMS; nada foi apagado"; fi
  feito "copia em $BK"
fi
passo 2/4 "Gravando o sistema de boot"
$SUDO dd if="$IMG" of="$DEV" bs=1M conv=fsync status=none 2>>"$LOG" || die "falha na gravacao"
feito "$((SIZE / 1024)) KiB"
passo 3/4 "Verificando"
$SUDO blockdev --flushbufs "$DEV" 2>/dev/null || true
$SUDO cmp -n "$SIZE" "$IMG" "$DEV" >>"$LOG" 2>&1 || die "a verificacao falhou: grave de novo (ou troque o pendrive)"
feito
passo 4/4 "Copiando arquivos"; echo
ITENS=(); for x in out/gba out/j2me out/xrandr out/neofetch out/uptime out/free out/lscpu out/whoami out/hostname out/id out/version out/lsmod out/lspci out/uname extras/*.epe tools/semente/*; do [ -f "$x" ] && ITENS+=("$x"); done
$SUDO env FERRIX_DISCO_MIB="${FERRIX_DISCO_MIB:-}" python3 tools/pendrive-fat32.py "$DEV" ${BK:+--restaurar "$BK"} --extras extras "${ITENS[@]}" 2>>"$LOG" || die "nao consegui preparar a particao"
$SUDO sync; $SUDO partprobe "$DEV" 2>/dev/null || true
echo
echo "  Pronto. Boot em modo BIOS/Legacy (HP 2133: F9 e escolha o USB)."
echo "  Log do sistema:  tools/ler-log.sh $DEV"
echo "  Detalhes desta gravacao:  $LOG"
