#!/bin/sh
# Mostra o que mais pesa no kernel: maiores simbolos e total por modulo/crate. Uso: make tamanho  (depois de make)
cd "$(dirname "$0")/.." || exit 1
K=target/i686-ferrix/release/ferrix-kernel
[ -f "$K" ] || { echo "erro: $K nao existe (rode make antes)"; exit 1; }
echo "== 25 maiores simbolos (bytes)"
nm -S --size-sort -C "$K" | tail -25 | awk '{printf "%8d  %s\n", strtonum("0x"$2), substr($0, index($0,$4))}' 2>/dev/null || nm -S --size-sort -C "$K" | tail -25
echo; echo "== total por crate/modulo (bytes, aproximado pelo prefixo do simbolo)"
nm -S -C "$K" | awk 'NF>=4 && $3 ~ /^[tTrRdD]$/ { n=split(substr($0, index($0,$4)), p, "::"); k=(n>1)?p[1]:"(sem prefixo)"; s[k]+=strtonum("0x"$2) } END { for (k in s) printf "%8d  %s\n", s[k], k }' | sort -rn | head -15
