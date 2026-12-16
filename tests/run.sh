#!/bin/sh
# Bateria do Ferrix: make test
#  [1] kcore no PC (e820, quadros, heap com carga aleatoria, path, fila, menu)  [2] build de boot+kernel sem warning
#  [3] boot no QEMU com 16/128/1024/3800 MiB + teclado
cd "$(dirname "$0")/.." || exit 1
export RUSTC_BOOTSTRAP=1
fail=0
echo "[1/3] kcore (PC)"
out=$(cargo test -q -p kcore 2>&1) || { echo "$out" | tail -15; fail=1; }
echo "$out" | grep -E "^test result" | head -1
echo "[2/3] build"
out=$(make -s test-image 2>&1) || { echo "$out" | tail; fail=1; }
cp out/ferrix.img out/ferrix-test.img
w=$(echo "$out" | grep -c "^warning"); [ "$w" -eq 0 ] || { echo "$out" | grep -A4 "^warning" | head -20; echo "FALHOU: $w warning(s)"; fail=1; }
out=$(make -s all 2>&1) || { echo "$out" | tail; fail=1; }
ls -l out/boot.bin out/kernel.bin | awk '{print "  " $5 " bytes  " $9}'
echo "[3/3] QEMU"
python3 tests/qemu_boot.py || fail=1
[ $fail -eq 0 ] && echo "TUDO OK" || { echo "COM FALHAS"; exit 1; }
