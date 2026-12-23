#!/usr/bin/env bash
# O Linux mantém a associação Wi-Fi. Ferrix usa a e1000 e DHCP.
set -eu
cd "$(dirname "$0")/.."
iface=${1:-}
if [[ -z $iface || $iface == */* || ! -d /sys/class/net/$iface/wireless ]]; then
    echo "Uso: bash tools/wifi-qemu.sh INTERFACE [opções do QEMU]" >&2
    for dir in /sys/class/net/*/wireless; do
        [[ -d $dir ]] && basename "$(dirname "$dir")"
    done
    exit 2
fi
shift
for tool in passt ip qemu-system-i386; do
    command -v "$tool" >/dev/null || { echo "Falta instalar $tool" >&2; exit 1; }
done
if ! ip -4 -o addr show dev "$iface" scope global | grep -q 'inet '; then
    echo "$iface sem IPv4. Conecte o Wi-Fi pelo Linux primeiro." >&2
    exit 1
fi
img=${FERRIX_IMG:-out/ferrix-live.img}
if [[ -z ${FERRIX_IMG:-} && ! -e $img ]]; then
    make -s live-image
fi
[[ -f $img && -r $img && -w $img ]] || { echo "Gere a imagem com make live-image antes de iniciar." >&2; exit 1; }
tmp=$(mktemp -d /tmp/ferrix-wifi.XXXXXXXX)
passt -f -4 -i "$iface" --outbound-if4 "$iface" -t none -u none -s "$tmp/net" &
pid=$!
cleanup() {
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    rm -f "$tmp/net"
    rmdir "$tmp"
}
trap cleanup EXIT
for ((i=0; i<100; i++)); do
    [[ -S $tmp/net ]] && break
    kill -0 "$pid" || exit 1
    sleep .05
done
[[ -S $tmp/net ]] || { echo 'passt não iniciou' >&2; exit 1; }
qemu-system-i386 -drive "file=$img,format=raw" -m 128 -serial stdio \
    -netdev "stream,id=wifi,server=off,addr.type=unix,addr.path=$tmp/net" \
    -device e1000,netdev=wifi "$@"
