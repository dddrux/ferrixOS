#!/bin/sh
# Atualiza o repositorio: commit + push (o push dispara o GitHub Actions, que gera a release).
# Uso: tools/publicar.sh [--sem-build] ["mensagem"]      Desligar no install.sh: FERRIX_NO_PUSH=1
set -e
cd "$(dirname "$0")/.."
BUILD=1; [ "$1" = "--sem-build" ] && { BUILD=0; shift; }
[ "$BUILD" -eq 1 ] && make -s
git rev-parse --git-dir >/dev/null 2>&1 || { echo "publicar: nao e um repositorio git"; exit 1; }
VER=$(grep -m1 '^version' kernel/Cargo.toml | cut -d'"' -f2)
MSG=${1:-"Ferrix $VER ($(date +%Y-%m-%d\ %H:%M))"}
git add -A
if git diff --cached --quiet; then echo "publicar: nada novo para commitar"; else git commit -q -m "$MSG" && echo "publicar: commit '$MSG'"; fi
BR=$(git rev-parse --abbrev-ref HEAD)
git pull -q --rebase --autostash origin "$BR" 2>/dev/null || true   # o CI commita LATEST.md/imagens
git push -q -u origin "$BR" && echo "publicar: enviado para origin/$BR"
