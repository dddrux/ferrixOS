#!/bin/sh
# compila o gba (mGBA) para o Ferrix: build.sh saida
set -e
out=$(realpath -m "$1"); cd "$(dirname "$0")"
F="-m32 -march=i686 -mtune=c3-2 -fomit-frame-pointer -O3 -flto -fno-builtin -g -ffreestanding -fno-pic -fno-stack-protector -mno-sse -mno-mmx -fno-asynchronous-unwind-tables -ffunction-sections -fdata-sections -w
 -std=gnu11 -nostdinc -isystem $(gcc -print-file-name=include) -Ilibc -Isrc -Iupstream/include -Iupstream/src
 -DM_CORE_GBA -DMINIMAL_CORE=2 -DDISABLE_THREADING -DCOLOR_16_BIT -DCOLOR_5_6_5 -DNDEBUG"
b=$(mktemp -d); trap 'rm -rf "$b"' EXIT
i=0
for f in $(sed 's|^|upstream/|' srclist.txt) version.c src/libc.c src/ferrix.c src/crt0.S; do
  X=; case $f in src/libc.c) X=-fno-lto;; esac
  [ -f "$f" ] || f=${f#upstream/}
  i=$((i+1)); gcc $F $X -c "$f" -o "$b/$i.o"
done
gcc $F -static -nostdlib -no-pie -Wl,-T,src/link.ld,--gc-sections,--build-id=none -o "$out" "$b"/*.o $EXTRA
cp "$out" "$out.sym"   # com simbolos, para tools/onde.sh
strip -s "$out"
