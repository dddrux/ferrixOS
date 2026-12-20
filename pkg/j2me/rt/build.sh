#!/bin/sh
# Gera ../src/rt.jar (classes Java embutidas). Requer JDK 9+. Rode: sh pkg/j2me/rt/build.sh
# java.* compila com --patch-module; javax.* compila contra stubs/ (so para o javac, nao vao no jar).
set -e
cd "$(dirname "$0")"
rm -rf /tmp/rtout /tmp/rtstub && mkdir -p /tmp/rtout /tmp/rtstub
javac -nowarn -d /tmp/rtstub $(find stubs -name '*.java') 2>&1 | grep -v '^Picked up' || true
javac -nowarn -XDstringConcat=inline --patch-module java.base=src -d /tmp/rtout $(find src/java -name '*.java') 2>&1 | grep -v '^Picked up' | grep -v '^Note' || true
javac -nowarn -XDstringConcat=inline -cp /tmp/rtstub -d /tmp/rtout $(find src/javax -name '*.java') 2>&1 | grep -v '^Picked up' | grep -v '^Note' || true
python3 - <<'PY'
import os, zipfile
out = os.path.join('..', 'src', 'rt.jar')
with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED) as z:
    for d, _, fs in os.walk('/tmp/rtout'):
        for f in fs:
            p = os.path.join(d, f); b = bytearray(open(p, 'rb').read())
            b[6], b[7] = 0, 49  # versao 49 (o parser aceita ate 52; nada de recursos novos)
            z.writestr(os.path.relpath(p, '/tmp/rtout'), bytes(b))
print('rt.jar', os.path.getsize(out), 'bytes')
PY
