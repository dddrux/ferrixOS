#!/bin/sh
# Build local + atualiza o repositorio (commit+push) + release (se `gh` instalado).
# Uso: tools/publicar.sh ["mensagem do commit"]
set -e
cd "$(dirname "$0")/.."
make -s
VER=$(grep -m1 '^version' kernel/Cargo.toml | cut -d'"' -f2)
MSG=${1:-"Ferrix $VER"}
git add -A
git commit -m "$MSG" || echo "nada novo para commitar"
git push origin HEAD
if command -v gh >/dev/null 2>&1; then
  TAG="v$VER-$(date +%Y%m%d%H%M)"
  mkdir -p out/rel; gzip -9 -c out/ferrix.img > out/rel/ferrix-$VER.img.gz
  gh release create "$TAG" out/rel/ferrix-$VER.img.gz --title "Ferrix $VER" --generate-notes
else
  echo "gh nao instalado: release so pelo GitHub Actions"
fi
