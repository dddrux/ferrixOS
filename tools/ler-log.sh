#!/bin/sh
# Extrai o log persistente do Ferrix (LOG.TXT, na particao FERRIX) como texto limpo.
# Uso: tools/ler-log.sh /dev/sdX [saida.txt]     (pendrive; pede sudo, so le)
#      tools/ler-log.sh out/ferrix.img [saida]   (imagem de QEMU)
set -eu
[ -n "${1:-}" ] || { sed -n 2,4p "$0"; exit 2; }
SRC="$1"; OUT="${2:-/dev/stdout}"
command -v mcopy >/dev/null || { echo "precisa de mtools: sudo apt install mtools" >&2; exit 1; }
if [ -f "$SRC" ]; then S=""; else [ -b "$SRC" ] || { echo "$SRC nao e arquivo nem disco" >&2; exit 1; }; S="sudo"; fi
case "$SRC" in *[a-z]1|*p1) [ -b "$SRC" ] && SRC="${SRC%1}" && SRC="${SRC%p}";; esac
TMP=$(mktemp); trap 'rm -f "$TMP"' EXIT
ok=0
# formato atual (FAT32 em 4 MiB); o 2o deslocamento le pendrives gravados por versoes anteriores (FAT16)
for off in 4M 1M 2M; do
  if $S env MTOOLS_SKIP_CHECK=1 mcopy -n -i "$SRC@@$off" ::LOG.TXT - >"$TMP" 2>/dev/null && [ -s "$TMP" ]; then ok=1; break; fi
done
[ $ok -eq 1 ] || { echo "LOG.TXT nao encontrado em $SRC (grave com ./install.sh)" >&2; exit 1; }
N=$(head -c 512 "$TMP" | tr -d '\000' | sed -n 's/.*NEXT=\([0-9a-f]\{8\}\).*/\1/p' | head -1)
W=$(head -c 512 "$TMP" | tr -d '\000' | sed -n 's/.*WRAPS=\([0-9a-f]\{8\}\).*/\1/p' | head -1)
[ -n "$N" ] || { echo "log vazio: o pendrive ainda nao deu boot" >&2; exit 1; }
[ "$((0x$W))" -eq 0 ] || echo "aviso: o log ja deu a volta; sessoes apos o setor $((0x$N)) sao mais antigas" >&2
head -c $((0x$N * 512)) "$TMP" | tail -c +513 | tr -d '\000\r' | sed 's/  *$//' | cat -s > "$OUT"
