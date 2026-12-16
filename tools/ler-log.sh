#!/bin/sh
# Extrai o log persistente do Ferrix (FERRIX.LOG, particao 1 do pendrive) como texto limpo.
# Uso: tools/ler-log.sh /dev/sdX [saida.txt]     (pendrive; monta a particao 1 so para leitura, pede sudo)
#      tools/ler-log.sh out/ferrix.img [saida]   (imagem de QEMU; precisa de mtools)
# Dica: no pendrive montado tambem da para abrir FERRIX.LOG direto, mas COPIE antes de editar: salvar por cima pode
#       mover o arquivo no disco e o kernel desliga o log ("fragmentado") ate regravar com ./install.sh.
set -eu
[ -n "${1:-}" ] || { sed -n 2,6p "$0"; exit 2; }
SRC="$1"; OUT="${2:-/dev/stdout}"
TMP=$(mktemp); trap 'rm -f "$TMP"; [ -z "${MNT:-}" ] || { sudo umount "$MNT" 2>/dev/null; rmdir "$MNT"; }' EXIT
if [ -f "$SRC" ]; then
  command -v mcopy >/dev/null || { echo "precisa de mtools (mcopy)"; exit 1; }
  mcopy -n -i "$SRC@@1M" ::FERRIX.LOG "$TMP"
else
  [ -b "$SRC" ] || { echo "$SRC nao e arquivo nem dispositivo de bloco"; exit 1; }
  case "$SRC" in *[0-9]) P="${SRC}p1";; *) P="${SRC}1";; esac
  MNT=$(mktemp -d); sudo mount -o ro "$P" "$MNT"; cp "$MNT/FERRIX.LOG" "$TMP"
fi
N=$(head -c 512 "$TMP" | sed -n 's/.*NEXT=\([0-9a-f]\{8\}\).*/\1/p' | head -1)
W=$(head -c 512 "$TMP" | sed -n 's/.*WRAPS=\([0-9a-f]\{8\}\).*/\1/p' | head -1)
[ -n "$N" ] || { echo "cabecalho do log nao encontrado (pendrive ainda sem boot com log?)" >&2; exit 1; }
[ "$((0x$W))" -eq 0 ] || echo "aviso: o arquivo ja deu a volta; sessoes apos o setor $((0x$N)) sao mais antigas" >&2
head -c $((0x$N * 512)) "$TMP" | tail -c +513 | tr -d '\000\r' | sed 's/  *$//' | cat -s > "$OUT"
